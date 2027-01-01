//! `codex-mount-fuse` — the thin libfuse(-t) adapter over `codex-vfs` (2-R100 §13; ORD-190 / T194).
//!
//! The filesystem lives in [`codex_vfs`] (`Volume`, `ShareSource`); this binary only translates:
//! `--driver fuse-t --alias <a> --node <id> --addr <addr> --share <name> --prefix <p>
//! --mountpoint <m> [--ro]` connects to the peer, opens the share as a `ShareSource`, and hands
//! the FUSE callbacks (in `csrc/fuset_adapter.c`, libfuse 2.9 as FUSE-T ships it) the `Volume`
//! calls. Built without FUSE-T (CI Linux, a Mac without the library) the binary is a stub that
//! exits with the typed `E_MOUNT_NO_DRIVER`.
//!
//! Mount options: `fsname=codex:<alias>`, `volname=codex <alias>`, `subtype=codex-<driver>`,
//! `default_permissions`, `backend=nfs` (FUSE-T's default), plus `ro` when the mount is
//! read-only or the share cannot publish.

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
    mountpoint: String,
    read_only: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        driver: "fuse-t".to_string(),
        alias: String::new(),
        node: String::new(),
        addr: String::new(),
        share: String::new(),
        prefix: String::new(),
        mountpoint: String::new(),
        read_only: false,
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
            "--mountpoint" => args.mountpoint = value()?,
            "--ro" => args.read_only = true,
            "--fg" => {}
            other => return Err(format!("unknown argument `{other}`")),
        }
        index += 1;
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
        "backend=nfs".to_string(),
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

    use codex_vfs::{Kind, VfsError, Volume};

    use super::{Args, mount_options};
    use codex_vfs::share::{ShareOptions, ShareSource};

    fn state_dir() -> std::path::PathBuf {
        codex_netnode::state::default_state_dir()
    }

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

    static VOLUME: OnceLock<Box<dyn Volume>> = OnceLock::new();

    fn volume() -> &'static dyn Volume {
        VOLUME
            .get()
            .expect("the volume is installed before the mount")
            .as_ref()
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
        let _ = flags;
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
        _path: *const c_char,
        _name: *const c_char,
        _buf: *mut c_char,
        _size: u32,
    ) -> c_int {
        -45 // ENOTSUP: the share carries no extended attributes
    }

    /// Open the share and run the libfuse-t loop in the foreground (returns when unmounted).
    pub fn run(args: &Args) -> Result<i32, String> {
        let options = ShareOptions {
            name: args.share.clone(),
            prefix: args.prefix.clone(),
            state_dir: state_dir(),
            read_only: args.read_only,
            alias: args.alias.clone(),
        };
        let source = ShareSource::open(&options).map_err(|error| format!("{error}"))?;
        let read_only = source.read_only();
        let _ = VOLUME.set(Box::new(source) as Box<dyn Volume>);
        let program = CString::new("codex-mount-fuse").map_err(|error| error.to_string())?;
        let mountpoint =
            CString::new(args.mountpoint.clone()).map_err(|error| error.to_string())?;
        let opts =
            CString::new(mount_options(args, read_only)).map_err(|error| error.to_string())?;
        eprintln!(
            "codex-mount-fuse: share {} at {} ({})…",
            args.share,
            args.mountpoint,
            opts.to_string_lossy()
        );
        let code = unsafe { codex_fuset_run(program.as_ptr(), mountpoint.as_ptr(), opts.as_ptr()) };
        eprintln!("codex-mount-fuse: the mount loop returned {code}");
        Ok(code)
    }

    #[allow(dead_code)]
    fn _assert_send_sync() {
        fn check<T: Send + Sync>() {}
        check::<ShareSource>();
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&argv) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("codex-mount-fuse: {message}");
            std::process::exit(2);
        }
    };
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
            mountpoint: "/tmp/mnt".to_string(),
            read_only: false,
        }
    }

    #[test]
    fn parse_args_takes_the_planned_argv() {
        let argv: Vec<String> = [
            "--driver",
            "fuse-t",
            "--alias",
            "titan",
            "--node",
            "n",
            "--addr",
            "127.0.0.1:7000",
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
        assert!(!parsed.read_only);
        assert!(parse_args(&["--alias".to_string()]).is_err());
        assert!(
            parse_args(&[
                "--alias".to_string(),
                "a".to_string(),
                "--mountpoint".to_string(),
                "/x,y".to_string()
            ])
            .is_err()
        );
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
    }
}
