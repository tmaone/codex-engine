//! `codex home attach|status|detach` — the network-resident home (§37.9, N8/N10, T188).
//!
//! A **workspace set** (`share.<name>.kind = "workspace"`) lives on the network: replicated to
//! mirrors and present on every member device as a local path. `attach` restores the set's paths
//! under `$HOME` (each file BLAKE3-verified against the manifest), then puts the **mount view**
//! over the set through this host's driver — macOS FSKit first, FUSE-T fallback (no kext); Linux
//! fuse3 — or records the typed capability gap when no driver is installed: the gap is stated
//! and recorded in the attachment, never a silent no-op, and the restored paths are the address
//! layer that still works. `status` reports the mount state, the replicas and conflicts (a set
//! with fewer replicas than `require_replicas` is a **policy violation**, reported not hidden).
//! `detach` unmounts the view and drops the attachment (the restored files stay).

use std::path::{Path, PathBuf};

use codex_netnode::share;
use codex_netnode::state::default_state_dir;
use codex_proto::home::{self, Dir};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Value as JsonValue, json};

use crate::mount_cmd;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn render(value: &JsonValue, json: bool) -> Result<String, CodexError> {
    if json {
        return serde_json::to_string_pretty(value)
            .map(|text| format!("{text}\n"))
            .map_err(|error| validation(format!("cannot serialize: {error}")));
    }
    Ok(format!("{}\n", value))
}

fn attach_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("home")
}

fn attach_path(state_dir: &Path, set: &str) -> PathBuf {
    attach_dir(state_dir).join(format!("attach-{set}.json"))
}

/// The mount view of a workspace set: mount it through the host driver, or record the typed
/// capability gap. Returns the mount record (`state` = `mounted` | `driver-absent` |
/// `helper-unavailable`, the driver, the candidates and the message).
fn mount_view(set: &str, peer: &str, peer_node: &str, peer_addr: &str) -> JsonValue {
    let platform = mount_cmd::platform();
    let candidates = mount_cmd::candidates(platform);
    let mountpoint = mount_cmd::default_mountpoint(&format!("home-{set}"));
    let address_layer = format!("$HOME/<set paths> (restored, BLAKE3-verified) · node.{peer}.*");
    let Some(driver) = mount_cmd::host_driver() else {
        return json!({
            "state": "driver-absent",
            "typed": "E_MOUNT_NO_DRIVER",
            "platform": platform,
            "driver": JsonValue::Null,
            "candidates": candidates,
            "mountpoint": mountpoint,
            "address_layer": address_layer,
            "message": format!(
                "no mount driver is installed on this host ({platform}: candidates {} are absent): the mount view is a recorded capability gap — the restored paths are the address layer and still work; install FUSE-T or the FSKit helper (macOS) / fuse3 (Linux) to mount",
                candidates.join(", ")
            ),
        });
    };
    let state_dir = codex_netnode::state::default_state_dir();
    // the volume is opened in `codex-mountd` (the `home` source: the workspace set's declared
    // paths, nothing else) and the adapter talks to its endpoint
    let source = codex_vfs::control::Source::Home {
        alias: peer.to_string(),
        set: set.to_string(),
    };
    match mount_cmd::open_volume(&state_dir, &source) {
        Ok(volume) => {
            let socket = volume["socket"].as_str().unwrap_or("").to_string();
            let plan = mount_cmd::plan_for(&mount_cmd::MountRequest {
                platform,
                driver,
                alias: peer,
                node: peer_node,
                addr: peer_addr,
                share: set,
                prefix: "",
                mountpoint: &mountpoint,
                socket: &socket,
                read_only: false,
                source: None,
            });
            let mut record = plan.to_json();
            match mount_cmd::mount_via_plan(&plan, &state_dir, set, &mountpoint, &volume) {
                Ok((mount_record, pid)) => {
                    record = mount_record;
                    record["state"] = json!("mounted");
                    record["typed"] = JsonValue::Null;
                    record["pid"] = json!(pid);
                    record["message"] =
                        json!(format!("mounted at {mountpoint} ({driver}, pid {pid})"));
                }
                Err(message) => {
                    record["state"] = json!("helper-failed");
                    record["typed"] = json!("E_MOUNT_HELPER");
                    record["message"] = json!(format!(
                        "the {driver} mount failed ({message}): the restored paths are the address layer and still work"
                    ));
                }
            }
            record
        }
        Err(message) => json!({
            "state": "source-failed",
            "typed": "E_MOUNT_SOURCE",
            "platform": platform,
            "driver": driver,
            "mountpoint": mountpoint,
            "address_layer": address_layer,
            "message": format!(
                "the home source could not be opened in codex-mountd ({message}): the restored paths are the address layer and still work"
            ),
        }),
    }
}

/// `codex home attach <set> --from <alias>`: restore the workspace set, then mount the view.
pub(crate) fn run_attach(
    set: &str,
    from: &str,
    only_paths: &[String],
    no_mount: bool,
    json: bool,
) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    let path = attach_path(&state_dir, set);
    // an earlier attachment's view is replaced by this one: unmount it first so the mountpoint is
    // free and nothing is left mounted behind the new record
    if path.is_file() {
        let previous: JsonValue = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let previous_mount = &previous["mount"];
        let mountpoint = previous_mount["mountpoint"].as_str().unwrap_or("");
        if !mountpoint.is_empty()
            && (previous_mount["state"].as_str() == Some("mounted")
                || mount_cmd::is_mounted(mountpoint))
        {
            let pid = previous_mount["pid"]
                .as_u64()
                .and_then(|pid| u32::try_from(pid).ok());
            mount_cmd::unmount_mountpoint(&state_dir, pid, mountpoint);
        }
    }
    let mut record = crate::net_cmd::restore_workspace_set(&state_dir, set, from, only_paths)?;
    let mount = if no_mount {
        json!({"state": "skipped", "typed": JsonValue::Null, "message": "`--no-mount`: restored only"})
    } else {
        let peer = record["from"].as_str().unwrap_or(from).to_string();
        let peer_node = record["peer"].as_str().unwrap_or("").to_string();
        let peer_addr = codex_netnode::state::load_aliases(&state_dir)
            .unwrap_or_default()
            .into_iter()
            .find(|alias| alias.alias == peer || alias.node == peer_node)
            .map(|alias| alias.addr)
            .unwrap_or_default();
        mount_view(set, &peer, &peer_node, &peer_addr)
    };
    record["mount"] = mount.clone();
    let path = attach_path(&state_dir, set);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| validation(error.to_string()))?;
    }
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&record).unwrap_or_default(),
    )
    .map_err(|error| validation(error.to_string()))?;
    if json {
        return render(&record, true);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "attached {set} from {}: {} file(s), {} verified, {} replica(s) (require_replicas {})\n",
        record["from"].as_str().unwrap_or(from),
        record["files"].as_u64().unwrap_or(0),
        record["verified"].as_u64().unwrap_or(0),
        record["mirrors"].as_u64().unwrap_or(0),
        record["require_replicas"].as_u64().unwrap_or(0),
    ));
    out.push_str(&format!(
        "mount: {} — {}\n",
        mount["state"].as_str().unwrap_or("?"),
        mount["message"].as_str().unwrap_or("")
    ));
    Ok(out)
}

/// Every attachment record under the state dir, sorted by set name.
fn attachment_records(state_dir: &Path) -> Result<Vec<JsonValue>, CodexError> {
    let dir = attach_dir(state_dir);
    let mut records = Vec::new();
    let Ok(reader) = std::fs::read_dir(&dir) else {
        return Ok(records);
    };
    for item in reader.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if !name.starts_with("attach-") || !name.ends_with(".json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(item.path()) else {
            continue;
        };
        if let Ok(value) = serde_json::from_str::<JsonValue>(&text) {
            records.push(value);
        }
    }
    records.sort_by(|a, b| {
        a["set"]
            .as_str()
            .unwrap_or("")
            .cmp(b["set"].as_str().unwrap_or(""))
    });
    Ok(records)
}

/// One set's status row: the attachment, the mount state (with a live driver probe), the
/// replicas and the policy verdict (`ok` | `violation`).
fn status_row(state_dir: &Path, record: &JsonValue) -> JsonValue {
    let set = record["set"].as_str().unwrap_or("");
    let share_object = share::load_share(state_dir, set).ok().flatten();
    let mirrors: Vec<String> = share_object
        .as_ref()
        .map(|share| share.mirrors.clone())
        .unwrap_or_default();
    let required = share_object
        .as_ref()
        .map(|share| share.require_replicas)
        .unwrap_or_else(|| record["require_replicas"].as_u64().unwrap_or(0) as u32);
    let policy = if (mirrors.len() as u32) < required || mirrors.is_empty() {
        "violation"
    } else {
        "ok"
    };
    let driver_now = mount_cmd::host_driver();
    json!({
        "set": set,
        "paths": record["paths"],
        "files": record["files"],
        "verified": record["verified"],
        "attached_at": record["attached_at"],
        "from": record["from"],
        "epoch": share_object.as_ref().map(|share| share.epoch),
        "conflicts": share_object
            .as_ref()
            .map(|share| share.conflicts.len())
            .unwrap_or(0),
        "mount": record["mount"],
        "driver_now": driver_now,
        "replicas": mirrors.len(),
        "mirrors": mirrors,
        "require_replicas": required,
        "policy": policy,
        "policy_message": if policy == "violation" {
            format!(
                "workspace set `{set}` requires {required} replica(s) and holds {}: a set with fewer replicas than required is a policy violation (§37.9)",
                mirrors.len()
            )
        } else {
            String::new()
        },
    })
}

/// `codex home status [<set>]`: the mount state, the replicas and the policy verdict.
pub(crate) fn run_status(set: Option<&str>, json: bool) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    let records = attachment_records(&state_dir)?;
    let selected: Vec<&JsonValue> = match set {
        Some(name) => {
            let found = records
                .iter()
                .find(|record| record["set"].as_str() == Some(name))
                .ok_or_else(|| {
                    validation(format!(
                        "no attached workspace set `{name}` (attach one with `codex home attach {name} --from <alias>`)"
                    ))
                })?;
            vec![found]
        }
        None => records.iter().collect(),
    };
    let rows: Vec<JsonValue> = selected
        .iter()
        .map(|record| status_row(&state_dir, record))
        .collect();
    if json {
        return render(
            &json!({"sets": rows, "driver": mount_cmd::host_driver(), "platform": mount_cmd::platform()}),
            true,
        );
    }
    if rows.is_empty() {
        return Ok("no attached workspace sets\n".to_string());
    }
    let mut out = String::new();
    out.push_str(&format!(
        "home: {} set(s); platform {}; driver {}\n",
        rows.len(),
        mount_cmd::platform(),
        mount_cmd::host_driver()
            .unwrap_or("none (capability gap: the restored paths are the address layer)")
    ));
    for row in &rows {
        out.push_str(&format!(
            "  {}  paths={}  files={}  verified={}  replicas={}/{}  policy={}  mount={}  conflicts={}  epoch={}\n",
            row["set"].as_str().unwrap_or(""),
            row["paths"]
                .as_array()
                .map(|items| items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(","))
                .unwrap_or_default(),
            row["files"].as_u64().unwrap_or(0),
            row["verified"].as_u64().unwrap_or(0),
            row["replicas"].as_u64().unwrap_or(0),
            row["require_replicas"].as_u64().unwrap_or(0),
            row["policy"].as_str().unwrap_or(""),
            row["mount"]["state"].as_str().unwrap_or(""),
            row["conflicts"].as_u64().unwrap_or(0),
            row["epoch"].as_u64().unwrap_or(0),
        ));
        if let Some(message) = row["policy_message"].as_str()
            && !message.is_empty()
        {
            out.push_str(&format!("    violation: {message}\n"));
        }
        if let Some(message) = row["mount"]["message"].as_str()
            && !message.is_empty()
        {
            out.push_str(&format!("    mount: {message}\n"));
        }
    }
    Ok(out)
}

/// `codex home detach <set>`: unmount the view (when it was mounted) and drop the attachment.
pub(crate) fn run_detach(set: &str, json: bool) -> Result<String, CodexError> {
    let state_dir = default_state_dir();
    let path = attach_path(&state_dir, set);
    if !path.is_file() {
        return Err(validation(format!(
            "no attached workspace set `{set}` (attach one with `codex home attach {set} --from <alias>`)"
        )));
    }
    let record: JsonValue = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}));
    let mount = &record["mount"];
    let mounted = mount["state"].as_str() == Some("mounted");
    let mountpoint = mount["mountpoint"].as_str().unwrap_or("").to_string();
    let pid = mount["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());
    if !mountpoint.is_empty() && (mounted || mount_cmd::is_mounted(&mountpoint)) {
        mount_cmd::unmount_mountpoint(&state_dir, pid, &mountpoint);
    }
    std::fs::remove_file(&path).map_err(|error| validation(error.to_string()))?;
    let value = json!({
        "set": set,
        "detached": true,
        "unmounted": mounted,
        "mountpoint": mountpoint,
        "files_kept": record["files"],
        "note": "the restored files stay under $HOME; detach drops the attachment and the mount view",
    });
    if json {
        return render(&value, true);
    }
    Ok(format!(
        "detached {set}{}; the restored files stay under $HOME\n",
        if mounted {
            format!(" (unmounted {mountpoint})")
        } else {
            String::new()
        }
    ))
}

// ---------------------------------------------------------------------------------------------
// `codex home path|size|prune|migrate` — the one self-contained codex home (§6.3, D346, T203).
// ---------------------------------------------------------------------------------------------

fn home_or_err() -> Result<home::Home, CodexError> {
    home::home().ok_or_else(|| validation("cannot locate the codex home: set HOME or CODEX_HOME"))
}

fn walk_measure(path: &Path) -> (u64, u64) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if meta.file_type().is_symlink() {
        return (0, 0);
    }
    if meta.is_file() {
        return (meta.len(), 1);
    }
    let Ok(reader) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut files = 0u64;
    for entry in reader.flatten() {
        let (child_bytes, child_files) = walk_measure(&entry.path());
        bytes = bytes.saturating_add(child_bytes);
        files = files.saturating_add(child_files);
    }
    (bytes, files)
}

fn retention_label(retention: home::Retention) -> &'static str {
    match retention {
        home::Retention::Authored => "authored",
        home::Retention::Rebuildable => "rebuildable",
        home::Retention::Expensive => "expensive",
        home::Retention::Irreplaceable => "irreplaceable",
        home::Retention::Prunable => "prunable",
    }
}

/// `codex home path [--json]`: the root, created `0700` when absent.
pub(crate) fn run_path(json: bool) -> Result<String, CodexError> {
    let home = home_or_err()?;
    home::ensure_root(&home).map_err(|error| {
        validation(format!(
            "cannot create the codex home `{}`: {error}",
            home.root.display()
        ))
    })?;
    let wanted = home::config_root(&home::env_lookup);
    let state = home::state_root(&home::env_lookup);
    if let Some(resolved) = &state {
        home::warn_resolved(resolved);
    }
    let value = json!({
        "root": home.root.display().to_string(),
        "source": home.source.label(),
        "mode": "0700",
        "config_root": wanted.as_ref().map(|root| root.dir.display().to_string()),
        "config_root_source": wanted.as_ref().map(|root| root.source.label()),
        "state_root": state.as_ref().map(|root| root.dir.display().to_string()),
        "state_root_source": state.as_ref().map(|root| root.source.label()),
    });
    if json {
        return render(&value, true);
    }
    Ok(format!("{}\n", home.root.display()))
}

/// `codex home size [--json]`: the per-subtree usage of the home.
pub(crate) fn run_size(json: bool) -> Result<String, CodexError> {
    let home = home_or_err()?;
    let mut subtrees = Vec::new();
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    for dir in Dir::ALL {
        let path = dir.path(&home);
        let exists = path.is_dir();
        let (bytes, files) = if exists { walk_measure(&path) } else { (0, 0) };
        total_bytes = total_bytes.saturating_add(bytes);
        total_files = total_files.saturating_add(files);
        subtrees.push(json!({
            "name": dir.name(),
            "path": path.display().to_string(),
            "exists": exists,
            "bytes": bytes,
            "files": files,
            "retention": retention_label(dir.retention()),
        }));
    }
    let mut root_files = Vec::new();
    for name in home::ROOT_FILES {
        let path = home.root.join(name);
        let exists = path.is_file();
        let bytes = if exists {
            std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0)
        } else {
            0
        };
        total_bytes = total_bytes.saturating_add(bytes);
        if exists {
            total_files = total_files.saturating_add(1);
        }
        root_files.push(json!({
            "name": name,
            "path": path.display().to_string(),
            "exists": exists,
            "bytes": bytes,
        }));
    }
    let value = json!({
        "root": home.root.display().to_string(),
        "exists": home.root.is_dir(),
        "total_bytes": total_bytes,
        "total_files": total_files,
        "subtrees": subtrees,
        "files": root_files,
    });
    if json {
        return render(&value, true);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "codex home {} ({}; {} bytes in {} files)\n",
        home.root.display(),
        home.source.label(),
        total_bytes,
        total_files
    ));
    for row in &subtrees {
        let name = row["name"].as_str().unwrap_or("");
        if row["exists"].as_bool() == Some(true) {
            out.push_str(&format!(
                "  {name:<12} {:>12} B  {:>6} file(s)  {}\n",
                row["bytes"].as_u64().unwrap_or(0),
                row["files"].as_u64().unwrap_or(0),
                row["retention"].as_str().unwrap_or("")
            ));
        }
    }
    for row in &root_files {
        if row["exists"].as_bool() == Some(true) {
            out.push_str(&format!(
                "  {:<12} {:>12} B\n",
                row["name"].as_str().unwrap_or(""),
                row["bytes"].as_u64().unwrap_or(0)
            ));
        }
    }
    Ok(out)
}

/// `codex home prune [--deep] [--dry-run] [--json]`: remove `cache/`, `logs/`, and with `--deep`
/// also `index/` — the rebuildable set; never `models/`, `embeddings/` or an irreplaceable tree.
pub(crate) fn run_prune(deep: bool, dry_run: bool, json: bool) -> Result<String, CodexError> {
    let home = home_or_err()?;
    let mut rows = Vec::new();
    let mut freed = 0u64;
    for dir in home::prune_set(deep) {
        let path = dir.path(&home);
        let exists = path.exists() || std::fs::symlink_metadata(&path).is_ok();
        let (bytes, files) = if exists { walk_measure(&path) } else { (0, 0) };
        let mut removed = false;
        if exists && !dry_run {
            let result = if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            result.map_err(|error| {
                validation(format!("cannot prune `{}`: {error}", path.display()))
            })?;
            removed = true;
            freed = freed.saturating_add(bytes);
        }
        rows.push(json!({
            "name": dir.name(),
            "path": path.display().to_string(),
            "exists": exists,
            "bytes": bytes,
            "files": files,
            "removed": removed,
        }));
    }
    let value = json!({
        "root": home.root.display().to_string(),
        "deep": deep,
        "dry_run": dry_run,
        "freed_bytes": freed,
        "pruned": rows,
    });
    if json {
        return render(&value, true);
    }
    let mut out = String::new();
    for row in &rows {
        let what = if row["removed"].as_bool() == Some(true) {
            "removed"
        } else if dry_run && row["exists"].as_bool() == Some(true) {
            "would remove"
        } else {
            "absent"
        };
        out.push_str(&format!(
            "{}  {} — {what} ({} B, {} file(s))\n",
            row["name"].as_str().unwrap_or(""),
            row["path"].as_str().unwrap_or(""),
            row["bytes"].as_u64().unwrap_or(0),
            row["files"].as_u64().unwrap_or(0),
        ));
    }
    out.push_str(&format!("freed {freed} B\n"));
    Ok(out)
}

#[derive(Debug, Default)]
struct MigrateTally {
    files: u64,
    bytes: u64,
    verified: u64,
    already: u64,
    conflicts: Vec<String>,
    mismatched: Vec<String>,
    symlinks: Vec<String>,
}

fn blake3_file(path: &Path) -> std::io::Result<blake3::Hash> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize())
}

/// Copy `src` to `dest`, verifying every copied file with BLAKE3. Existing destinations are
/// never overwritten: identical → `already`, different → `conflict`.
fn copy_tree(
    src: &Path,
    dest: &Path,
    skip_root: &[&str],
    at_root: bool,
    tally: &mut MigrateTally,
) -> Result<(), CodexError> {
    let Ok(meta) = std::fs::symlink_metadata(src) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        tally.symlinks.push(src.display().to_string());
        return Ok(());
    }
    if meta.is_dir() {
        let reader = std::fs::read_dir(src)
            .map_err(|error| validation(format!("cannot read `{}`: {error}", src.display())))?;
        for entry in reader.flatten() {
            let name = entry.file_name();
            if at_root && skip_root.iter().any(|skip| name == *skip) {
                continue;
            }
            copy_tree(&entry.path(), &dest.join(&name), skip_root, false, tally)?;
        }
        return Ok(());
    }
    if !meta.is_file() {
        return Ok(());
    }
    if let Ok(existing) = std::fs::symlink_metadata(dest) {
        let same = existing.is_file()
            && match (blake3_file(src), blake3_file(dest)) {
                (Ok(left), Ok(right)) => left == right,
                _ => false,
            };
        if same {
            tally.already += 1;
        } else {
            tally.conflicts.push(dest.display().to_string());
        }
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            validation(format!("cannot create `{}`: {error}", parent.display()))
        })?;
    }
    std::fs::copy(src, dest).map_err(|error| {
        validation(format!(
            "cannot copy `{}` → `{}`: {error}",
            src.display(),
            dest.display()
        ))
    })?;
    let _ = std::fs::set_permissions(dest, meta.permissions());
    tally.files += 1;
    tally.bytes = tally.bytes.saturating_add(meta.len());
    let source_hash = blake3_file(src)
        .map_err(|error| validation(format!("cannot hash `{}`: {error}", src.display())))?;
    let dest_hash = blake3_file(dest)
        .map_err(|error| validation(format!("cannot hash `{}`: {error}", dest.display())))?;
    if source_hash == dest_hash {
        tally.verified += 1;
    } else {
        tally.mismatched.push(dest.display().to_string());
    }
    Ok(())
}

struct MigrateSource {
    label: &'static str,
    from: PathBuf,
    to: PathBuf,
    skip: &'static [&'static str],
}

/// `codex home migrate [--prune] [--json]`: copy the legacy XDG trees into the home, verify,
/// and leave the old trees unless `--prune` (never a silent move).
pub(crate) fn run_migrate(prune: bool, json: bool) -> Result<String, CodexError> {
    let home = home_or_err()?;
    home::ensure_root(&home).map_err(|error| {
        validation(format!(
            "cannot create the codex home `{}`: {error}",
            home.root.display()
        ))
    })?;
    let trees = home::legacy(&home::env_lookup);
    let mut sources = Vec::new();
    if let Some(config) = &trees.config
        && config.is_dir()
    {
        sources.push(MigrateSource {
            label: "config",
            from: config.clone(),
            to: home.root.clone(),
            skip: &[],
        });
    }
    if let Some(state) = &trees.state
        && state.is_dir()
    {
        sources.push(MigrateSource {
            label: "state",
            from: state.clone(),
            to: home.state_dir(),
            skip: &["logs"],
        });
        if state.join("logs").is_dir() {
            sources.push(MigrateSource {
                label: "state-logs",
                from: state.join("logs"),
                to: home.logs_dir(),
                skip: &[],
            });
        }
    }
    if let Some(cache) = &trees.cache
        && cache.is_dir()
    {
        if cache.join("index").is_dir() {
            sources.push(MigrateSource {
                label: "cache-index",
                from: cache.join("index"),
                to: home.index_dir(),
                skip: &[],
            });
        }
        sources.push(MigrateSource {
            label: "cache",
            from: cache.clone(),
            to: home.cache_dir(),
            skip: &["index"],
        });
    }
    if let Some(cache) = &trees.library_cache
        && cache.is_dir()
        && trees.cache.as_ref() != Some(cache)
    {
        if cache.join("index").is_dir() {
            sources.push(MigrateSource {
                label: "library-cache-index",
                from: cache.join("index"),
                to: home.index_dir(),
                skip: &[],
            });
        }
        sources.push(MigrateSource {
            label: "library-cache",
            from: cache.clone(),
            to: home.cache_dir(),
            skip: &["index"],
        });
    }
    if let Some(data) = &trees.data
        && data.is_dir()
    {
        sources.push(MigrateSource {
            label: "data",
            from: data.clone(),
            to: home.dir(Dir::Shares),
            skip: &[],
        });
    }
    let mut report_rows = Vec::new();
    let mut total = MigrateTally::default();
    for source in &sources {
        let mut tally = MigrateTally::default();
        copy_tree(&source.from, &source.to, source.skip, true, &mut tally)?;
        report_rows.push(json!({
            "label": source.label,
            "from": source.from.display().to_string(),
            "to": source.to.display().to_string(),
            "files": tally.files,
            "bytes": tally.bytes,
            "verified": tally.verified,
            "already": tally.already,
            "conflicts": tally.conflicts,
            "mismatched": tally.mismatched,
            "symlinks": tally.symlinks,
        }));
        total.files += tally.files;
        total.bytes = total.bytes.saturating_add(tally.bytes);
        total.verified += tally.verified;
        total.already += tally.already;
        total.conflicts.extend(tally.conflicts);
        total.mismatched.extend(tally.mismatched);
        total.symlinks.extend(tally.symlinks);
    }
    let pruned_paths = if prune && total.conflicts.is_empty() && total.mismatched.is_empty() {
        let mut pruned = Vec::new();
        for path in [
            trees.config.as_ref(),
            trees.state.as_ref(),
            trees.cache.as_ref(),
            trees.library_cache.as_ref(),
            trees.data.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if !path.is_dir() {
                continue;
            }
            // never touch the home root or anything that contains it
            if path.starts_with(&home.root) || home.root.starts_with(path) {
                continue;
            }
            std::fs::remove_dir_all(path).map_err(|error| {
                validation(format!("cannot prune `{}`: {error}", path.display()))
            })?;
            pruned.push(path.display().to_string());
        }
        pruned
    } else {
        Vec::new()
    };
    let ok = total.conflicts.is_empty() && total.mismatched.is_empty();
    let value = json!({
        "root": home.root.display().to_string(),
        "sources": report_rows,
        "copied_files": total.files,
        "copied_bytes": total.bytes,
        "verified": total.verified,
        "already_present": total.already,
        "conflicts": total.conflicts,
        "mismatched": total.mismatched,
        "symlinks": total.symlinks,
        "prune_requested": prune,
        "pruned": pruned_paths,
        "ok": ok,
    });
    if json {
        return render(&value, true);
    }
    let mut out = String::new();
    if sources.is_empty() {
        out.push_str(&format!(
            "nothing to migrate: no legacy tree found under {}\n",
            home.root.display()
        ));
    }
    for row in &report_rows {
        out.push_str(&format!(
            "{}: {} → {} — {} copied ({} B), {} verified, {} already present\n",
            row["label"].as_str().unwrap_or(""),
            row["from"].as_str().unwrap_or(""),
            row["to"].as_str().unwrap_or(""),
            row["files"].as_u64().unwrap_or(0),
            row["bytes"].as_u64().unwrap_or(0),
            row["verified"].as_u64().unwrap_or(0),
            row["already"].as_u64().unwrap_or(0),
        ));
    }
    for path in &total.conflicts {
        out.push_str(&format!("conflict (not overwritten): {path}\n"));
    }
    for path in &total.mismatched {
        out.push_str(&format!("verification mismatch: {path}\n"));
    }
    if !pruned_paths.is_empty() {
        for path in &pruned_paths {
            out.push_str(&format!("pruned legacy tree: {path}\n"));
        }
    } else if prune {
        out.push_str("legacy trees left in place\n");
    }
    if !ok {
        return Err(validation(format!(
            "migration incomplete: {} conflict(s), {} mismatch(es); nothing pruned\n{}",
            total.conflicts.len(),
            total.mismatched.len(),
            out.trim_end()
        )));
    }
    Ok(out)
}
