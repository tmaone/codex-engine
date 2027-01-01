//! Build probe for the FUSE-T adapter (T194): find the FUSE-T headers (`fuse/fuse.h`) and the
//! library (`libfuse-t.dylib`) on macOS and compile the thin C shim; when they are absent (CI
//! Linux, a Mac without FUSE-T) nothing is compiled and the binary is built as a stub that exits
//! with the typed `E_MOUNT_NO_DRIVER` — the workspace stays buildable everywhere.

use std::path::PathBuf;

fn exists_dir(path: &str) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    if path.join("fuse/fuse.h").is_file() {
        Some(path)
    } else {
        None
    }
}

fn lib_in(dir: &str) -> Option<PathBuf> {
    let path = PathBuf::from(dir);
    if path.join("libfuse-t.dylib").exists() || path.join("libfuse-t.1.dylib").exists() {
        Some(path)
    } else {
        None
    }
}

fn main() {
    println!("cargo:rerun-if-changed=csrc/fuset_adapter.c");
    println!("cargo:rerun-if-changed=csrc/fuset_adapter.h");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FUSE_T_INCLUDE");
    println!("cargo:rerun-if-env-changed=FUSE_T_LIB");
    println!("cargo:rustc-check-cfg=cfg(fuset)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let include = std::env::var("FUSE_T_INCLUDE")
        .ok()
        .and_then(|path| exists_dir(&path))
        .or_else(|| exists_dir("/usr/local/include"))
        .or_else(|| exists_dir("/opt/homebrew/include"));
    let lib = std::env::var("FUSE_T_LIB")
        .ok()
        .and_then(|path| lib_in(&path))
        .or_else(|| lib_in("/usr/local/lib"))
        .or_else(|| lib_in("/opt/homebrew/lib"));
    let (Some(include), Some(lib)) = (include, lib) else {
        println!(
            "cargo:warning=codex-mount-fuse: FUSE-T not found (fuse/fuse.h + libfuse-t.dylib); building the stub that exits with E_MOUNT_NO_DRIVER"
        );
        return;
    };
    cc::Build::new()
        .file("csrc/fuset_adapter.c")
        .include(&include)
        .include("csrc")
        .flag("-Wno-unused-parameter")
        .define("_FILE_OFFSET_BITS", "64")
        .compile("codex_fuset_adapter");
    println!("cargo:rustc-cfg=fuset");
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
    println!("cargo:rustc-link-lib=dylib=fuse-t");
    println!("cargo:rustc-env=CODEX_FUSET_LIB={}", lib.display());
    println!("cargo:rustc-env=CODEX_FUSET_INCLUDE={}", include.display());
}
