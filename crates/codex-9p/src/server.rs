//! The 9P2000.L server: one connection per client (v9fs or the pure-Rust client), a fid table
//! and an inode (qid) table per connection, every message answered by a [`Volume`] call.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use codex_vfs::{Attr, Kind, Volume, join};

use crate::linux_errno;
use crate::proto::*;

/// The server's options: the largest message (`msize`), and the uid/gid reported in `getattr`.
#[derive(Debug, Clone, Copy)]
pub struct ServerOptions {
    /// The largest 9P message the server accepts (the client's `msize` is clamped to it).
    pub msize: u32,
    /// The uid reported for every file (`getattr`).
    pub uid: u32,
    /// The gid reported for every file (`getattr`).
    pub gid: u32,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            msize: 65_536,
            uid: 0,
            gid: 0,
        }
    }
}

/// The 9P2000.L server over one volume.
pub struct Server {
    volume: Arc<dyn Volume>,
    options: ServerOptions,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Server")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// path → qid path (monotonic, never reused), and back.
#[derive(Debug, Default)]
struct Inodes {
    next: u64,
    by_path: HashMap<String, u64>,
    by_id: HashMap<u64, String>,
}

impl Inodes {
    fn new() -> Self {
        let mut table = Self {
            next: 1,
            ..Self::default()
        };
        let root = table.next;
        table.next += 1;
        table.by_path.insert(String::new(), root);
        table.by_id.insert(root, String::new());
        table
    }

    fn number(&mut self, path: &str) -> u64 {
        if let Some(&number) = self.by_path.get(path) {
            return number;
        }
        let number = self.next;
        self.next += 1;
        self.by_path.insert(path.to_string(), number);
        self.by_id.insert(number, path.to_string());
        number
    }

    #[allow(dead_code)]
    fn path(&self, number: u64) -> Option<String> {
        self.by_id.get(&number).cloned()
    }
}

/// One fid: the volume path it names, whether a write is buffered on it (flushed on clunk /
/// fsync), and — for an xattr-walk fid — the attribute bytes it serves on `Tread`.
#[derive(Debug, Clone, Default)]
struct Fid {
    path: String,
    wrote: bool,
    xattr: Option<Vec<u8>>,
}

/// One client connection.
struct Conn {
    fids: HashMap<u32, Fid>,
    inodes: Inodes,
    msize: u32,
    negotiated: bool,
}

impl Conn {
    fn new(msize: u32) -> Self {
        Self {
            fids: HashMap::new(),
            inodes: Inodes::new(),
            msize,
            negotiated: false,
        }
    }
}

fn lerror(tag: u16, errno: u32) -> Msg {
    let mut writer = Writer::new();
    writer.u32(errno);
    Msg {
        r#type: RLERROR,
        tag,
        body: writer.buf,
    }
}

fn reply(tag: u16, r#type: u8, writer: Writer) -> Msg {
    Msg {
        r#type,
        tag,
        body: writer.buf,
    }
}

fn parent_of(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((parent, _)) => parent,
        None => "",
    }
}

impl Server {
    /// A server over a volume.
    pub fn new(volume: Arc<dyn Volume>, options: ServerOptions) -> Self {
        Self { volume, options }
    }

    /// The volume served.
    pub fn volume(&self) -> &Arc<dyn Volume> {
        &self.volume
    }

    /// Serve one connection until it closes or a protocol error occurs.
    pub fn serve_stream<S: Read + Write>(&self, mut stream: S) -> io::Result<()> {
        let mut conn = Conn::new(self.options.msize);
        loop {
            let Some(msg) = read_msg(&mut stream, self.options.msize as usize)? else {
                return Ok(());
            };
            let answer = self.dispatch(&mut conn, &msg);
            write_msg(&mut stream, answer.r#type, answer.tag, &answer.body)?;
        }
    }

    fn dispatch(&self, conn: &mut Conn, msg: &Msg) -> Msg {
        let tag = msg.tag;
        let mut reader = Reader::new(&msg.body);
        match msg.r#type {
            TVERSION => self.version(conn, &mut reader, tag),
            _ if !conn.negotiated => lerror(tag, EIO),
            TAUTH => lerror(tag, EOPNOTSUPP),
            TATTACH => self.attach(conn, &mut reader, tag),
            TWALK => self.walk(conn, &mut reader, tag),
            TLOPEN => self.lopen(conn, &mut reader, tag),
            TLCREATE => self.lcreate(conn, &mut reader, tag),
            TREAD => self.read(conn, &mut reader, tag),
            TWRITE => self.write(conn, &mut reader, tag),
            TCLUNK => self.clunk(conn, &mut reader, tag),
            TREMOVE => self.remove(conn, &mut reader, tag),
            TGETATTR => self.getattr(conn, &mut reader, tag),
            TSETATTR => self.setattr(conn, &mut reader, tag),
            TREADDIR => self.readdir(conn, &mut reader, tag),
            TMKDIR => self.mkdir(conn, &mut reader, tag),
            TRENAMEAT => self.renameat(conn, &mut reader, tag),
            TRENAME => self.rename_legacy(conn, &mut reader, tag),
            TUNLINKAT => self.unlinkat(conn, &mut reader, tag),
            TFSYNC => self.fsync(conn, &mut reader, tag),
            TFLUSH => reply(tag, RFLUSH, Writer::new()),
            TSTATFS => self.statfs(conn, &mut reader, tag),
            TXATTRWALK => self.xattrwalk(conn, &mut reader, tag),
            TXATTRCREATE | TSYMLINK | TMKNOD | TLINK | TLOCK | TGETLOCK => lerror(tag, EOPNOTSUPP),
            _ => lerror(tag, ENOSYS),
        }
    }

    fn version(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let Ok(client_msize) = reader.u32() else {
            return lerror(tag, EINVAL);
        };
        let Ok(version) = reader.string() else {
            return lerror(tag, EINVAL);
        };
        let msize = client_msize.min(self.options.msize).max(1024);
        conn.msize = msize;
        let reply_version = if version == "9P2000.L" || version.starts_with("9P2000.L.") {
            conn.negotiated = true;
            "9P2000.L"
        } else {
            "unknown"
        };
        let mut writer = Writer::new();
        writer.u32(msize);
        writer.string(reply_version);
        reply(tag, RVERSION, writer)
    }

    fn qid_of(conn: &mut Conn, path: &str, attr: &Attr) -> Qid {
        Qid {
            kind: if attr.kind == Kind::Dir {
                QTDIR
            } else {
                QTFILE
            },
            version: 0,
            path: conn.inodes.number(path),
        }
    }

    fn attr_of(&self, conn: &mut Conn, path: &str) -> Result<(Attr, Qid), u32> {
        let attr = self.volume.getattr(path).map_err(|e| linux_errno(&e))?;
        let qid = Self::qid_of(conn, path, &attr);
        Ok((attr, qid))
    }

    fn fid_path(conn: &Conn, fid: u32) -> Result<String, u32> {
        conn.fids
            .get(&fid)
            .map(|state| state.path.clone())
            .ok_or(EBADF)
    }

    fn attach(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(afid), Ok(_uname), Ok(_aname), Ok(_n_uname)) = (
            reader.u32(),
            reader.u32(),
            reader.string(),
            reader.string(),
            reader.u32(),
        ) else {
            return lerror(tag, EINVAL);
        };
        if afid != NOFID {
            return lerror(tag, EOPNOTSUPP);
        }
        let (_, qid) = match self.attr_of(conn, "") {
            Ok(value) => value,
            Err(errno) => return lerror(tag, errno),
        };
        conn.fids.insert(
            fid,
            Fid {
                path: String::new(),
                ..Fid::default()
            },
        );
        let mut writer = Writer::new();
        qid.write(&mut writer);
        reply(tag, RATTACH, writer)
    }

    fn walk(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(newfid), Ok(count)) = (reader.u32(), reader.u32(), reader.u16()) else {
            return lerror(tag, EINVAL);
        };
        let mut names = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            match reader.string() {
                Ok(name) => names.push(name),
                Err(errno) => return lerror(tag, errno),
            }
        }
        let Some(state) = conn.fids.get(&fid).cloned() else {
            return lerror(tag, EBADF);
        };
        if newfid != fid && conn.fids.contains_key(&newfid) {
            return lerror(tag, EINVAL);
        }
        let mut path = state.path.clone();
        let mut qids: Vec<Qid> = Vec::new();
        let mut failure: Option<u32> = None;
        for name in &names {
            let next = if name == ".." {
                parent_of(&path).to_string()
            } else if name == "." {
                path.clone()
            } else {
                join(&path, name)
            };
            match self.attr_of(conn, &next) {
                Ok((attr, qid)) => {
                    path = next;
                    qids.push(qid);
                    if qids.len() == usize::from(count) {
                        let _ = attr;
                    }
                }
                Err(errno) => {
                    failure = Some(errno);
                    break;
                }
            }
        }
        if names.is_empty() {
            if newfid != fid {
                conn.fids.insert(
                    newfid,
                    Fid {
                        path: state.path,
                        wrote: state.wrote,
                        xattr: None,
                    },
                );
            }
            let mut writer = Writer::new();
            writer.u16(0);
            return reply(tag, RWALK, writer);
        }
        if let Some(errno) = failure {
            if qids.is_empty() {
                return lerror(tag, errno);
            }
            // a partial walk: the qids so far, and no newfid
            let mut writer = Writer::new();
            writer.u16(u16::try_from(qids.len()).unwrap_or(u16::MAX));
            for qid in &qids {
                qid.write(&mut writer);
            }
            return reply(tag, RWALK, writer);
        }
        conn.fids.insert(
            newfid,
            Fid {
                path,
                wrote: false,
                xattr: None,
            },
        );
        let mut writer = Writer::new();
        writer.u16(u16::try_from(qids.len()).unwrap_or(u16::MAX));
        for qid in &qids {
            qid.write(&mut writer);
        }
        reply(tag, RWALK, writer)
    }

    fn iounit(&self, conn: &Conn) -> u32 {
        conn.msize.saturating_sub(24)
    }

    fn lopen(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(flags)) = (reader.u32(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(path) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        let (attr, qid) = match self.attr_of(conn, &path) {
            Ok(value) => value,
            Err(errno) => return lerror(tag, errno),
        };
        if flags & open_flags::DIRECTORY != 0 && attr.kind != Kind::Dir {
            return lerror(tag, 20); // ENOTDIR
        }
        let writing = flags & open_flags::ACCMODE != 0;
        if writing && self.volume.read_only() {
            return lerror(tag, 30); // EROFS
        }
        if flags & open_flags::TRUNC != 0
            && attr.kind == Kind::File
            && let Err(error) = self.volume.truncate(&path, 0)
        {
            return lerror(tag, linux_errno(&error));
        }
        let mut writer = Writer::new();
        qid.write(&mut writer);
        writer.u32(self.iounit(conn));
        reply(tag, RLOPEN, writer)
    }

    fn lcreate(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(name), Ok(_flags), Ok(mode), Ok(_gid)) = (
            reader.u32(),
            reader.string(),
            reader.u32(),
            reader.u32(),
            reader.u32(),
        ) else {
            return lerror(tag, EINVAL);
        };
        let Ok(parent) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        if self.volume.read_only() {
            return lerror(tag, 30); // EROFS
        }
        let path = join(&parent, &name);
        if let Err(error) = self.volume.create(&path, mode & 0o7777) {
            return lerror(tag, linux_errno(&error));
        }
        let (_, qid) = match self.attr_of(conn, &path) {
            Ok(value) => value,
            Err(errno) => return lerror(tag, errno),
        };
        if let Some(state) = conn.fids.get_mut(&fid) {
            state.path = path;
            state.wrote = false;
        }
        let mut writer = Writer::new();
        qid.write(&mut writer);
        writer.u32(self.iounit(conn));
        reply(tag, RLCREATE, writer)
    }

    fn read(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(offset), Ok(count)) = (reader.u32(), reader.u64(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Some(state) = conn.fids.get(&fid).cloned() else {
            return lerror(tag, EBADF);
        };
        if let Some(buffer) = &state.xattr {
            let start = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(buffer.len());
            let end = start.saturating_add(count as usize).min(buffer.len());
            let mut writer = Writer::new();
            writer.u32(u32::try_from(end - start).unwrap_or(0));
            writer.bytes(&buffer[start..end]);
            return reply(tag, RREAD, writer);
        }
        let cap = count.min(conn.msize.saturating_sub(24));
        match self.volume.read(&state.path, offset, cap) {
            Ok(data) => {
                let mut writer = Writer::new();
                writer.u32(u32::try_from(data.len()).unwrap_or(0));
                writer.bytes(&data);
                reply(tag, RREAD, writer)
            }
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn write(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(offset), Ok(count)) = (reader.u32(), reader.u64(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(data) = reader.bytes(count as usize) else {
            return lerror(tag, EINVAL);
        };
        let Some(state) = conn.fids.get(&fid).cloned() else {
            return lerror(tag, EBADF);
        };
        if state.xattr.is_some() {
            return lerror(tag, EOPNOTSUPP);
        }
        if self.volume.read_only() {
            return lerror(tag, 30); // EROFS
        }
        match self.volume.write(&state.path, offset, data) {
            Ok(written) => {
                if let Some(entry) = conn.fids.get_mut(&fid) {
                    entry.wrote = true;
                }
                let mut writer = Writer::new();
                writer.u32(written);
                reply(tag, RWRITE, writer)
            }
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn clunk(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let Ok(fid) = reader.u32() else {
            return lerror(tag, EINVAL);
        };
        let Some(state) = conn.fids.remove(&fid) else {
            return lerror(tag, EBADF);
        };
        if state.wrote
            && state.xattr.is_none()
            && let Err(error) = self.volume.flush(&state.path)
        {
            return lerror(tag, linux_errno(&error));
        }
        reply(tag, RCLUNK, Writer::new())
    }

    fn remove(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let Ok(fid) = reader.u32() else {
            return lerror(tag, EINVAL);
        };
        let Some(state) = conn.fids.get(&fid).cloned() else {
            return lerror(tag, EBADF);
        };
        if state.wrote
            && let Err(error) = self.volume.flush(&state.path)
        {
            return lerror(tag, linux_errno(&error));
        }
        let outcome = match self.volume.getattr(&state.path) {
            Ok(attr) if attr.kind == Kind::Dir => self.volume.rmdir(&state.path),
            Ok(_) => self.volume.unlink(&state.path),
            Err(error) => Err(error),
        };
        match outcome {
            Ok(()) => {
                conn.fids.remove(&fid);
                reply(tag, RREMOVE, Writer::new())
            }
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn getattr(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(mask)) = (reader.u32(), reader.u64()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(path) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        let (attr, qid) = match self.attr_of(conn, &path) {
            Ok(value) => value,
            Err(errno) => return lerror(tag, errno),
        };
        let valid = mask & STATS_ALL;
        let is_dir = attr.kind == Kind::Dir;
        let mode: u32 = if is_dir {
            0o040_000 | (attr.mode & 0o7777)
        } else {
            0o100_000 | (attr.mode & 0o7777)
        };
        let blocks = attr.size.div_ceil(512);
        let mut writer = Writer::new();
        writer.u64(valid);
        qid.write(&mut writer);
        writer.u32(mode);
        writer.u32(self.options.uid);
        writer.u32(self.options.gid);
        writer.u64(u64::from(attr.nlink));
        writer.u64(0); // rdev
        writer.u64(attr.size);
        writer.u64(4096); // blksize
        writer.u64(blocks);
        writer.u64(attr.mtime); // atime
        writer.u64(0);
        writer.u64(attr.mtime); // mtime
        writer.u64(0);
        writer.u64(attr.mtime); // ctime
        writer.u64(0);
        writer.u64(attr.mtime); // btime
        writer.u64(0);
        writer.u64(0); // gen
        writer.u64(attr.mtime); // data_version
        reply(tag, RGETATTR, writer)
    }

    fn setattr(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(valid)) = (reader.u32(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(path) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        let mut size: Option<u64> = None;
        let mut result: Result<(), u32> = Ok(());
        if valid & ATTR_MODE != 0 {
            result = reader.u32().map(|_| ());
        }
        if result.is_ok() && valid & ATTR_UID != 0 {
            result = reader.u32().map(|_| ());
        }
        if result.is_ok() && valid & ATTR_GID != 0 {
            result = reader.u32().map(|_| ());
        }
        if result.is_ok() && valid & ATTR_SIZE != 0 {
            result = reader.u64().map(|value| size = Some(value));
        }
        if result.is_ok() && valid & ATTR_ATIME_SET != 0 {
            result = reader.u64().and_then(|_| reader.u64()).map(|_| ());
        }
        if result.is_ok() && valid & ATTR_MTIME_SET != 0 {
            result = reader.u64().and_then(|_| reader.u64()).map(|_| ());
        }
        if let Err(errno) = result {
            return lerror(tag, errno);
        }
        if let Some(size) = size
            && let Err(error) = self.volume.truncate(&path, size)
        {
            return lerror(tag, linux_errno(&error));
        }
        reply(tag, RSETATTR, Writer::new())
    }

    fn readdir(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(offset), Ok(count)) = (reader.u32(), reader.u64(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(path) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        let attr = match self.volume.getattr(&path) {
            Ok(attr) => attr,
            Err(error) => return lerror(tag, linux_errno(&error)),
        };
        if attr.kind != Kind::Dir {
            return lerror(tag, 20); // ENOTDIR
        }
        let entries = match self.volume.readdir(&path) {
            Ok(entries) => entries,
            Err(error) => return lerror(tag, linux_errno(&error)),
        };
        let parent = parent_of(&path).to_string();
        let self_qid = Self::qid_of(conn, &path, &attr);
        let parent_attr = self
            .volume
            .getattr(&parent)
            .unwrap_or_else(|_| Attr::dir(attr.mtime));
        let parent_qid = Self::qid_of(conn, &parent, &parent_attr);
        let mut items: Vec<(Qid, u8, String)> = vec![
            (self_qid, QTDIR, ".".to_string()),
            (parent_qid, QTDIR, "..".to_string()),
        ];
        for entry in entries {
            let child = join(&path, &entry.name);
            let kind = if entry.kind == Kind::Dir {
                QTDIR
            } else {
                QTFILE
            };
            let qid = Qid {
                kind,
                version: 0,
                path: conn.inodes.number(&child),
            };
            items.push((qid, kind, entry.name));
        }
        let count = count as usize;
        let mut data = Writer::new();
        for (index, (qid, kind, name)) in items.into_iter().enumerate() {
            let position = index as u64;
            if position < offset {
                continue;
            }
            let mut entry = Writer::new();
            qid.write(&mut entry);
            entry.u64(position + 1);
            entry.u8(kind);
            entry.string(&name);
            if data.len() + entry.len() > count {
                break;
            }
            data.bytes(&entry.buf);
        }
        let mut writer = Writer::new();
        writer.u32(u32::try_from(data.len()).unwrap_or(0));
        writer.bytes(&data.buf);
        reply(tag, RREADDIR, writer)
    }

    fn mkdir(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(name), Ok(mode), Ok(_gid)) =
            (reader.u32(), reader.string(), reader.u32(), reader.u32())
        else {
            return lerror(tag, EINVAL);
        };
        let Ok(parent) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        if self.volume.read_only() {
            return lerror(tag, 30);
        }
        let path = join(&parent, &name);
        if let Err(error) = self.volume.mkdir(&path, mode & 0o7777) {
            return lerror(tag, linux_errno(&error));
        }
        let (_, qid) = match self.attr_of(conn, &path) {
            Ok(value) => value,
            Err(errno) => return lerror(tag, errno),
        };
        let mut writer = Writer::new();
        qid.write(&mut writer);
        reply(tag, RMKDIR, writer)
    }

    fn renameat(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(olddir), Ok(oldname), Ok(newdir), Ok(newname)) =
            (reader.u32(), reader.string(), reader.u32(), reader.string())
        else {
            return lerror(tag, EINVAL);
        };
        let (Ok(old_parent), Ok(new_parent)) =
            (Self::fid_path(conn, olddir), Self::fid_path(conn, newdir))
        else {
            return lerror(tag, EBADF);
        };
        let from = join(&old_parent, &oldname);
        let to = join(&new_parent, &newname);
        match self.volume.rename(&from, &to) {
            Ok(()) => reply(tag, RRENAMEAT, Writer::new()),
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn rename_legacy(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(newdir), Ok(newname)) = (reader.u32(), reader.u32(), reader.string())
        else {
            return lerror(tag, EINVAL);
        };
        let (Ok(from), Ok(new_parent)) = (Self::fid_path(conn, fid), Self::fid_path(conn, newdir))
        else {
            return lerror(tag, EBADF);
        };
        let to = join(&new_parent, &newname);
        match self.volume.rename(&from, &to) {
            Ok(()) => reply(tag, RRENAME, Writer::new()),
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn unlinkat(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(dirfd), Ok(name), Ok(flags)) = (reader.u32(), reader.string(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(parent) = Self::fid_path(conn, dirfd) else {
            return lerror(tag, EBADF);
        };
        let path = join(&parent, &name);
        let outcome = if flags & AT_REMOVEDIR != 0 {
            self.volume.rmdir(&path)
        } else {
            self.volume.unlink(&path)
        };
        match outcome {
            Ok(()) => reply(tag, RUNLINKAT, Writer::new()),
            Err(error) => lerror(tag, linux_errno(&error)),
        }
    }

    fn fsync(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(_datasync)) = (reader.u32(), reader.u32()) else {
            return lerror(tag, EINVAL);
        };
        let Some(state) = conn.fids.get(&fid).cloned() else {
            return lerror(tag, EBADF);
        };
        if state.wrote && state.xattr.is_none() {
            if let Err(error) = self.volume.flush(&state.path) {
                return lerror(tag, linux_errno(&error));
            }
            if let Some(entry) = conn.fids.get_mut(&fid) {
                entry.wrote = false;
            }
        }
        reply(tag, RFSYNC, Writer::new())
    }

    fn statfs(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let Ok(fid) = reader.u32() else {
            return lerror(tag, EINVAL);
        };
        if !conn.fids.contains_key(&fid) {
            return lerror(tag, EBADF);
        }
        let stats = match self.volume.statfs() {
            Ok(stats) => stats,
            Err(error) => return lerror(tag, linux_errno(&error)),
        };
        let block = if stats.block_size == 0 {
            4096
        } else {
            stats.block_size
        };
        let blocks = stats.total_bytes / block;
        let used = if stats.used_bytes == 0 {
            0
        } else {
            stats.used_bytes.div_ceil(block).min(blocks)
        };
        let mut writer = Writer::new();
        writer.u32(0x0102_1997); // V9FS_MAGIC
        writer.u32(u32::try_from(block).unwrap_or(4096));
        writer.u64(blocks);
        writer.u64(blocks.saturating_sub(used));
        writer.u64(blocks.saturating_sub(used));
        writer.u64(stats.files);
        writer.u64(0); // ffree
        writer.u64(0); // fsid
        writer.u32(255); // namelen
        reply(tag, RSTATFS, writer)
    }

    fn xattrwalk(&self, conn: &mut Conn, reader: &mut Reader<'_>, tag: u16) -> Msg {
        let (Ok(fid), Ok(newfid), Ok(name)) = (reader.u32(), reader.u32(), reader.string()) else {
            return lerror(tag, EINVAL);
        };
        let Ok(path) = Self::fid_path(conn, fid) else {
            return lerror(tag, EBADF);
        };
        let buffer: Vec<u8> = if name.is_empty() {
            match self.volume.listxattr(&path) {
                Ok(names) => {
                    let mut joined = Vec::new();
                    for name in names {
                        joined.extend_from_slice(name.as_bytes());
                        joined.push(0);
                    }
                    joined
                }
                Err(error) => return lerror(tag, linux_errno(&error)),
            }
        } else {
            match self.volume.getxattr(&path, &name) {
                Ok(Some(value)) => value,
                Ok(None) => return lerror(tag, ENODATA),
                Err(error) => return lerror(tag, linux_errno(&error)),
            }
        };
        let size = buffer.len() as u64;
        conn.fids.insert(
            newfid,
            Fid {
                path,
                wrote: false,
                xattr: Some(buffer),
            },
        );
        let mut writer = Writer::new();
        writer.u64(size);
        reply(tag, RXATTRWALK, writer)
    }

    /// Accept connections on a Unix-domain socket (the Linux `v9fs` `trans=unix` transport).
    pub fn serve_unix(self: &Arc<Self>, path: &Path) -> io::Result<()> {
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        let listener = UnixListener::bind(path)?;
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            let server = Arc::clone(self);
            thread::spawn(move || {
                let _ = server.serve_stream(stream);
            });
        }
        Ok(())
    }

    /// Accept connections on a loopback TCP socket (`mount -t 9p -o trans=tcp`, opt-in).
    pub fn serve_tcp(self: &Arc<Self>, addr: &str) -> io::Result<()> {
        let listener = TcpListener::bind(addr)?;
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            let server = Arc::clone(self);
            thread::spawn(move || {
                let _ = server.serve_stream(stream);
            });
        }
        Ok(())
    }
}

/// Serve one already-connected Unix stream pair (tests).
pub fn serve_pair(server: &Arc<Server>, server_side: UnixStream) -> io::Result<()> {
    server.serve_stream(server_side)
}
