//! T204 (ORD-200): the engine links the mount adapters (`codex-mount-fuse`, ORD-190/ORD-194).
//! On macOS the FUSE-T adapter links `libfuse-t.dylib`, which lives outside the default dyld
//! search path; the adapter crate sets the rpath for its own targets only, so the engine binary —
//! the one the `codexd mount-fuse` subcommand runs in — carries the rpath here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FUSE_T_LIB");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(explicit) = std::env::var("FUSE_T_LIB") {
        candidates.push(std::path::PathBuf::from(explicit));
    }
    candidates.push(std::path::PathBuf::from("/usr/local/lib"));
    candidates.push(std::path::PathBuf::from("/opt/homebrew/lib"));
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(std::path::PathBuf::from(home).join(".local/share/fuse-t"));
    }
    for dir in candidates {
        let present =
            dir.join("libfuse-t.dylib").exists() || dir.join("libfuse-t.1.dylib").exists();
        if present {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
    }
}
