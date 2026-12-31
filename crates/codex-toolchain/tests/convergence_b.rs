//! T171 convergence B — ensure chains per manager, man `.TP` macros, family licences, the
//! content-hash card key and the PATH-only system probe.

use std::path::{Path, PathBuf};

use codex_toolchain::{
    CardStore, Families, SYSTEM_PROBE_TOOLS, extract, ground_cached, probe_from_dir, probe_system,
};

/// A tiny temp dir (std only — this crate has no `tempfile` dev-dependency).
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("codex-tb-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).expect("mkdir temp");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(dir: &Path, bin: &str, help: &str, man: &str) -> PathBuf {
    let exe = dir.join(bin);
    std::fs::write(&exe, b"#!/bin/sh\n").expect("write exe");
    std::fs::write(dir.join(format!("{bin}.help")), help).expect("write help");
    std::fs::write(dir.join(format!("{bin}.man")), man).expect("write man");
    exe
}

const MAN_TP: &str = r#".SH NAME
tool \- does things
.SH OPTIONS
.TP
.BR \-\-glob " \fIpattern\fR"
Only match the pattern.
Multiple lines of description.
.TP
.B \-\-color
Always colourise the output.
.IP "\-\-jobs \fIN\fR" 4
Run N jobs in parallel.
.SH EXAMPLES
nothing here
"#;

#[test]
fn man_tp_and_ip_paragraphs_yield_options() {
    let dir = TempDir::new();
    fixture(dir.path(), "tool", "usage: tool [options]\n", MAN_TP);
    let probe = probe_from_dir(dir.path(), "tool", "/fixture/bin/tool");
    let card = extract(&probe, "linux");
    let names: Vec<&str> = card.options.iter().map(|o| o.name.as_str()).collect();
    assert!(names.contains(&"--glob"), "{names:?}");
    assert!(names.contains(&"--color"), "{names:?}");
    assert!(names.contains(&"--jobs"), "{names:?}");
    let glob = card
        .options
        .iter()
        .find(|o| o.name == "--glob")
        .expect("glob option");
    assert!(
        glob.description.contains("Only match the pattern"),
        "{}",
        glob.description
    );
    let color = card
        .options
        .iter()
        .find(|o| o.name == "--color")
        .expect("color option");
    assert!(
        color.description.contains("colourise"),
        "{}",
        color.description
    );
}

#[test]
fn every_family_carries_a_licence_and_unknown_stays_explicit() {
    let families = Families::builtin();
    for family in families.all() {
        assert!(
            !family.family_licence().is_empty(),
            "family {} has no licence",
            family.name
        );
        assert!(
            !family.licences.is_empty(),
            "family {} records no per-tool licences",
            family.name
        );
        for tool in &family.requires {
            let licence = family.licence_of(tool);
            assert!(!licence.is_empty(), "{tool} licence empty");
        }
    }
    let sec = families.get("sec").expect("sec family");
    assert_eq!(sec.licence_of("age"), "BSD-3-Clause");
    assert_eq!(sec.licence_of("no-such-tool"), "unknown");
}

#[test]
fn changed_help_content_regrounds_even_with_the_same_mtime() {
    let dir = TempDir::new();
    let exe = fixture(
        dir.path(),
        "tool",
        "usage: tool [options]\n",
        ".SH OPTIONS\n",
    );
    let mtime = std::fs::metadata(&exe)
        .expect("meta")
        .modified()
        .expect("mtime");
    let cache = TempDir::new();
    let store = CardStore::new(cache.path().to_path_buf());
    let first = ground_cached(
        &store,
        "tool",
        "/fixture/bin/tool",
        Some(dir.path()),
        "linux",
    );
    assert!(first.options.is_empty());
    // unchanged: the cache is served (a fresh CardStore over the same dir)
    let store2 = CardStore::new(cache.path().to_path_buf());
    let again = ground_cached(
        &store2,
        "tool",
        "/fixture/bin/tool",
        Some(dir.path()),
        "linux",
    );
    assert_eq!(first.content_hash, again.content_hash);
    // changed help, same binary mtime: the content hash changes and the card re-grounds
    std::fs::write(
        dir.path().join("tool.help"),
        "usage: tool\n  --glob PATTERN   only match\n",
    )
    .expect("rewrite help");
    let after = std::fs::metadata(&exe)
        .expect("meta")
        .modified()
        .expect("mtime");
    assert_eq!(mtime, after, "binary mtime must be unchanged for this test");
    let store3 = CardStore::new(cache.path().to_path_buf());
    let regrounded = ground_cached(
        &store3,
        "tool",
        "/fixture/bin/tool",
        Some(dir.path()),
        "linux",
    );
    assert_ne!(first.content_hash, regrounded.content_hash);
    assert!(
        regrounded.options.iter().any(|o| o.name == "--glob"),
        "re-grounded card should carry --glob: {:?}",
        regrounded
            .options
            .iter()
            .map(|o| &o.name)
            .collect::<Vec<_>>()
    );
}

#[test]
fn system_probe_lists_path_tools_only() {
    let dir = TempDir::new();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let git = bin.join("git");
    std::fs::write(&git, "#!/bin/sh\n").expect("write");
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let probe = probe_system(&bin.to_string_lossy());
    assert!(
        probe.found.contains(&"git".to_string()),
        "{:?}",
        probe.found
    );
    assert!(probe.missing.contains(&"nix".to_string()));
    assert_eq!(probe.count, probe.found.len());
    assert_eq!(
        probe.found.len() + probe.missing.len(),
        SYSTEM_PROBE_TOOLS.len()
    );
}
