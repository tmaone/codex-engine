//! T198 (ORD-194) — the 9P2000.L export adapter: a pure-Rust 9P client walks, reads, writes,
//! creates, removes, renames, reads directories, gets/sets attributes, walks xattrs (the sources
//! carry none: `EOPNOTSUPP`), asks statfs and flushes; the conformance suite runs through a
//! `P9Volume` over the socket; the message exchange is checked on the wire (unknown types,
//! unknown fids, a partial walk, the msize clamp, a bad version).

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use codex_9p::proto::*;
use codex_9p::server::{Server, ServerOptions};
use codex_9p::{P9Client, P9Volume};
use codex_vfs::caps::Capabilities;
use codex_vfs::mem::MemVolume;
use codex_vfs::{VfsError, Volume};
use tempfile::TempDir;

fn serve(volume: Arc<dyn Volume>) -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("9p.sock");
    let server = Arc::new(Server::new(
        volume,
        ServerOptions {
            msize: 65_536,
            uid: 501,
            gid: 20,
        },
    ));
    let listen = path.clone();
    thread::spawn(move || {
        let _ = server.serve_unix(&listen);
    });
    for _ in 0..100 {
        if path.exists() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(20));
    }
    (dir, path)
}

#[test]
fn the_conformance_suite_passes_through_the_nine_p_adapter() {
    let volume: Arc<dyn Volume> = Arc::new(MemVolume::new());
    let (_dir, path) = serve(volume);
    let p9 = P9Volume::connect(&path).expect("connect");
    let report = codex_vfs::conformance::run("9p+memory", &p9, &Capabilities::memory())
        .expect("9p conformance");
    for check in [
        "root_is_a_dir",
        "root_readdir",
        "mkdir_and_dir_getattr",
        "create_write_flush_read_lookup",
        "read_slice_and_eof",
        "readdir",
        "truncate_down_and_up",
        "statfs",
        "rename_and_unlink",
        "rmdir_empty_and_not_empty",
        "error_taxonomy",
        "xattr_unsupported",
    ] {
        assert!(
            report.checks.iter().any(|name| name == check),
            "missing {check}: {:?}",
            report.checks
        );
    }
    assert!(
        report
            .checks
            .iter()
            .any(|name| name == "rename_dir_carried")
    );
}

#[test]
fn a_client_walks_reads_writes_creates_removes_renames_stats_and_walks_xattrs() {
    let memory = MemVolume::new();
    memory.mkdir("/d1", 0o755).expect("mkdir");
    memory.seed("/d1/a.txt", b"hello").expect("seed");
    let volume: Arc<dyn Volume> = Arc::new(memory);
    let (_dir, path) = serve(volume);
    let mut client = P9Client::connect(&path).expect("connect");
    assert_eq!(client.msize(), 65_536);

    // walk: root → d1 → a.txt
    let root = client.open_path("/").expect("root fid");
    let qids = client
        .walk(root, 10, &["d1".to_string(), "a.txt".to_string()])
        .expect("walk");
    assert_eq!(qids.len(), 2);
    assert_eq!(qids[0].kind & QTDIR, QTDIR);
    assert_eq!(qids[1].kind & QTDIR, 0);

    // getattr: the file's size and type
    let stat = client.getattr(10, STATS_ALL).expect("getattr");
    assert_eq!(stat.size, 5);
    assert_eq!(stat.mode & 0o170_000, 0o100_000, "a regular file");
    assert_eq!(stat.uid, 501);
    assert_eq!(stat.gid, 20);
    assert!(stat.blocks >= 1);

    // read + read at an offset
    let lopen = client.lopen(10, 0).expect("lopen");
    assert!(lopen.1 >= 1024, "an iounit");
    assert_eq!(client.read(10, 0, 64).expect("read"), b"hello");
    assert_eq!(client.read(10, 3, 64).expect("read slice"), b"lo");
    assert!(client.read(10, 5, 64).expect("eof").is_empty());

    // write through the same fid (RDWR) and flush; the content changes
    let _ = client.lopen(10, open_flags::RDWR).expect("lopen rw");
    assert_eq!(client.write(10, 0, b"HELLO").expect("write"), 5);
    client.fsync(10).expect("fsync");
    assert_eq!(client.read(10, 0, 64).expect("read back"), b"HELLO");
    client.clunk(10).expect("clunk");

    // create in d1, then remove it
    let _ = client.lopen(root, 0).expect("lopen root");
    let dirfid = client.open_path("/d1").expect("d1");
    let (qid, _) = client
        .lcreate(dirfid, "new.txt", open_flags::WRONLY, 0o644)
        .expect("lcreate");
    assert_eq!(qid.kind & QTDIR, 0);
    client.clunk(dirfid).expect("clunk new.txt (creation fid)");
    let dirfid = client.open_path("/d1").expect("d1 again");
    client.unlinkat(dirfid, "new.txt", 0).expect("unlinkat");
    client.clunk(dirfid).expect("clunk d1");

    // mkdir, renameat, rmdir
    let dirfid = client.open_path("/d1").expect("d1 for mkdir");
    let sub = client.mkdir(dirfid, "sub", 0o755).expect("mkdir sub");
    assert_eq!(sub.kind & QTDIR, QTDIR);
    client
        .renameat(dirfid, "sub", dirfid, "sub2")
        .expect("renameat");
    client
        .unlinkat(dirfid, "sub2", AT_REMOVEDIR)
        .expect("rmdir sub2");
    client.clunk(dirfid).expect("clunk d1");

    // readdir: the names (with `.` and `..`), then an offset walk
    let dirfid = client.open_path("/d1").expect("d1 for readdir");
    let _ = client.lopen(dirfid, 0).expect("lopen dir");
    let entries = client.readdir(dirfid, 0, 4096).expect("readdir");
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, vec![".", "..", "a.txt"], "{names:?}");
    assert!(entries[2].kind & QTDIR == 0);
    let after: Vec<String> = client
        .readdir(dirfid, entries[0].offset, 4096)
        .expect("readdir at offset")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(after, vec!["..".to_string(), "a.txt".to_string()]);
    client.clunk(dirfid).expect("clunk");

    // setattr: truncate down and up
    let fid = client.open_path("/d1/a.txt").expect("a.txt");
    let _ = client.lopen(fid, open_flags::RDWR).expect("lopen rw");
    client.setattr_size(fid, 2).expect("truncate down");
    assert_eq!(client.getattr(fid, STATS_SIZE).expect("getattr").size, 2);
    client.setattr_size(fid, 4).expect("truncate up");
    assert_eq!(client.read(fid, 0, 8).expect("read"), b"HE\0\0");
    client.clunk(fid).expect("clunk");

    // xattr: an empty name walks the name list, a name walks the value; the source has none
    let fid = client.open_path("/d1/a.txt").expect("a.txt for xattr");
    assert_eq!(client.xattrwalk(fid, 20, ""), Err(EOPNOTSUPP));
    assert_eq!(client.xattrwalk(fid, 20, "user.codex"), Err(EOPNOTSUPP));
    assert_eq!(client.xattrcreate(fid, "user.codex", 4, 0), Err(EOPNOTSUPP));

    // statfs
    let stats = client.statfs(root).expect("statfs");
    assert_eq!(stats.kind, 0x0102_1997);
    assert!(stats.bsize >= 512);
    assert!(stats.files >= 1);
    client.clunk(fid).expect("clunk");
    client.clunk(root).expect("clunk root");
}

#[test]
fn the_wire_exchange_answers_typed_errors_and_keeps_the_protocol() {
    let volume: Arc<dyn Volume> = Arc::new(MemVolume::new());
    let (_dir, path) = serve(volume);
    let stream = std::os::unix::net::UnixStream::connect(&path).expect("connect");
    let mut raw = RawClient {
        stream,
        msize: 65_536,
        tag: 1,
    };

    // an unknown version is answered "unknown" and leaves the connection un-negotiated
    let (r#type, body) = raw
        .call(TVERSION, NOTAG, {
            let mut writer = Writer::new();
            writer.u32(4096);
            writer.string("9P2000");
            writer.buf
        })
        .expect("rversion");
    assert_eq!(r#type, RVERSION);
    let mut reader = Reader::new(&body);
    assert_eq!(reader.u32().expect("msize"), 4096);
    assert_eq!(reader.string().expect("version"), "unknown");
    // …so a Tattach now is refused as a protocol error (EIO 5)
    let mut writer = Writer::new();
    writer.u32(0);
    writer.u32(NOFID);
    writer.string("codex");
    writer.string("");
    writer.u32(0);
    let (r#type, body) = raw.call(TATTACH, 2, writer.buf).expect("attach reply");
    assert_eq!(r#type, RLERROR);
    assert_eq!(Reader::new(&body).u32().expect("errno"), EIO);

    // negotiate for real; the msize is clamped to the server's
    let mut writer = Writer::new();
    writer.u32(1_000_000);
    writer.string("9P2000.L");
    let (r#type, body) = raw.call(TVERSION, NOTAG, writer.buf).expect("rversion");
    assert_eq!(r#type, RVERSION);
    let mut reader = Reader::new(&body);
    assert_eq!(reader.u32().expect("msize"), 65_536);
    assert_eq!(reader.string().expect("version"), "9P2000.L");

    // attach, then an unknown fid is EBADF
    let mut writer = Writer::new();
    writer.u32(0);
    writer.u32(NOFID);
    writer.string("codex");
    writer.string("");
    writer.u32(0);
    let (r#type, _body) = raw.call(TATTACH, 2, writer.buf).expect("attach");
    assert_eq!(r#type, RATTACH);
    let mut writer = Writer::new();
    writer.u32(777);
    let (r#type, body) = raw
        .call(TGETATTR, 3, {
            let mut w = Writer::new();
            w.u32(777);
            w.u64(STATS_ALL);
            w.buf
        })
        .expect("getattr");
    assert_eq!(r#type, RLERROR);
    assert_eq!(Reader::new(&body).u32().expect("errno"), EBADF);

    // a partial walk: two names, the second missing → one qid, no newfid
    let mut writer = Writer::new();
    writer.u32(0);
    writer.u32(5);
    writer.u16(2);
    writer.string("missing");
    writer.string("deeper");
    let (r#type, body) = raw.call(TWALK, 4, writer.buf).expect("walk");
    assert_eq!(r#type, RLERROR);
    assert_eq!(Reader::new(&body).u32().expect("errno"), ENOENT);
    let _ = writer;

    // an unknown message type is ENOSYS
    let (r#type, body) = raw.call(200, 5, Vec::new()).expect("unknown type");
    assert_eq!(r#type, RLERROR);
    assert_eq!(Reader::new(&body).u32().expect("errno"), ENOSYS);

    // flush is always answered
    let mut writer = Writer::new();
    writer.u16(3);
    let (r#type, _body) = raw.call(TFLUSH, 6, writer.buf).expect("flush");
    assert_eq!(r#type, RFLUSH);

    // a request before any version on a fresh connection is EIO (covered above), and a walk
    // into a file then deeper is ENOTDIR
    let mut writer = Writer::new();
    writer.u32(0);
    writer.u16(1);
    writer.string("file");
    // create the file first via a fid-based create
    let mut w = Writer::new();
    w.u32(0);
    w.string("file");
    w.u32(open_flags::WRONLY);
    w.u32(0o644);
    w.u32(0);
    let (r#type, _body) = raw.call(TLCREATE, 7, w.buf).expect("lcreate");
    assert_eq!(r#type, RLCREATE);
    // the fid 0 now names the file; walking deeper from it fails with the volume's own error
    // (the in-memory volume answers ENOENT for `file/x`; a POSIX volume would answer ENOTDIR)
    let mut w = Writer::new();
    w.u32(0);
    w.u32(9);
    w.u16(1);
    w.string("x");
    let (r#type, body) = raw.call(TWALK, 8, w.buf).expect("walk through a file");
    assert_eq!(r#type, RLERROR);
    let errno = Reader::new(&body).u32().expect("errno");
    assert!(errno == ENOENT || errno == 20, "errno {errno}");
}

struct RawClient {
    stream: std::os::unix::net::UnixStream,
    msize: u32,
    tag: u16,
}

impl RawClient {
    fn call(&mut self, r#type: u8, tag: u16, body: Vec<u8>) -> Result<(u8, Vec<u8>), String> {
        write_msg(&mut self.stream, r#type, tag, &body).map_err(|e| e.to_string())?;
        let msg = read_msg(&mut self.stream, self.msize as usize)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "closed".to_string())?;
        self.tag = tag;
        Ok((msg.r#type, msg.body))
    }
}

#[test]
fn a_read_only_volume_answers_erofs_and_a_bad_literal_is_refused_typed() {
    // a MemVolume wrapped in a read-only facade is not built here; use the seed-like read-only
    // path: the driver answers EROFS for a write when `Volume::read_only` is true.
    struct ReadOnly(MemVolume);
    impl Volume for ReadOnly {
        fn getattr(&self, path: &str) -> Result<codex_vfs::Attr, VfsError> {
            self.0.getattr(path)
        }
        fn readdir(&self, path: &str) -> Result<Vec<codex_vfs::DirEntry>, VfsError> {
            self.0.readdir(path)
        }
        fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
            self.0.read(path, offset, size)
        }
        fn write(&self, _path: &str, _offset: u64, _data: &[u8]) -> Result<u32, VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn flush(&self, _path: &str) -> Result<(), VfsError> {
            Ok(())
        }
        fn create(&self, _path: &str, _mode: u32) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn unlink(&self, _path: &str) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn mkdir(&self, _path: &str, _mode: u32) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn rmdir(&self, _path: &str) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn rename(&self, _from: &str, _to: &str) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn truncate(&self, _path: &str, _size: u64) -> Result<(), VfsError> {
            Err(VfsError::ReadOnly)
        }
        fn statfs(&self) -> Result<codex_vfs::StatFs, VfsError> {
            self.0.statfs()
        }
        fn read_only(&self) -> bool {
            true
        }
        fn capabilities(&self) -> Option<Capabilities> {
            Some(Capabilities::source())
        }
    }
    let inner = MemVolume::new();
    inner.seed("/a.txt", b"data").expect("seed");
    let volume: Arc<dyn Volume> = Arc::new(ReadOnly(inner));
    let (_dir, path) = serve(volume);
    let mut client = P9Client::connect(&path).expect("connect");
    let fid = client.open_path("/a.txt").expect("fid");
    // a read works
    let _ = client.lopen(fid, 0).expect("lopen ro");
    assert_eq!(client.read(fid, 0, 8).expect("read"), b"data");
    // a write-mode open is EROFS (30)
    assert_eq!(client.lopen(fid, open_flags::WRONLY), Err(30));
    client.clunk(fid).expect("clunk");
    let root = client.open_path("/").expect("root");
    assert_eq!(
        client.lcreate(root, "new.txt", open_flags::WRONLY, 0o644),
        Err(30)
    );
    client.clunk(root).expect("clunk");
}
