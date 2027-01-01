//! `codex-mount-fuser-nfs` — the NFSv4.1 adapter over `codex-vfs` (2-R100 §14.3; ORD-193 / T197
//! as `fuser-nfs`; ORD-203 / T207 as the canonical `nfs` driver).
//!
//! `fuser` 0.23 with its **experimental-macos-nfs** backend: an in-process NFSv4.1 server over a
//! Unix-domain socket that macOS's own `mount_nfs` mounts (no macFUSE, no FUSE-T). The transport
//! is chosen at compile time and is the only one this crate builds; it lives in its own crate
//! (and on its own `fuser` version) so that the macFUSE FSKit transport in `codex-mount-fuser`
//! can be built in the same workspace — Cargo unifies features per package, so two transports
//! of one `fuser` version cannot coexist.
//!
//! Like `codex-mount-fuse` it holds no filesystem semantics: the daemon `codex-mountd` owns the
//! volume set and serves one RPC endpoint per volume; this binary connects to that endpoint as a
//! [`RemoteVolume`] and maps the `fuser::Filesystem` callbacks onto the [`Volume`] calls. Paths
//! are the volume's; an inode table maps each inode number to a volume path (the root is 1).
//!
//! `--alias <a> --socket <endpoint> --mountpoint <m> [--ro] [--ttl-ms <n>]`; `--capabilities
//! [--json]` prints the capability set this adapter declares and exits.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use codex_vfs::caps::Capabilities;
use codex_vfs::remote::VolumeInfo;
use codex_vfs::{Attr, Kind, RemoteVolume, VfsError, Volume, join};
use fuser::{
    AccessFlags, Config, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags, Generation,
    INodeNo, KernelConfig, LockOwner, Mode, MountOption, OpenFlags, RenameFlags, ReplyAttr,
    ReplyCreate, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyStatfs,
    ReplyWrite, ReplyXattr, Request, SetAttr, WriteFlags, XattrFlags,
};

/// The adapter name the driver table knows this transport by (`--driver nfs`).
pub const ADAPTER: &str = "nfs";

/// The capability set the adapter declares (the `codex-vfs` capability model, ORD-191).
pub fn capabilities() -> Capabilities {
    Capabilities::fuser_nfs()
}

#[derive(Debug, Clone)]
struct Args {
    alias: String,
    node: String,
    addr: String,
    share: String,
    prefix: String,
    socket: String,
    mountpoint: String,
    read_only: bool,
    capabilities: bool,
    ttl_ms: u64,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        alias: String::new(),
        node: String::new(),
        addr: String::new(),
        share: String::new(),
        prefix: String::new(),
        socket: String::new(),
        mountpoint: String::new(),
        read_only: false,
        capabilities: false,
        ttl_ms: 0,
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
            "--driver" => {
                let _ = value()?;
            }
            "--alias" => args.alias = value()?,
            "--node" => args.node = value()?,
            "--addr" => args.addr = value()?,
            "--share" => args.share = value()?,
            "--prefix" => args.prefix = value()?,
            "--socket" => args.socket = value()?,
            "--mountpoint" => args.mountpoint = value()?,
            "--ttl-ms" => {
                let raw = value()?;
                args.ttl_ms = raw
                    .parse()
                    .map_err(|_| format!("`--ttl-ms` needs a number, not `{raw}`"))?;
            }
            "--ro" => args.read_only = true,
            "--capabilities" => args.capabilities = true,
            "--json" | "--fg" => {}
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
        return Err("the mountpoint must not contain `,` (it is a mount-option value)".to_string());
    }
    Ok(args)
}

/// The `fuser` mount options for one mount: the adapter's transport plus the volume's identity.
fn mount_options(args: &Args, read_only: bool) -> Vec<MountOption> {
    let mut options = vec![
        MountOption::FSName(format!("codex:{}", args.alias)),
        MountOption::DefaultPermissions,
    ];
    // macOS drops a mount that answers nothing for five minutes; no dead timeout, and the
    // mount goes away with its process.
    options.push(MountOption::CUSTOM("deadtimeout=0".to_string()));
    options.push(MountOption::AutoUnmount);
    if read_only {
        options.push(MountOption::RO);
    }
    options
}

/// The inode table: one inode number per volume path, monotonic (an inode number is never reused).
#[derive(Debug, Default)]
struct Inodes {
    next: u64,
    by_ino: HashMap<u64, String>,
    by_path: HashMap<String, u64>,
}

impl Inodes {
    fn new() -> Self {
        let mut table = Self {
            next: 2,
            ..Self::default()
        };
        table.by_ino.insert(1, String::new());
        table.by_path.insert(String::new(), 1);
        table
    }

    fn number(&mut self, path: &str) -> INodeNo {
        if let Some(&number) = self.by_path.get(path) {
            return INodeNo(number);
        }
        let number = self.next;
        self.next += 1;
        self.by_ino.insert(number, path.to_string());
        self.by_path.insert(path.to_string(), number);
        INodeNo(number)
    }

    fn path(&self, ino: INodeNo) -> Option<String> {
        self.by_ino.get(&ino.0).cloned()
    }

    /// Forget the path→inode binding of a removed name (the inode itself stays, so an open
    /// handle keeps working; a new file of the name gets a new inode).
    fn detach(&mut self, path: &str) {
        self.by_path.remove(path);
    }

    /// Move a path and every binding under it (a rename).
    fn moved(&mut self, from: &str, to: &str) {
        let prefix = format!("{from}/");
        let moved: Vec<(String, u64)> = self
            .by_path
            .iter()
            .filter(|(path, _)| path.as_str() == from || path.starts_with(&prefix))
            .map(|(path, &number)| (path.clone(), number))
            .collect();
        for (path, number) in moved {
            self.by_path.remove(&path);
            let rest = path.strip_prefix(from).unwrap_or("");
            let target = format!("{to}{rest}");
            self.by_ino.insert(number, target.clone());
            self.by_path.insert(target, number);
        }
    }
}

fn kind_type(kind: Kind) -> FileType {
    match kind {
        Kind::File => FileType::RegularFile,
        Kind::Dir => FileType::Directory,
    }
}

fn parent_of(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((parent, _)) => parent,
        None => "",
    }
}

struct Adapter {
    volume: RemoteVolume,
    inodes: Mutex<Inodes>,
    ttl: Duration,
    uid: u32,
    gid: u32,
}

fn errno(error: VfsError) -> Errno {
    Errno::from_i32(error.errno())
}

impl Adapter {
    fn attr(&self, ino: INodeNo, attr: &Attr) -> FileAttr {
        let seconds = Duration::from_secs(attr.mtime);
        let time = UNIX_EPOCH + seconds;
        FileAttr {
            ino,
            size: attr.size,
            blocks: attr.size.div_ceil(512),
            atime: time,
            mtime: time,
            ctime: time,
            crtime: time,
            kind: kind_type(attr.kind),
            perm: (attr.mode & 0o7777) as u16,
            nlink: attr.nlink,
            uid: self.uid,
            gid: self.gid,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        }
    }

    fn path_of(&self, ino: INodeNo) -> Result<String, Errno> {
        self.inodes
            .lock()
            .map_err(|_| Errno::EIO)?
            .path(ino)
            .ok_or(Errno::ENOENT)
    }

    fn child(&self, parent: INodeNo, name: &OsStr) -> Result<(String, String), Errno> {
        let parent_path = self.path_of(parent)?;
        let name = name.to_str().ok_or(Errno::EINVAL)?;
        let path = join(&parent_path, name);
        Ok((parent_path, path))
    }

    fn entry_of(&self, path: &str) -> Result<(INodeNo, FileAttr), Errno> {
        let attr = self.volume.getattr(path).map_err(errno)?;
        let ino = self.inodes.lock().map_err(|_| Errno::EIO)?.number(path);
        Ok((ino, self.attr(ino, &attr)))
    }
}

fn reply_entry(reply: ReplyEntry, result: Result<(FileAttr, Duration), Errno>) {
    match result {
        Ok((attr, ttl)) => reply.entry(&ttl, &attr, Generation(0)),
        Err(error) => reply.error(error),
    }
}

fn reply_attr(reply: ReplyAttr, result: Result<(FileAttr, Duration), Errno>) {
    match result {
        Ok((attr, ttl)) => reply.attr(&ttl, &attr),
        Err(error) => reply.error(error),
    }
}

fn reply_empty(reply: ReplyEmpty, result: Result<(), Errno>) {
    match result {
        Ok(()) => reply.ok(),
        Err(error) => reply.error(error),
    }
}

impl Filesystem for Adapter {
    fn init(&mut self, _req: &Request, _config: &mut KernelConfig) -> std::io::Result<()> {
        Ok(())
    }

    fn lookup(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        reply_entry(
            reply,
            (|| {
                let (_, path) = self.child(parent, name)?;
                let (ino, attr) = self.entry_of(&path)?;
                let _ = ino;
                Ok((attr, self.ttl))
            })(),
        );
    }

    fn getattr(&self, _req: &Request, ino: INodeNo, _fh: Option<FileHandle>, reply: ReplyAttr) {
        reply_attr(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                let attr = self.volume.getattr(&path).map_err(errno)?;
                Ok((self.attr(ino, &attr), self.ttl))
            })(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn setattr(
        &self,
        _req: &Request,
        ino: INodeNo,
        changes: SetAttr,
        _fh: Option<FileHandle>,
        _kill_suid_gid: bool,
        reply: ReplyAttr,
    ) {
        reply_attr(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                if let Some(size) = changes.size {
                    self.volume.truncate(&path, size).map_err(errno)?;
                }
                let attr = self.volume.getattr(&path).map_err(errno)?;
                Ok((self.attr(ino, &attr), Duration::ZERO))
            })(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn mkdir(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        mode: Mode,
        _umask: Mode,
        _owner: fuser::Owner,
        _security_contexts: &[fuser::SecurityContext<'_>],
        reply: ReplyEntry,
    ) {
        reply_entry(
            reply,
            (|| {
                let (_, path) = self.child(parent, name)?;
                self.volume
                    .mkdir(&path, u32::from(mode.bits()))
                    .map_err(errno)?;
                let (_, attr) = self.entry_of(&path)?;
                Ok((attr, self.ttl))
            })(),
        );
    }

    fn unlink(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        reply_empty(
            reply,
            (|| {
                let (_, path) = self.child(parent, name)?;
                self.volume.unlink(&path).map_err(errno)?;
                if let Ok(mut table) = self.inodes.lock() {
                    table.detach(&path);
                }
                Ok(())
            })(),
        );
    }

    fn rmdir(&self, _req: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        reply_empty(
            reply,
            (|| {
                let (_, path) = self.child(parent, name)?;
                self.volume.rmdir(&path).map_err(errno)?;
                if let Ok(mut table) = self.inodes.lock() {
                    table.detach(&path);
                }
                Ok(())
            })(),
        );
    }

    fn rename(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        newparent: INodeNo,
        newname: &OsStr,
        _flags: RenameFlags,
        _owner: Option<fuser::Owner>,
        reply: ReplyEmpty,
    ) {
        reply_empty(
            reply,
            (|| {
                let (_, from) = self.child(parent, name)?;
                let (_, to) = self.child(newparent, newname)?;
                self.volume.rename(&from, &to).map_err(errno)?;
                if let Ok(mut table) = self.inodes.lock() {
                    table.moved(&from, &to);
                }
                Ok(())
            })(),
        );
    }

    fn open(
        &self,
        _req: &Request,
        ino: INodeNo,
        flags: OpenFlags,
        _kill_suid_gid: bool,
        reply: ReplyOpen,
    ) {
        let result = (|| {
            let path = self.path_of(ino)?;
            if flags.0 & 3 != 0 && self.volume.read_only() {
                return Err(Errno::from_i32(VfsError::ReadOnly.errno()));
            }
            self.volume.getattr(&path).map_err(errno)?;
            Ok(())
        })();
        match result {
            Ok(()) => reply.opened(FileHandle(ino.0), FopenFlags::empty()),
            Err(error) => reply.error(error),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn read(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        offset: u64,
        size: u32,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        reply: ReplyData,
    ) {
        match (|| {
            let path = self.path_of(ino)?;
            self.volume.read(&path, offset, size).map_err(errno)
        })() {
            Ok(data) => reply.data(&data),
            Err(error) => reply.error(error),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn write(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        offset: u64,
        data: &[u8],
        _write_flags: WriteFlags,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        reply: ReplyWrite,
    ) {
        match (|| {
            let path = self.path_of(ino)?;
            self.volume.write(&path, offset, data).map_err(errno)
        })() {
            Ok(written) => reply.written(written),
            Err(error) => reply.error(error),
        }
    }

    fn flush(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        _lock_owner: LockOwner,
        reply: ReplyEmpty,
    ) {
        reply_empty(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                self.volume.flush(&path).map_err(errno)
            })(),
        );
    }

    fn fsync(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        _datasync: bool,
        reply: ReplyEmpty,
    ) {
        reply_empty(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                self.volume.flush(&path).map_err(errno)
            })(),
        );
    }

    fn release(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        flush: bool,
        reply: ReplyEmpty,
    ) {
        let result = if flush {
            (|| {
                let path = self.path_of(ino)?;
                self.volume.flush(&path).map_err(errno)
            })()
        } else {
            Ok(())
        };
        reply_empty(reply, result);
    }

    fn opendir(&self, _req: &Request, ino: INodeNo, _flags: OpenFlags, reply: ReplyOpen) {
        match self.path_of(ino) {
            Ok(path) => match self.volume.getattr(&path) {
                Ok(attr) if attr.kind == Kind::Dir => {
                    reply.opened(FileHandle(ino.0), FopenFlags::empty());
                }
                Ok(_) => reply.error(Errno::from_i32(VfsError::NotDir.errno())),
                Err(error) => reply.error(errno(error)),
            },
            Err(error) => reply.error(error),
        }
    }

    fn readdir(
        &self,
        _req: &Request,
        ino: INodeNo,
        _fh: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        let result = (|| -> Result<(), Errno> {
            let path = self.path_of(ino)?;
            let entries = self.volume.readdir(&path).map_err(errno)?;
            let parent = {
                let parent_path = parent_of(&path);
                self.inodes
                    .lock()
                    .map_err(|_| Errno::EIO)?
                    .number(parent_path)
            };
            let mut items: Vec<(INodeNo, FileType, String)> = vec![
                (ino, FileType::Directory, ".".to_string()),
                (parent, FileType::Directory, "..".to_string()),
            ];
            for entry in entries {
                let child_path = join(&path, &entry.name);
                let child = self
                    .inodes
                    .lock()
                    .map_err(|_| Errno::EIO)?
                    .number(&child_path);
                items.push((child, kind_type(entry.kind), entry.name));
            }
            for (index, (child, kind, name)) in items.into_iter().enumerate() {
                if u64::try_from(index).unwrap_or(u64::MAX) < offset {
                    continue;
                }
                let next = u64::try_from(index).unwrap_or(u64::MAX) + 1;
                if reply.add(child, next, kind, &name) {
                    break;
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => reply.ok(),
            Err(error) => reply.error(error),
        }
    }

    fn releasedir(
        &self,
        _req: &Request,
        _ino: INodeNo,
        _fh: FileHandle,
        _flags: OpenFlags,
        reply: ReplyEmpty,
    ) {
        reply.ok();
    }

    fn statfs(&self, _req: &Request, _ino: INodeNo, reply: ReplyStatfs) {
        match self.volume.statfs() {
            Ok(stats) => {
                let block = u32::try_from(stats.block_size).unwrap_or(4096);
                let block = if block == 0 { 4096 } else { block };
                let blocks = stats.total_bytes / u64::from(block);
                let used = stats.used_bytes / u64::from(block);
                reply.statfs(
                    blocks,
                    blocks.saturating_sub(used),
                    blocks.saturating_sub(used),
                    stats.files,
                    stats.files,
                    block,
                    255,
                    block,
                );
            }
            Err(error) => reply.error(errno(error)),
        }
    }

    fn getxattr(&self, _req: &Request, ino: INodeNo, name: &OsStr, size: u32, reply: ReplyXattr) {
        let result = (|| {
            let path = self.path_of(ino)?;
            let name = name.to_str().ok_or(Errno::EINVAL)?;
            self.volume.getxattr(&path, name).map_err(errno)
        })();
        match result {
            Ok(Some(value)) => {
                if size == 0 {
                    reply.size(u32::try_from(value.len()).unwrap_or(u32::MAX));
                } else if value.len() <= size as usize {
                    reply.data(&value);
                } else {
                    reply.error(Errno::ERANGE);
                }
            }
            Ok(None) => reply.error(Errno::from_i32(93)),
            Err(error) => reply.error(error),
        }
    }

    fn listxattr(&self, _req: &Request, ino: INodeNo, size: u32, reply: ReplyXattr) {
        match (|| {
            let path = self.path_of(ino)?;
            self.volume.listxattr(&path).map_err(errno)
        })() {
            Ok(names) => {
                let mut bytes: Vec<u8> = Vec::new();
                for name in names {
                    bytes.extend_from_slice(name.as_bytes());
                    bytes.push(0);
                }
                if size == 0 {
                    reply.size(u32::try_from(bytes.len()).unwrap_or(u32::MAX));
                } else if bytes.len() <= size as usize {
                    reply.data(&bytes);
                } else {
                    reply.error(Errno::ERANGE);
                }
            }
            Err(error) => reply.error(error),
        }
    }

    fn setxattr(
        &self,
        _req: &Request,
        ino: INodeNo,
        name: &OsStr,
        value: &[u8],
        _flags: XattrFlags,
        _position: u32,
        _kill_sgid: bool,
        reply: ReplyEmpty,
    ) {
        reply_empty(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                let name = name.to_str().ok_or(Errno::EINVAL)?;
                self.volume.setxattr(&path, name, value).map_err(errno)
            })(),
        );
    }

    fn access(&self, _req: &Request, ino: INodeNo, mask: AccessFlags, reply: ReplyEmpty) {
        reply_empty(
            reply,
            (|| {
                let path = self.path_of(ino)?;
                let attr = self.volume.getattr(&path).map_err(errno)?;
                // W_OK is 2; a read-only volume (or a read-only file) refuses the write check.
                if mask.bits() & 2 != 0 && (self.volume.read_only() || attr.mode & 0o222 == 0) {
                    return Err(Errno::EACCES);
                }
                Ok(())
            })(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn create(
        &self,
        _req: &Request,
        parent: INodeNo,
        name: &OsStr,
        mode: Mode,
        _umask: Mode,
        _flags: OpenFlags,
        _kill_suid_gid: bool,
        _owner: fuser::Owner,
        _security_contexts: &[fuser::SecurityContext<'_>],
        reply: ReplyCreate,
    ) {
        let result = (|| {
            let (_, path) = self.child(parent, name)?;
            self.volume
                .create(&path, u32::from(mode.bits()))
                .map_err(errno)?;
            let (ino, attr) = self.entry_of(&path)?;
            Ok((attr, ino))
        })();
        match result {
            Ok((attr, ino)) => {
                reply.created(
                    &self.ttl,
                    &attr,
                    Generation(0),
                    FileHandle(ino.0),
                    FopenFlags::empty(),
                );
            }
            Err(error) => reply.error(error),
        }
    }
}

/// The adapter entry (`codexd mount-fuser-nfs …` / `codexd nfs …`): run the NFSv4.1 adapter.
///
/// On a platform other than macOS the transport this crate builds (`fuser`'s
/// experimental-macos-nfs, mounted by `mount_nfs`) does not exist; the Linux kernel leg
/// (`mount -t nfs -o vers=4.1` against the same volume server) is carried (ORD-203 / T207) and
/// this refuses instead of falling back to another `fuser` transport.
pub fn run() {
    if !cfg!(target_os = "macos") {
        eprintln!(
            "codex-mount-fuser-nfs: the NFSv4.1 transport is built for macOS only \
             (fuser's experimental-macos-nfs); the Linux kernel leg (mount -t nfs -o vers=4.1) \
             is not built yet (ORD-203 carried)"
        );
        std::process::exit(2);
    }
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv
        .first()
        .is_some_and(|arg| arg == "nfs" || arg == "mount-fuser-nfs")
    {
        argv.remove(0);
    }
    let args = match parse_args(&argv) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("codex-mount-fuser: {message}");
            std::process::exit(2);
        }
    };
    if args.capabilities {
        match serde_json::to_string(&capabilities()) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("codex-mount-fuser: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let remote = match RemoteVolume::connect(Path::new(&args.socket)) {
        Ok(remote) => remote,
        Err(message) => {
            eprintln!("codex-mount-fuser: {message}");
            std::process::exit(1);
        }
    };
    let read_only = remote.read_only() || args.read_only;
    let info: &VolumeInfo = remote.info();
    eprintln!(
        "codex-mount-fuser: adapter {ADAPTER}, volume {} ({} {}), {} bytes declared missing from the capability set…",
        info.name,
        info.kind,
        info.protocol,
        info.capabilities.missing().len()
    );
    let ids = match std::fs::metadata(&args.mountpoint) {
        Ok(metadata) => (metadata.uid(), metadata.gid()),
        Err(error) => {
            eprintln!(
                "codex-mount-fuser: cannot stat the mountpoint {}: {error}",
                args.mountpoint
            );
            std::process::exit(1);
        }
    };
    let adapter = Adapter {
        volume: remote,
        inodes: Mutex::new(Inodes::new()),
        ttl: Duration::from_millis(args.ttl_ms),
        uid: ids.0,
        gid: ids.1,
    };
    let mut config = Config::default();
    config.mount_options = mount_options(&args, read_only);
    config.n_threads = Some(4);
    match fuser::mount(adapter, Path::new(&args.mountpoint), &config) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("codex-mount-fuser: the mount failed: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn parse_args_takes_the_planned_argv() {
        let args = parse_args(&argv(&[
            "--driver",
            "nfs",
            "--alias",
            "titan",
            "--socket",
            "/tmp/codex-mountd-0123456789abcdef/v1.sock",
            "--prefix",
            "",
            "--mountpoint",
            "/tmp/mnt",
            "--ttl-ms",
            "50",
        ]))
        .expect("args");
        assert_eq!(args.alias, "titan");
        assert_eq!(args.share, "titan", "the share defaults to the alias");
        assert_eq!(args.ttl_ms, 50);
        assert!(
            parse_args(&argv(&["--alias", "a"])).is_err(),
            "--socket is required"
        );
        let caps = parse_args(&argv(&["--capabilities", "--json"])).expect("caps");
        assert!(caps.capabilities);
        assert_eq!(
            capabilities(),
            Capabilities::adapter(ADAPTER).expect("adapter")
        );
    }

    #[test]
    fn mount_options_name_the_volume_and_the_read_only_flag() {
        let args = parse_args(&argv(&[
            "--alias",
            "titan",
            "--socket",
            "/tmp/s",
            "--mountpoint",
            "/tmp/mnt",
        ]))
        .expect("args");
        let options = mount_options(&args, false);
        assert!(options.contains(&MountOption::FSName("codex:titan".to_string())));
        assert!(options.contains(&MountOption::DefaultPermissions));
        assert!(!options.contains(&MountOption::RO));
        assert!(mount_options(&args, true).contains(&MountOption::RO));
    }

    #[test]
    fn inodes_are_stable_and_monotonic_over_rename_and_unlink() {
        let mut table = Inodes::new();
        assert_eq!(table.number(""), INodeNo(1));
        let a = table.number("a");
        let b = table.number("a/b");
        assert_eq!(table.number("a"), a, "a path keeps its inode");
        table.moved("a", "z");
        assert_eq!(table.path(a).as_deref(), Some("z"));
        assert_eq!(table.path(b).as_deref(), Some("z/b"));
        table.detach("z");
        let again = table.number("z");
        assert_ne!(again, a, "a re-created name gets a new inode");
        assert_eq!(
            table.path(a).as_deref(),
            Some("z"),
            "the old inode still resolves"
        );
    }
}
