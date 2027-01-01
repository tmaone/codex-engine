//! `codex-mount-fuse` — the thin libfuse(-t) adapter over `codex-vfs` (2-R100 §13.1; ORD-190 /
//! T194, made a pure RPC client in ORD-191 / T195).
//!
//! This binary holds no filesystem semantics: the daemon `codex-mountd` owns the volume set and
//! serves one RPC endpoint per volume; the adapter connects to that endpoint as a
//! [`RemoteVolume`] and hands the FUSE callbacks (in `csrc/fuset_adapter.c`, libfuse 2.9 as
//! FUSE-T ships it) the `Volume` calls over the framed protocol.
//!
//! `--driver fuse-t --alias <a> --socket <endpoint> --mountpoint <m> [--ro]` — `--node`, `--addr`,
//! `--share` and `--prefix` are still accepted for the log line (the endpoint's `Info` is the
//! authority for name, kind, read-only and capabilities). `--capabilities [--json]` prints the
//! capability set this adapter declares and exits; it works without FUSE-T. Built without FUSE-T
//! the mount exits with the typed `E_MOUNT_NO_DRIVER`.
//!
//! Mount options: `fsname=codex:<alias>`, `volname=codex <alias>`, `subtype=codex-<driver>`,
//! `default_permissions`, `backend=<nfs|fskit>` (`nfs` is FUSE-T's default; `fskit` is FUSE-T's
//! FSKit backend, macOS 26+ — ORD-193), plus `ro` when the volume is read-only.

/// The typed capability gap when the binary was built without FUSE-T.
pub const E_MOUNT_NO_DRIVER: &str = "E_MOUNT_NO_DRIVER";

#[derive(Debug, Clone)]
struct Args {
    driver: String,
    alias: String,
    node: String,
    addr: String,
    share: String,
    prefix: String,
    socket: String,
    mountpoint: String,
    read_only: bool,
    capabilities: bool,
    backend: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        driver: "fuse-t".to_string(),
        alias: String::new(),
        node: String::new(),
        addr: String::new(),
        share: String::new(),
        prefix: String::new(),
        socket: String::new(),
        mountpoint: String::new(),
        read_only: false,
        capabilities: false,
        backend: "nfs".to_string(),
    };
    let mut index = 0;
    while index < argv.len() {
        let flag = argv[index].as_str();
        let mut value = || -> Result<String, String> {
            index += 1;
            argv.get(index)
                .cloned()
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match flag {
            "--driver" => args.driver = value()?,
            "--alias" => args.alias = value()?,
            "--node" => args.node = value()?,
            "--addr" => args.addr = value()?,
            "--share" => args.share = value()?,
            "--prefix" => args.prefix = value()?,
            "--socket" => args.socket = value()?,
            "--mountpoint" => args.mountpoint = value()?,
            "--ro" => args.read_only = true,
            "--backend" => {
                let backend = value()?;
                if backend != "nfs" && backend != "fskit" {
                    return Err(format!("`--backend` is `nfs` or `fskit`, not `{backend}`"));
                }
                args.backend = backend;
            }
            "--capabilities" => args.capabilities = true,
            "--json" => {}
            "--fg" => {}
            other => return Err(format!("unknown argument `{other}`")),
        }
        index += 1;
    }
    if args.capabilities {
        return Ok(args);
    }
    if args.socket.is_empty() {
        return Err("`--socket` (the volume endpoint from codex-mountd) is required".to_string());
    }
    if args.alias.is_empty() {
        return Err("`--alias` is required".to_string());
    }
    if args.mountpoint.is_empty() {
        return Err("`--mountpoint` is required".to_string());
    }
    if args.share.is_empty() {
        args.share = args.alias.clone();
    }
    if args.mountpoint.contains(',') {
        return Err("the mountpoint must not contain `,` (it is a libfuse `-o` value)".to_string());
    }
    Ok(args)
}

/// The libfuse-t option string for one mount.
fn mount_options(args: &Args, read_only: bool) -> String {
    let mut options = vec![
        format!("fsname=codex:{}", args.alias),
        format!("volname=codex {}", args.alias),
        format!("subtype=codex-{}", args.driver),
        "default_permissions".to_string(),
        format!("backend={}", args.backend),
    ];
    if read_only {
        options.push("ro".to_string());
    }
    options.join(",")
}

#[cfg(fuset)]
#[allow(unreachable_pub)]
mod adapter {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::sync::OnceLock;

    use codex_vfs::remote::RemoteVolume;
    use codex_vfs::{Kind, VfsError, Volume};

    use super::{Args, mount_options};

    /// The attribute struct the C shim fills (mirrors `codex_attr` in `fuset_adapter.h`).
    #[repr(C)]
    pub struct CodexAttr {
        size: u64,
        mode: u32,
        uid: u32,
        gid: u32,
        nlink: u32,
        mtime: u64,
        blocks: u64,
    }

    type DirCb = extern "C" fn(*mut c_void, *const c_char, u32);

    unsafe extern "C" {
        fn codex_fuset_run(
            argv0: *const c_char,
            mountpoint: *const c_char,
            opts: *const c_char,
        ) -> c_int;
    }

    static VOLUME: OnceLock<RemoteVolume> = OnceLock::new();

    fn volume() -> &'static RemoteVolume {
        VOLUME
            .get()
            .expect("the volume endpoint is connected before the mount")
    }

    fn path_of<'a>(path: *const c_char) -> std::borrow::Cow<'a, str> {
        if path.is_null() {
            return std::borrow::Cow::Borrowed("/");
        }
        unsafe { CStr::from_ptr(path) }.to_string_lossy()
    }

    fn status(result: Result<(), VfsError>) -> c_int {
        match result {
            Ok(()) => 0,
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_getattr(path: *const c_char, out: *mut CodexAttr) -> c_int {
        if out.is_null() {
            return -22;
        }
        match volume().getattr(&path_of(path)) {
            Ok(attr) => {
                let value = CodexAttr {
                    size: attr.size,
                    mode: attr.mode,
                    uid: 501,
                    gid: 20,
                    nlink: attr.nlink,
                    mtime: attr.mtime,
                    blocks: attr.size.div_ceil(512),
                };
                unsafe { out.write(value) };
                0
            }
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_readdir(
        path: *const c_char,
        callback: Option<DirCb>,
        context: *mut c_void,
    ) -> c_int {
        let Some(callback) = callback else {
            return -22;
        };
        match volume().readdir(&path_of(path)) {
            Ok(entries) => {
                for entry in entries {
                    if let Ok(name) = CString::new(entry.name.clone()) {
                        callback(context, name.as_ptr(), entry.kind.mode());
                    }
                }
                0
            }
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_open(path: *const c_char, flags: c_int) -> c_int {
        let access_mode = flags & 3;
        if access_mode != 0 && volume().read_only() {
            return -30; // EROFS
        }
        status(volume().getattr(&path_of(path)).map(|_| ()))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_read(
        path: *const c_char,
        offset: u64,
        buf: *mut c_char,
        size: u32,
    ) -> c_int {
        if buf.is_null() {
            return -22;
        }
        match volume().read(&path_of(path), offset, size) {
            Ok(bytes) => {
                if !bytes.is_empty() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.cast::<u8>(), bytes.len())
                    };
                }
                c_int::try_from(bytes.len()).unwrap_or(0)
            }
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_write(
        path: *const c_char,
        offset: u64,
        buf: *const c_char,
        size: u32,
    ) -> c_int {
        if buf.is_null() {
            return -22;
        }
        let data = unsafe { std::slice::from_raw_parts(buf.cast::<u8>(), size as usize) };
        match volume().write(&path_of(path), offset, data) {
            Ok(written) => c_int::try_from(written).unwrap_or(0),
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_flush(path: *const c_char) -> c_int {
        status(volume().flush(&path_of(path)))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_create(path: *const c_char, mode: u32) -> c_int {
        status(volume().create(&path_of(path), mode))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_unlink(path: *const c_char) -> c_int {
        status(volume().unlink(&path_of(path)))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_mkdir(path: *const c_char, mode: u32) -> c_int {
        status(volume().mkdir(&path_of(path), mode))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_rmdir(path: *const c_char) -> c_int {
        status(volume().rmdir(&path_of(path)))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_rename(from: *const c_char, to: *const c_char) -> c_int {
        status(volume().rename(&path_of(from), &path_of(to)))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_truncate(path: *const c_char, size: u64) -> c_int {
        status(volume().truncate(&path_of(path), size))
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_statfs(
        files: *mut u64,
        used: *mut u64,
        block_size: *mut u64,
        total: *mut u64,
    ) -> c_int {
        match volume().statfs() {
            Ok(stats) => {
                unsafe {
                    files.write(stats.files);
                    used.write(stats.used_bytes);
                    block_size.write(stats.block_size);
                    total.write(stats.total_bytes);
                }
                0
            }
            Err(error) => -error.errno(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_access(path: *const c_char, mask: c_int) -> c_int {
        let attr = match volume().getattr(&path_of(path)) {
            Ok(attr) => attr,
            Err(error) => return -error.errno(),
        };
        // W_OK is 2; a read-only volume (or a read-only file) refuses the write check
        if mask & 2 != 0 && (volume().read_only() || attr.mode & 0o222 == 0) {
            return -13; // EACCES
        }
        let _ = Kind::File;
        0
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn codex_fs_getxattr(
        path: *const c_char,
        name: *const c_char,
        buf: *mut c_char,
        size: u32,
    ) -> c_int {
        let name = path_of(name).to_string();
        match volume().getxattr(&path_of(path), &name) {
            Ok(Some(value)) => {
                if size == 0 {
                    return c_int::try_from(value.len()).unwrap_or(-5);
                }
                if u32::try_from(value.len()).unwrap_or(u32::MAX) > size || buf.is_null() {
                    return -34; // ERANGE
                }
                unsafe {
                    std::ptr::copy_nonoverlapping(value.as_ptr(), buf.cast::<u8>(), value.len())
                };
                c_int::try_from(value.len()).unwrap_or(0)
            }
            Ok(None) => -93, // ENOATTR (macOS)
            Err(error) => -error.errno(),
        }
    }

    /// Connect to the volume endpoint and run the libfuse-t loop in the foreground (returns when
    /// unmounted).
    pub fn run(args: &Args) -> Result<i32, String> {
        let remote = RemoteVolume::connect(std::path::Path::new(&args.socket))?;
        let read_only = remote.read_only() || args.read_only;
        eprintln!(
            "codex-mount-fuse: volume {} ({} {}) from {} — {} bytes declared…",
            remote.info().name,
            remote.info().kind,
            remote.info().protocol,
            args.socket,
            remote.info().capabilities.missing().len()
        );
        if VOLUME.set(remote).is_err() {
            return Err("the volume endpoint is already installed".to_string());
        }
        let program = CString::new("codex-mount-fuse").map_err(|error| error.to_string())?;
        let mountpoint =
            CString::new(args.mountpoint.clone()).map_err(|error| error.to_string())?;
        let opts =
            CString::new(mount_options(args, read_only)).map_err(|error| error.to_string())?;
        eprintln!(
            "codex-mount-fuse: {} at {} ({})…",
            args.alias,
            args.mountpoint,
            opts.to_string_lossy()
        );
        let code = unsafe { codex_fuset_run(program.as_ptr(), mountpoint.as_ptr(), opts.as_ptr()) };
        eprintln!("codex-mount-fuse: the mount loop returned {code}");
        Ok(code)
    }
}

/// The adapter entry (`codexd mount-fuse …`, ORD-200 / T204): run the libfuse(-t) adapter.
pub fn run() {
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().is_some_and(|arg| arg == "mount-fuse") {
        argv.remove(0);
    }
    let args = match parse_args(&argv) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("codex-mount-fuse: {message}");
            std::process::exit(2);
        }
    };
    if args.capabilities {
        let caps = if args.backend == "fskit" {
            codex_vfs::caps::Capabilities::fuse_t_fskit()
        } else {
            codex_vfs::caps::Capabilities::fuse_t()
        };
        match serde_json::to_string(&caps) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("codex-mount-fuse: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    #[cfg(not(fuset))]
    {
        let _ = &args;
        eprintln!(
            "{E_MOUNT_NO_DRIVER}: codex-mount-fuse was built without FUSE-T (fuse/fuse.h and libfuse-t.dylib were not found at build time): the mount is an optimisation — the address layer still works; install FUSE-T to mount"
        );
        std::process::exit(2);
    }
    #[cfg(fuset)]
    {
        match adapter::run(&args) {
            Ok(0) => {}
            Ok(code) => {
                eprintln!("codex-mount-fuse: the mount loop exited with {code}");
                std::process::exit(if code == 0 { 0 } else { 1 });
            }
            Err(message) => {
                eprintln!("codex-mount-fuse: {message}");
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Args {
        Args {
            driver: "fuse-t".to_string(),
            alias: "titan".to_string(),
            node: "n".to_string(),
            addr: "127.0.0.1:7000".to_string(),
            share: "titan".to_string(),
            prefix: String::new(),
            socket: "/tmp/codex-mountd-0123456789abcdef/v1.sock".to_string(),
            mountpoint: "/tmp/mnt".to_string(),
            read_only: false,
            capabilities: false,
            backend: "nfs".to_string(),
        }
    }

    #[test]
    fn parse_args_takes_the_planned_argv() {
        let argv: Vec<String> = [
            "--driver",
            "fuse-t",
            "--alias",
            "titan",
            "--socket",
            "/tmp/codex-mountd-0123456789abcdef/v1.sock",
            "--prefix",
            "",
            "--mountpoint",
            "/tmp/mnt",
        ]
        .iter()
        .map(|value| (*value).to_string())
        .collect();
        let parsed = parse_args(&argv).expect("args");
        assert_eq!(parsed.alias, "titan");
        assert_eq!(parsed.share, "titan", "the share defaults to the alias");
        assert_eq!(parsed.prefix, "");
        assert_eq!(parsed.mountpoint, "/tmp/mnt");
        assert_eq!(parsed.socket, "/tmp/codex-mountd-0123456789abcdef/v1.sock");
        assert!(!parsed.read_only);
        assert!(
            parse_args(&["--alias".to_string()]).is_err(),
            "--socket is required"
        );
        assert!(
            parse_args(&[
                "--alias".to_string(),
                "a".to_string(),
                "--socket".to_string(),
                "/tmp/s".to_string(),
                "--mountpoint".to_string(),
                "/x,y".to_string()
            ])
            .is_err()
        );
        // --capabilities needs no endpoint and no mountpoint
        let caps = parse_args(&["--capabilities".to_string(), "--json".to_string()]).expect("caps");
        assert!(caps.capabilities);
    }

    #[test]
    fn mount_options_carry_the_plan_and_the_read_only_flag() {
        let options = mount_options(&args(), false);
        assert_eq!(
            options,
            "fsname=codex:titan,volname=codex titan,subtype=codex-fuse-t,default_permissions,backend=nfs"
        );
        let read_only = mount_options(&args(), true);
        assert!(read_only.ends_with(",ro"), "{read_only}");
        let mut fskit = args();
        fskit.backend = "fskit".to_string();
        assert!(mount_options(&fskit, false).ends_with("backend=fskit"));
        let parsed = parse_args(
            &[
                "--alias",
                "a",
                "--socket",
                "/tmp/s",
                "--mountpoint",
                "/tmp/m",
                "--backend",
                "fskit",
            ]
            .iter()
            .map(|value| (*value).to_string())
            .collect::<Vec<_>>(),
        )
        .expect("fskit argv");
        assert_eq!(parsed.backend, "fskit");
        assert!(
            parse_args(
                &[
                    "--alias",
                    "a",
                    "--socket",
                    "/tmp/s",
                    "--mountpoint",
                    "/tmp/m",
                    "--backend",
                    "smb"
                ]
                .iter()
                .map(|value| (*value).to_string())
                .collect::<Vec<_>>()
            )
            .is_err(),
            "only nfs and fskit"
        );
    }
}
