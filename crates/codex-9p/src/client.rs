//! The pure-Rust 9P2000.L client: the acceptance client in the tests (no Linux kernel needed) and
//! a [`Volume`] over 9P ([`P9Volume`]) so the conformance suite runs against the adapter on any
//! host.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Mutex;

use codex_vfs::{Attr, DirEntry, Kind, StatFs, VfsError, Volume};

use crate::proto::*;
use crate::vfs_error;

/// A `getattr` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    /// The qid.
    pub qid: Qid,
    /// `st_mode` (type bits + permissions).
    pub mode: u32,
    /// The owner.
    pub uid: u32,
    /// The group.
    pub gid: u32,
    /// The link count.
    pub nlink: u64,
    /// The size in bytes.
    pub size: u64,
    /// The preferred block size.
    pub blksize: u64,
    /// The 512-byte block count.
    pub blocks: u64,
    /// The modification time (unix seconds).
    pub mtime: u64,
}

/// A `statfs` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatFs9 {
    /// The filesystem type (`V9FS_MAGIC`).
    pub kind: u32,
    /// The block size.
    pub bsize: u32,
    /// The blocks.
    pub blocks: u64,
    /// The free blocks.
    pub bfree: u64,
    /// The files.
    pub files: u64,
}

/// One directory entry of a `Treaddir` answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry9 {
    /// The qid.
    pub qid: Qid,
    /// The next offset.
    pub offset: u64,
    /// The 9P dirent type (`QTDIR` or `QTFILE`).
    pub kind: u8,
    /// The name (may be `.` or `..`).
    pub name: String,
}

/// A 9P2000.L client connection.
#[derive(Debug)]
pub struct P9Client {
    stream: UnixStream,
    msize: u32,
    next_tag: u16,
    next_fid: u32,
    root: u32,
}

impl P9Client {
    /// Connect to a Unix-domain socket and negotiate `9P2000.L`.
    pub fn connect(path: &Path) -> Result<Self, String> {
        let stream = UnixStream::connect(path)
            .map_err(|error| format!("cannot reach the 9P socket {}: {error}", path.display()))?;
        Self::handshake(stream)
    }

    /// Run the handshake over an established stream.
    pub fn handshake(stream: UnixStream) -> Result<Self, String> {
        let mut client = Self {
            stream,
            msize: 65_536,
            next_tag: 1,
            next_fid: 0,
            root: 0,
        };
        let mut writer = Writer::new();
        writer.u32(65_536);
        writer.string("9P2000.L");
        let (r#type, body) = client
            .rpc_at(TVERSION, NOTAG, writer.buf)
            .map_err(|(_type, errno)| format!("Tversion failed: 9P error {errno}"))?;
        if r#type != RVERSION {
            let reply_type = r#type;
            return Err(format!("unexpected Tversion reply type {reply_type}"));
        }
        let mut reader = Reader::new(&body);
        client.msize = reader.u32().map_err(|_| "short Rversion".to_string())?;
        let version = reader.string().map_err(|_| "short Rversion".to_string())?;
        if version != "9P2000.L" {
            return Err(format!("the server answered version `{version}`"));
        }
        let root = client.allocate_fid();
        let mut writer = Writer::new();
        writer.u32(root);
        writer.u32(NOFID);
        writer.string("codex");
        writer.string("");
        writer.u32(0);
        let (r#type, _body) = client
            .rpc(TATTACH, writer.buf)
            .map_err(|errno| format!("Tattach failed: 9P error {errno}"))?;
        if r#type != RATTACH {
            let reply_type = r#type;
            return Err(format!("unexpected Tattach reply type {reply_type}"));
        }
        client.root = root;
        Ok(client)
    }

    /// The negotiated msize.
    pub fn msize(&self) -> u32 {
        self.msize
    }

    fn allocate_fid(&mut self) -> u32 {
        let fid = self.next_fid;
        self.next_fid += 1;
        fid
    }

    fn allocate_tag(&mut self) -> u16 {
        let tag = self.next_tag;
        self.next_tag = if self.next_tag == 0xfffe {
            1
        } else {
            self.next_tag + 1
        };
        tag
    }

    fn rpc_at(&mut self, r#type: u8, tag: u16, body: Vec<u8>) -> Result<(u8, Vec<u8>), (u8, u32)> {
        write_msg(&mut self.stream, r#type, tag, &body).map_err(|_| (0u8, EIO))?;
        let msg = read_msg(&mut self.stream, self.msize as usize)
            .map_err(|_| (0u8, EIO))?
            .ok_or((0u8, EIO))?;
        if msg.r#type == RLERROR {
            let mut reader = Reader::new(&msg.body);
            let errno = reader.u32().unwrap_or(EIO);
            return Err((RLERROR, errno));
        }
        Ok((msg.r#type, msg.body))
    }

    fn rpc(&mut self, r#type: u8, body: Vec<u8>) -> Result<(u8, Vec<u8>), u32> {
        let tag = self.allocate_tag();
        self.rpc_at(r#type, tag, body)
            .map_err(|(_type, errno)| errno)
    }

    fn expect(&mut self, want: u8, r#type: u8, body: Vec<u8>) -> Result<Vec<u8>, u32> {
        let (got, reply_body) = self.rpc(r#type, body)?;
        if got != want {
            return Err(EIO);
        }
        Ok(reply_body)
    }

    /// `Twalk` from `fid` to `newfid`; the qids walked.
    pub fn walk(&mut self, fid: u32, newfid: u32, names: &[String]) -> Result<Vec<Qid>, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u32(newfid);
        writer.u16(u16::try_from(names.len()).unwrap_or(u16::MAX));
        for name in names {
            writer.string(name);
        }
        let body = self.expect(RWALK, TWALK, writer.buf)?;
        let mut reader = Reader::new(&body);
        let count = reader.u16()?;
        let mut qids = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            qids.push(Qid::read(&mut reader)?);
        }
        if qids.len() != names.len() {
            return Err(ENOENT);
        }
        Ok(qids)
    }

    /// `Tlopen`.
    pub fn lopen(&mut self, fid: u32, flags: u32) -> Result<(Qid, u32), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u32(flags);
        let body = self.expect(RLOPEN, TLOPEN, writer.buf)?;
        let mut reader = Reader::new(&body);
        Ok((Qid::read(&mut reader)?, reader.u32()?))
    }

    /// `Tlcreate` — create `name` in the directory `fid` names (the fid now names the new file).
    pub fn lcreate(
        &mut self,
        fid: u32,
        name: &str,
        flags: u32,
        mode: u32,
    ) -> Result<(Qid, u32), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.string(name);
        writer.u32(flags);
        writer.u32(mode);
        writer.u32(0);
        let body = self.expect(RLCREATE, TLCREATE, writer.buf)?;
        let mut reader = Reader::new(&body);
        Ok((Qid::read(&mut reader)?, reader.u32()?))
    }

    /// `Tread`.
    pub fn read(&mut self, fid: u32, offset: u64, count: u32) -> Result<Vec<u8>, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u64(offset);
        writer.u32(count);
        let body = self.expect(RREAD, TREAD, writer.buf)?;
        let mut reader = Reader::new(&body);
        let length = reader.u32()? as usize;
        Ok(reader.bytes(length)?.to_vec())
    }

    /// `Twrite`.
    pub fn write(&mut self, fid: u32, offset: u64, data: &[u8]) -> Result<u32, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u64(offset);
        writer.u32(u32::try_from(data.len()).unwrap_or(u32::MAX));
        writer.bytes(data);
        let body = self.expect(RWRITE, TWRITE, writer.buf)?;
        let mut reader = Reader::new(&body);
        reader.u32()
    }

    /// `Tclunk`.
    pub fn clunk(&mut self, fid: u32) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        self.expect(RCLUNK, TCLUNK, writer.buf).map(|_| ())
    }

    /// `Tremove` (removes and clunks the fid).
    pub fn remove(&mut self, fid: u32) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        self.expect(RREMOVE, TREMOVE, writer.buf).map(|_| ())
    }

    /// `Tgetattr`.
    pub fn getattr(&mut self, fid: u32, mask: u64) -> Result<Stat, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u64(mask);
        let body = self.expect(RGETATTR, TGETATTR, writer.buf)?;
        let mut reader = Reader::new(&body);
        let _valid = reader.u64()?;
        let qid = Qid::read(&mut reader)?;
        let mode = reader.u32()?;
        let uid = reader.u32()?;
        let gid = reader.u32()?;
        let nlink = reader.u64()?;
        let _rdev = reader.u64()?;
        let size = reader.u64()?;
        let blksize = reader.u64()?;
        let blocks = reader.u64()?;
        let _atime = reader.u64()?;
        let _atime_nsec = reader.u64()?;
        let mtime = reader.u64()?;
        let _mtime_nsec = reader.u64()?;
        let _ctime = reader.u64()?;
        let _ctime_nsec = reader.u64()?;
        let _btime = reader.u64()?;
        let _btime_nsec = reader.u64()?;
        let _gen = reader.u64()?;
        let _data_version = reader.u64()?;
        Ok(Stat {
            qid,
            mode,
            uid,
            gid,
            nlink,
            size,
            blksize,
            blocks,
            mtime,
        })
    }

    /// `Tsetattr` with only the size.
    pub fn setattr_size(&mut self, fid: u32, size: u64) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u32(ATTR_SIZE);
        writer.u64(size);
        self.expect(RSETATTR, TSETATTR, writer.buf).map(|_| ())
    }

    /// `Treaddir` (one call at `offset`).
    pub fn readdir(&mut self, fid: u32, offset: u64, count: u32) -> Result<Vec<DirEntry9>, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u64(offset);
        writer.u32(count);
        let body = self.expect(RREADDIR, TREADDIR, writer.buf)?;
        let mut reader = Reader::new(&body);
        let length = reader.u32()? as usize;
        let data = reader.bytes(length)?;
        let mut entries = Vec::new();
        let mut inner = Reader::new(data);
        while inner.remaining() > 0 {
            let qid = Qid::read(&mut inner)?;
            let offset = inner.u64()?;
            let kind = inner.u8()?;
            let name = inner.string()?;
            entries.push(DirEntry9 {
                qid,
                offset,
                kind,
                name,
            });
        }
        Ok(entries)
    }

    /// `Tmkdir`.
    pub fn mkdir(&mut self, fid: u32, name: &str, mode: u32) -> Result<Qid, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.string(name);
        writer.u32(mode);
        writer.u32(0);
        let body = self.expect(RMKDIR, TMKDIR, writer.buf)?;
        let mut reader = Reader::new(&body);
        Qid::read(&mut reader)
    }

    /// `Trenameat`.
    pub fn renameat(
        &mut self,
        olddir: u32,
        oldname: &str,
        newdir: u32,
        newname: &str,
    ) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(olddir);
        writer.string(oldname);
        writer.u32(newdir);
        writer.string(newname);
        self.expect(RRENAMEAT, TRENAMEAT, writer.buf).map(|_| ())
    }

    /// `Tunlinkat` (`AT_REMOVEDIR` for a directory).
    pub fn unlinkat(&mut self, dirfid: u32, name: &str, flags: u32) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(dirfid);
        writer.string(name);
        writer.u32(flags);
        self.expect(RUNLINKAT, TUNLINKAT, writer.buf).map(|_| ())
    }

    /// `Tfsync`.
    pub fn fsync(&mut self, fid: u32) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u32(0);
        self.expect(RFSYNC, TFSYNC, writer.buf).map(|_| ())
    }

    /// `Tflush` of a tag (always answered: the server is synchronous).
    pub fn flush(&mut self, oldtag: u16) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u16(oldtag);
        self.expect(RFLUSH, TFLUSH, writer.buf).map(|_| ())
    }

    /// `Tstatfs`.
    pub fn statfs(&mut self, fid: u32) -> Result<StatFs9, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        let body = self.expect(RSTATFS, TSTATFS, writer.buf)?;
        let mut reader = Reader::new(&body);
        let kind = reader.u32()?;
        let bsize = reader.u32()?;
        let blocks = reader.u64()?;
        let bfree = reader.u64()?;
        let _bavail = reader.u64()?;
        let files = reader.u64()?;
        let _ffree = reader.u64()?;
        let _fsid = reader.u64()?;
        let _namelen = reader.u32()?;
        Ok(StatFs9 {
            kind,
            bsize,
            blocks,
            bfree,
            files,
        })
    }

    /// `Txattrwalk` — the size of the attribute (or the name list for the empty name).
    pub fn xattrwalk(&mut self, fid: u32, newfid: u32, name: &str) -> Result<u64, u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.u32(newfid);
        writer.string(name);
        let body = self.expect(RXATTRWALK, TXATTRWALK, writer.buf)?;
        let mut reader = Reader::new(&body);
        reader.u64()
    }

    /// `Txattrcreate` (refused by the codex server: the sources carry no xattrs).
    pub fn xattrcreate(&mut self, fid: u32, name: &str, size: u64, flags: u32) -> Result<(), u32> {
        let mut writer = Writer::new();
        writer.u32(fid);
        writer.string(name);
        writer.u64(size);
        writer.u32(flags);
        self.expect(RXATTRCREATE, TXATTRCREATE, writer.buf)
            .map(|_| ())
    }

    /// Walk from the root fid to a volume path and return the fid (caller clunks it).
    pub fn open_path(&mut self, path: &str) -> Result<u32, u32> {
        let normalised = codex_vfs::normalise(path).map_err(|error| crate::linux_errno(&error))?;
        let names: Vec<String> = if normalised.is_empty() {
            Vec::new()
        } else {
            normalised.split('/').map(str::to_string).collect()
        };
        let fid = self.allocate_fid();
        self.walk(self.root, fid, &names)?;
        Ok(fid)
    }
}

/// A [`Volume`] over a 9P connection: the conformance suite and the tests speak the adapter's own
/// protocol through this.
#[derive(Debug)]
pub struct P9Volume {
    client: Mutex<P9Client>,
}

impl P9Volume {
    /// Wrap a connected client.
    pub fn new(client: P9Client) -> Self {
        Self {
            client: Mutex::new(client),
        }
    }

    /// Connect to a 9P socket and wrap the client.
    pub fn connect(path: &Path) -> Result<Self, String> {
        Ok(Self::new(P9Client::connect(path)?))
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, P9Client>, VfsError> {
        self.client
            .lock()
            .map_err(|_| VfsError::Io("the 9P client lock is poisoned".to_string()))
    }

    /// A fresh fid not used by any walk.
    fn fresh_fid(client: &mut P9Client) -> u32 {
        client.allocate_fid()
    }

    /// A `getattr` through the adapter.
    fn stat(&self, path: &str) -> Result<(Stat, u32), VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = client.getattr(fid, STATS_ALL);
        let _ = client.clunk(fid);
        outcome.map(|stat| (stat, fid)).map_err(vfs_error)
    }
}

fn parent_name(path: &str) -> Result<(String, String), VfsError> {
    let normalised = codex_vfs::normalise(path)?;
    if normalised.is_empty() {
        return Err(VfsError::Invalid(
            "the volume root has no parent".to_string(),
        ));
    }
    match normalised.rsplit_once('/') {
        Some((parent, name)) => Ok((parent.to_string(), name.to_string())),
        None => Ok((String::new(), normalised)),
    }
}

impl Volume for P9Volume {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let (stat, _) = self.stat(path)?;
        let is_dir = stat.mode & 0o170_000 == 0o040_000;
        let kind = if is_dir { Kind::Dir } else { Kind::File };
        Ok(Attr {
            kind,
            size: stat.size,
            mode: stat.mode,
            mtime: stat.mtime,
            nlink: u32::try_from(stat.nlink).unwrap_or(1),
        })
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = (|| -> Result<Vec<DirEntry>, u32> {
            let _ = client.lopen(fid, 0)?;
            let mut offset = 0u64;
            let mut entries = Vec::new();
            loop {
                let batch = client.readdir(fid, offset, 8192)?;
                if batch.is_empty() {
                    break;
                }
                for entry in batch {
                    offset = entry.offset;
                    if entry.name == "." || entry.name == ".." {
                        continue;
                    }
                    entries.push(DirEntry {
                        name: entry.name,
                        kind: if entry.kind & QTDIR != 0 {
                            Kind::Dir
                        } else {
                            Kind::File
                        },
                    });
                }
            }
            Ok(entries)
        })();
        let _ = client.clunk(fid);
        outcome
            .map(|mut entries| {
                entries.sort_by(|a, b| a.name.cmp(&b.name));
                entries
            })
            .map_err(vfs_error)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = (|| -> Result<Vec<u8>, u32> {
            let _ = client.lopen(fid, 0)?;
            client.read(fid, offset, size)
        })();
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = (|| -> Result<u32, u32> {
            let _ = client.lopen(fid, open_flags::WRONLY)?;
            let written = client.write(fid, offset, data)?;
            client.clunk(fid)?;
            Ok(written)
        })();
        if outcome.is_err() {
            let _ = client.clunk(fid);
        }
        outcome.map_err(vfs_error)
    }

    fn flush(&self, _path: &str) -> Result<(), VfsError> {
        // a write clunks its fid, and the server flushes a written fid on clunk
        Ok(())
    }

    fn create(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let (parent, name) = parent_name(path)?;
        let fid = client.open_path(&parent).map_err(vfs_error)?;
        let outcome = (|| -> Result<(), u32> {
            let _ = client.lcreate(fid, &name, open_flags::WRONLY, mode)?;
            client.clunk(fid)?;
            Ok(())
        })();
        if outcome.is_err() {
            let _ = client.clunk(fid);
        }
        outcome.map_err(vfs_error)
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let (parent, name) = parent_name(path)?;
        let fid = client.open_path(&parent).map_err(vfs_error)?;
        let outcome = client.unlinkat(fid, &name, 0);
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn mkdir(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let (parent, name) = parent_name(path)?;
        let fid = client.open_path(&parent).map_err(vfs_error)?;
        let outcome = client.mkdir(fid, &name, mode);
        let _ = client.clunk(fid);
        outcome.map(|_| ()).map_err(vfs_error)
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let (parent, name) = parent_name(path)?;
        let fid = client.open_path(&parent).map_err(vfs_error)?;
        let outcome = client.unlinkat(fid, &name, AT_REMOVEDIR);
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let (from_parent, from_name) = parent_name(from)?;
        let (to_parent, to_name) = parent_name(to)?;
        let olddir = client.open_path(&from_parent).map_err(vfs_error)?;
        let newdir = match client.open_path(&to_parent) {
            Ok(fid) => fid,
            Err(error) => {
                let _ = client.clunk(olddir);
                return Err(vfs_error(error));
            }
        };
        let outcome = client.renameat(olddir, &from_name, newdir, &to_name);
        let _ = client.clunk(olddir);
        let _ = client.clunk(newdir);
        outcome.map_err(vfs_error)
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = (|| -> Result<(), u32> {
            let _ = client.lopen(fid, open_flags::RDWR)?;
            client.setattr_size(fid, size)
        })();
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let mut client = self.lock()?;
        let root = client.root;
        let stats = client.statfs(root).map_err(vfs_error)?;
        let block = u64::from(stats.bsize.max(1));
        Ok(StatFs {
            files: stats.files,
            used_bytes: stats
                .blocks
                .saturating_sub(stats.bfree)
                .saturating_mul(block),
            block_size: block,
            total_bytes: stats.blocks.saturating_mul(block),
        })
    }

    fn listxattr(&self, path: &str) -> Result<Vec<String>, VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let newfid = Self::fresh_fid(&mut client);
        let outcome = (|| -> Result<Vec<String>, u32> {
            let size = client.xattrwalk(fid, newfid, "")?;
            let mut buffer = Vec::new();
            if size > 0 {
                buffer = client.read(newfid, 0, u32::try_from(size).unwrap_or(u32::MAX))?;
            }
            let _ = client.clunk(newfid);
            let mut names: Vec<String> = Vec::new();
            for chunk in buffer.split(|byte| *byte == 0) {
                if !chunk.is_empty() {
                    names.push(String::from_utf8_lossy(chunk).to_string());
                }
            }
            Ok(names)
        })();
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn getxattr(&self, path: &str, name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let newfid = Self::fresh_fid(&mut client);
        let outcome = (|| -> Result<Option<Vec<u8>>, u32> {
            let size = client.xattrwalk(fid, newfid, name)?;
            let mut buffer = Vec::new();
            if size > 0 {
                buffer = client.read(newfid, 0, u32::try_from(size).unwrap_or(u32::MAX))?;
            }
            let _ = client.clunk(newfid);
            Ok(Some(buffer))
        })();
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }

    fn setxattr(&self, path: &str, name: &str, value: &[u8]) -> Result<(), VfsError> {
        let mut client = self.lock()?;
        let fid = client.open_path(path).map_err(vfs_error)?;
        let outcome = client.xattrcreate(fid, name, value.len() as u64, 0);
        let _ = client.clunk(fid);
        outcome.map_err(vfs_error)
    }
}

impl Reader<'_> {
    // (the handshake reads the version string with `Reader::string`)
}

/// The `io` import is kept for the error type in signatures.
#[allow(dead_code)]
fn _io_error_used() -> io::Error {
    io::Error::other("9P")
}

#[allow(dead_code)]
fn _write_used<W: Write>(_w: W) {}
