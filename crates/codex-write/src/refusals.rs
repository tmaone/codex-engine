//! The §24.8 refusal table as pure, testable checks.
//!
//! [`Refusals::classify`] takes a [`RefusalRequest`] (the requested and resolved paths, the
//! [`FileMeta`] of the target, the request: cell, op, value, `--break-link`) and returns the
//! refusal for the path-and-metadata rows of §24.8; it performs no filesystem I/O, so unit tests
//! can build every row by hand (no root, no special files). The rows that need the bytes (a
//! pre-existing parse error, an unsupported format) and the secret stub are checked by the gate
//! around it.
//!
//! Precedence (the order below, matching the table's order):
//! `/nix/store` → macOS preferences domain → SIP → elevation → Homebrew keg → T0 root-0444 →
//! not-regular → hardlink (`nlink > 1`).

use std::path::{Component, Path, PathBuf};

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, Map, SegmentKind};

use crate::meta::FileMeta;
use crate::{Op, error, error_hint};

/// One classification subject: the request and the file it resolves to.
#[derive(Debug, Clone, Copy)]
pub struct RefusalRequest<'a> {
    /// The path as the caller wrote it, after `~` expansion and before symlink resolution.
    pub requested: &'a Path,
    /// The canonical resolved target (the file that would be replaced).
    pub resolved: &'a Path,
    /// The target's metadata.
    pub meta: &'a FileMeta,
    /// The target cell.
    pub cell: &'a CellPath,
    /// The operation.
    pub op: Op,
    /// The requested value (for the elevation command line).
    pub value: &'a DataValue,
    /// Whether the caller passed `--break-link` (an `nlink > 1` target is then allowed).
    pub break_link: bool,
}

/// The §24.8 refusal table (path and metadata rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusals;

impl Refusals {
    /// Classify one target against the path-and-metadata rows of §24.8; `None` means the rows
    /// that can be decided here do not refuse it.
    pub fn classify(req: &RefusalRequest<'_>) -> Option<CodexError> {
        let path = req.resolved;
        // 1. `/nix/store` — the resolved target or the path before the link (V33).
        if let Some(store) = nix_store_path(req.resolved).or_else(|| nix_store_path(req.requested))
        {
            return Some(nix_refusal(path, &store));
        }
        // 2. A macOS preferences domain is owned by cfprefsd (V34).
        if let Some(domain) = preferences_domain(path) {
            return Some(error_hint(
                ErrorCode::Managed,
                format!(
                    "`{}` is a macOS preferences domain (`{domain}`): owned by cfprefsd (V34)",
                    path.display()
                ),
                format!(
                    "owned by cfprefsd; use `defaults write {domain} {}`",
                    defaults_argument(req.cell, req.value)
                ),
            ));
        }
        // 3. SIP-protected system locations (V35).
        if is_sip_protected(path) {
            return Some(error_hint(
                ErrorCode::Forbidden,
                format!(
                    "`{}` is guarded by System Integrity Protection (V35)",
                    path.display()
                ),
                "protected by SIP; not writable even as root",
            ));
        }
        // 4. System directories that need elevation (D17): the exact command line.
        if needs_elevation(path) {
            let command = elevation_command(path, req.cell, req.op, req.value);
            return Some(error_hint(
                ErrorCode::NeedsElevation,
                format!(
                    "`{}` is under a system directory that codex does not own: the write needs \
                     elevation",
                    path.display()
                ),
                command,
            ));
        }
        // 5. A Homebrew keg file is package-owned.
        if let Some(owner) =
            brew_formula(path).or_else(|| req.meta.managed_by_brew.then_some(Formula::Xattr))
        {
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("config");
            let owning = match &owner {
                Formula::Named(name) => format!("/opt/homebrew/etc/{name}/{file_name}"),
                Formula::Xattr => format!("/opt/homebrew/etc/{file_name}"),
            };
            return Some(error_hint(
                ErrorCode::Managed,
                format!(
                    "`{}` is a Homebrew keg file (package-owned)",
                    path.display()
                ),
                format!(
                    "package-owned; the owning config is {owning}; this file will be replaced on \
                     upgrade"
                ),
            ));
        }
        // 6. A T0 file owned by root with mode 0444.
        if req.meta.uid == 0 && req.meta.mode & 0o777 == 0o444 {
            let command = elevation_command(path, req.cell, req.op, req.value);
            return Some(error_hint(
                ErrorCode::NotWritable,
                format!(
                    "`{}` is a T0 file owned by root with mode 0444: not writable by this user",
                    path.display()
                ),
                format!(
                    "owner root (uid 0), mode 0444; run `{command}` as root if this file is meant \
                     to be edited"
                ),
            ));
        }
        // 7. W7: a regular file only.
        if !req.meta.is_regular {
            return Some(error(
                ErrorCode::UnsafePath,
                format!(
                    "`{}` is not a regular file: a device, fifo, socket or directory cannot be \
                     replaced (W7)",
                    path.display()
                ),
            ));
        }
        // 8. W7: a hard link is refused unless the caller passed --break-link.
        if req.meta.nlink > 1 && !req.break_link {
            let nlink = req.meta.nlink;
            return Some(error_hint(
                ErrorCode::UnsafePath,
                format!(
                    "`{}` has nlink={nlink}: it is a hard link, replacing it would break the link \
                     (W7)",
                    path.display()
                ),
                format!("nlink={nlink}; replacing breaks the link; pass --break-link to proceed"),
            ));
        }
        None
    }

    /// Whether a directory is writable for the commit's temporary file: any write bit on its
    /// mode (M1 checks the mode bits, not ACLs or the effective user).
    pub fn dir_writable(meta: &FileMeta) -> bool {
        meta.mode & 0o222 != 0
    }
}

/// The `E_DIR_NOT_WRITABLE` refusal for a parent directory whose mode carries no write bit.
pub(crate) fn dir_not_writable(dir: &Path, meta: &FileMeta) -> Option<CodexError> {
    if Refusals::dir_writable(meta) {
        None
    } else {
        Some(error_hint(
            ErrorCode::DirNotWritable,
            format!(
                "the directory `{}` is not writable (mode {}): a temporary file cannot be placed \
                 beside the target",
                dir.display(),
                meta.mode_octal()
            ),
            "the commit replaces the file through a temporary file in the same directory",
        ))
    }
}

/// The exact `sudo codex-elevated` command line for this target, op and value (D17).
pub fn elevation_command(file: &Path, cell: &CellPath, op: Op, value: &DataValue) -> String {
    match op {
        Op::Rollback => format!(
            "sudo codex-elevated rollback --file {} {cell}",
            file.display()
        ),
        _ => format!(
            "sudo codex-elevated set --file {} {cell} {} {}",
            file.display(),
            op.symbol(),
            value.to_json()
        ),
    }
}

/// Is `path` under `/nix/store`? Returns the store path (`/nix/store/<entry>`) when it is.
pub(crate) fn nix_store_path(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let rest = text.strip_prefix("/nix/store/")?;
    let first = rest.split('/').next().unwrap_or("");
    if first.is_empty() {
        Some("/nix/store".to_string())
    } else {
        Some(format!("/nix/store/{first}"))
    }
}

/// The `/nix/store` refusal (V33) for a store path (the hint names the store path).
pub(crate) fn nix_refusal(path: &Path, store: &str) -> CodexError {
    error_hint(
        ErrorCode::Managed,
        format!(
            "`{}` is managed by home-manager (a link into the Nix store, V33)",
            path.display()
        ),
        format!(
            "managed by home-manager: the value comes from {store}; edit the module, or \
             `set --detach` to break the link (next activation will move your file to *.backup)"
        ),
    )
}

/// The preferences domain of a `Library/Preferences/<domain>.plist` path.
fn preferences_domain(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let marker = "/Library/Preferences/";
    let index = text.rfind(marker)?;
    let rest = &text[index + marker.len()..];
    if rest.contains('/') {
        return None;
    }
    rest.strip_suffix(".plist").map(|domain| domain.to_string())
}

/// The `defaults write` argument tail: `<key> -<type> <value>`.
fn defaults_argument(cell: &CellPath, value: &DataValue) -> String {
    let key = cell
        .segments
        .iter()
        .rev()
        .find_map(|segment| match &segment.kind {
            SegmentKind::Key(name) => Some(name.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "key".to_string());
    let (flag, rendered) = match value {
        DataValue::Bool(flag) => ("bool", flag.to_string()),
        DataValue::Int(number) => ("int", number.to_string()),
        DataValue::Float(number) => ("float", number.to_string()),
        DataValue::Str(text) => ("string", text.clone()),
        DataValue::List(items) => ("array", defaults_array(items)),
        DataValue::Map(map) => ("dict", defaults_dict(map)),
        other => ("string", other.to_json().to_string()),
    };
    format!("{key} -{flag} {rendered}")
}

fn defaults_array(items: &[DataValue]) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|item| match item {
            DataValue::Str(text) => text.clone(),
            other => other.to_json().to_string(),
        })
        .collect();
    format!("({})", parts.join(", "))
}

fn defaults_dict(map: &Map) -> String {
    let parts: Vec<String> = map
        .iter()
        .map(|(key, item)| match item {
            DataValue::Str(text) => format!("{key} = {text};"),
            other => format!("{key} = {};", other.to_json()),
        })
        .collect();
    format!("{{ {} }}", parts.join(" "))
}

fn is_sip_protected(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text == "/usr/bin"
        || text.starts_with("/usr/bin/")
        || text == "/System"
        || text.starts_with("/System/")
}

fn needs_elevation(path: &Path) -> bool {
    let text = path.to_string_lossy();
    for prefix in ["/etc", "/Library", "/usr/local/etc"] {
        if text == prefix || text.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    false
}

/// Who a Homebrew keg file belongs to: the formula prefix or the `@managed_by=brew` xattr.
enum Formula {
    Named(String),
    Xattr,
}

fn brew_formula(path: &Path) -> Option<Formula> {
    let text = path.to_string_lossy();
    for prefix in ["/opt/homebrew/Cellar/", "/opt/homebrew/opt/"] {
        if let Some(rest) = text.strip_prefix(prefix)
            && let Some(name) = rest.split('/').next()
            && !name.is_empty()
        {
            return Some(Formula::Named(name.to_string()));
        }
    }
    None
}

/// The path-component rule: absolute, no `..`, no `~user`; `~` and `~/` expand against `home`.
pub(crate) fn expand_and_check(path: &Path, home: Option<&Path>) -> Result<PathBuf, CodexError> {
    let text = path.to_str().ok_or_else(|| {
        error(
            ErrorCode::UnsafePath,
            "the target path is not valid UTF-8: refused",
        )
    })?;
    let expanded = if text == "~" {
        return Err(error(
            ErrorCode::UnsafePath,
            "`~` alone is not a file path: name a file under it",
        ));
    } else if let Some(rest) = text.strip_prefix("~/") {
        let home =
            home.ok_or_else(|| error(ErrorCode::UnsafePath, "cannot expand `~`: HOME is not set"))?;
        home.join(rest)
    } else if text.starts_with('~') {
        return Err(error(
            ErrorCode::UnsafePath,
            format!("`{text}`: `~user` paths are not supported: give an absolute path"),
        ));
    } else {
        PathBuf::from(text)
    };
    if !expanded.is_absolute() {
        return Err(error(
            ErrorCode::UnsafePath,
            format!(
                "the target path `{}` is not absolute: codex edits only absolute paths",
                expanded.display()
            ),
        ));
    }
    for component in expanded.components() {
        match component {
            Component::ParentDir => {
                return Err(error(
                    ErrorCode::UnsafePath,
                    format!(
                        "the target path `{}` contains a `..` component: refused (V45)",
                        expanded.display()
                    ),
                ));
            }
            Component::Prefix(_) => {
                return Err(error(
                    ErrorCode::UnsafePath,
                    format!(
                        "the target path `{}` has an unsupported prefix",
                        expanded.display()
                    ),
                ));
            }
            Component::CurDir | Component::RootDir | Component::Normal(_) => {}
        }
    }
    Ok(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_predicates() {
        assert_eq!(
            nix_store_path(Path::new("/nix/store/abc123-source/home/.config/foo")),
            Some("/nix/store/abc123-source".to_string())
        );
        assert_eq!(nix_store_path(Path::new("/home/u/.config/foo")), None);
        assert_eq!(
            preferences_domain(Path::new(
                "/Users/u/Library/Preferences/com.example.app.plist"
            )),
            Some("com.example.app".to_string())
        );
        assert_eq!(
            preferences_domain(Path::new("/Library/Preferences/.GlobalPreferences.plist")),
            Some(".GlobalPreferences".to_string())
        );
        assert_eq!(
            preferences_domain(Path::new("/Users/u/Library/Preferences/sub/x.plist")),
            None
        );
        assert!(is_sip_protected(Path::new("/usr/bin/foo")));
        assert!(is_sip_protected(Path::new("/System/Library/x")));
        assert!(!is_sip_protected(Path::new("/usr/local/bin/foo")));
        assert!(needs_elevation(Path::new("/etc/foo.conf")));
        assert!(needs_elevation(Path::new("/Library/foo")));
        assert!(needs_elevation(Path::new("/usr/local/etc/foo")));
        assert!(!needs_elevation(Path::new("/usr/local/bin/foo")));
        assert!(matches!(
            brew_formula(Path::new("/opt/homebrew/Cellar/demo/1.2/etc/demo.conf")),
            Some(Formula::Named(name)) if name == "demo"
        ));
        assert!(matches!(
            brew_formula(Path::new("/opt/homebrew/opt/demo/etc/demo.conf")),
            Some(Formula::Named(name)) if name == "demo"
        ));
        assert!(brew_formula(Path::new("/opt/homebrew/share/x")).is_none());
    }

    #[test]
    fn expand_and_check_rules() {
        let home = Path::new("/Users/tester");
        assert_eq!(
            expand_and_check(Path::new("~/x/y"), Some(home)).unwrap(),
            PathBuf::from("/Users/tester/x/y")
        );
        assert_eq!(
            expand_and_check(Path::new("/abs/x"), Some(home)).unwrap(),
            PathBuf::from("/abs/x")
        );
        let err = expand_and_check(Path::new("relative/x"), Some(home)).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnsafePath);
        let err = expand_and_check(Path::new("/abs/../escape"), Some(home)).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnsafePath);
        assert!(err.to_payload().message.contains(".."));
        let err = expand_and_check(Path::new("~other/x"), Some(home)).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnsafePath);
        let err = expand_and_check(Path::new("~"), Some(home)).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnsafePath);
    }

    #[test]
    fn elevation_command_renders_the_cli_form() {
        let cell = codex_proto::parse_path("root.k").unwrap();
        assert_eq!(
            elevation_command(
                Path::new("/etc/app.conf"),
                &cell,
                Op::Set,
                &DataValue::Int(4)
            ),
            "sudo codex-elevated set --file /etc/app.conf root.k = 4"
        );
        assert_eq!(
            elevation_command(
                Path::new("/etc/app.conf"),
                &cell,
                Op::SetAppend,
                &DataValue::Str("x".into())
            ),
            "sudo codex-elevated set --file /etc/app.conf root.k += \"x\""
        );
        assert_eq!(
            elevation_command(
                Path::new("/etc/app.conf"),
                &cell,
                Op::Rollback,
                &DataValue::Null
            ),
            "sudo codex-elevated rollback --file /etc/app.conf root.k"
        );
    }
}
