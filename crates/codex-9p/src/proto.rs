//! The 9P2000.L wire codec (little-endian, per the `9P` / `9P2000.L` message descriptions):
//! message framing (`size[4] type[1] tag[2] body`), the primitive encoders/decoders and the
//! 9P2000.L constants the server and the client share.

use std::io::{self, Read, Write};

// 9P2000.L message types (linux `include/net/9p/9p.h`, `P9_T*` / `P9_R*`).
/// `Tlerror`.
pub const TLERROR: u8 = 6;
/// `Rlerror`.
pub const RLERROR: u8 = 7;
/// `Tstatfs`.
pub const TSTATFS: u8 = 8;
/// `Rstatfs`.
pub const RSTATFS: u8 = 9;
/// `Tlopen`.
pub const TLOPEN: u8 = 12;
/// `Rlopen`.
pub const RLOPEN: u8 = 13;
/// `Tlcreate`.
pub const TLCREATE: u8 = 14;
/// `Rlcreate`.
pub const RLCREATE: u8 = 15;
/// `Tsymlink`.
pub const TSYMLINK: u8 = 16;
/// `Rsymlink`.
pub const RSYMLINK: u8 = 17;
/// `Tmknod`.
pub const TMKNOD: u8 = 18;
/// `Rmknod`.
pub const RMKNOD: u8 = 19;
/// `Trename` (9P2000).
pub const TRENAME: u8 = 20;
/// `Rrename`.
pub const RRENAME: u8 = 21;
/// `Treadlink`.
pub const TREADLINK: u8 = 22;
/// `Rreadlink`.
pub const RREADLINK: u8 = 23;
/// `Tgetattr`.
pub const TGETATTR: u8 = 24;
/// `Rgetattr`.
pub const RGETATTR: u8 = 25;
/// `Tsetattr`.
pub const TSETATTR: u8 = 26;
/// `Rsetattr`.
pub const RSETATTR: u8 = 27;
/// `Txattrwalk`.
pub const TXATTRWALK: u8 = 30;
/// `Rxattrwalk`.
pub const RXATTRWALK: u8 = 31;
/// `Txattrcreate`.
pub const TXATTRCREATE: u8 = 32;
/// `Rxattrcreate`.
pub const RXATTRCREATE: u8 = 33;
/// `Treaddir`.
pub const TREADDIR: u8 = 40;
/// `Rreaddir`.
pub const RREADDIR: u8 = 41;
/// `Tfsync`.
pub const TFSYNC: u8 = 50;
/// `Rfsync`.
pub const RFSYNC: u8 = 51;
/// `Tlock`.
pub const TLOCK: u8 = 52;
/// `Rlock`.
pub const RLOCK: u8 = 53;
/// `Tgetlock`.
pub const TGETLOCK: u8 = 54;
/// `Rgetlock`.
pub const RGETLOCK: u8 = 55;
/// `Tlink`.
pub const TLINK: u8 = 70;
/// `Rlink`.
pub const RLINK: u8 = 71;
/// `Tmkdir`.
pub const TMKDIR: u8 = 72;
/// `Rmkdir`.
pub const RMKDIR: u8 = 73;
/// `Trenameat`.
pub const TRENAMEAT: u8 = 74;
/// `Rrenameat`.
pub const RRENAMEAT: u8 = 75;
/// `Tunlinkat`.
pub const TUNLINKAT: u8 = 76;
/// `Runlinkat`.
pub const RUNLINKAT: u8 = 77;
/// `Tversion`.
pub const TVERSION: u8 = 100;
/// `Rversion`.
pub const RVERSION: u8 = 101;
/// `Tauth`.
pub const TAUTH: u8 = 102;
/// `Rauth`.
pub const RAUTH: u8 = 103;
/// `Tattach`.
pub const TATTACH: u8 = 104;
/// `Rattach`.
pub const RATTACH: u8 = 105;
/// `Tflush`.
pub const TFLUSH: u8 = 108;
/// `Rflush`.
pub const RFLUSH: u8 = 109;
/// `Twalk`.
pub const TWALK: u8 = 110;
/// `Rwalk`.
pub const RWALK: u8 = 111;
/// `Tread`.
pub const TREAD: u8 = 116;
/// `Rread`.
pub const RREAD: u8 = 117;
/// `Twrite`.
pub const TWRITE: u8 = 118;
/// `Rwrite`.
pub const RWRITE: u8 = 119;
/// `Tclunk`.
pub const TCLUNK: u8 = 120;
/// `Rclunk`.
pub const RCLUNK: u8 = 121;
/// `Tremove`.
pub const TREMOVE: u8 = 122;
/// `Rremove`.
pub const RREMOVE: u8 = 123;

/// The qid type of a directory (`P9_QTDIR`).
pub const QTDIR: u8 = 0x80;
/// The qid type of a file (`P9_QTFILE`).
pub const QTFILE: u8 = 0x00;

/// The tag-less tag (`NOTAG`, used by `Tversion`).
pub const NOTAG: u16 = 0xffff;
/// No fid (`NOFID`, `Tattach`'s `afid`).
pub const NOFID: u32 = 0xffff_ffff;

/// The extended attribute of a file's own data (`xattrwalk` with the empty name).
pub const XATTR_NAMES: &str = "";

/// `P9_DOTL_*` open flags (the Linux values), as carried in `Tlopen` / `Tlcreate`.
pub mod open_flags {
    /// `O_RDONLY` / access mode mask.
    pub const ACCMODE: u32 = 0x3;
    /// `O_WRONLY`.
    pub const WRONLY: u32 = 0x1;
    /// `O_RDWR`.
    pub const RDWR: u32 = 0x2;
    /// `O_TRUNC`.
    pub const TRUNC: u32 = 0x200;
    /// `O_APPEND`.
    pub const APPEND: u32 = 0x400;
    /// `O_DIRECTORY`.
    pub const DIRECTORY: u32 = 0x8000;
}

/// `Tunlinkat` flags.
pub const AT_REMOVEDIR: u32 = 0x200;

/// The `P9_GETATTR_*` mask bits of `Tgetattr` / the `valid` word of `Rgetattr`.
pub const STATS_MODE: u64 = 0x1;
/// `P9_GETATTR_NLINK`.
pub const STATS_NLINK: u64 = 0x2;
/// `P9_GETATTR_UID`.
pub const STATS_UID: u64 = 0x4;
/// `P9_GETATTR_GID`.
pub const STATS_GID: u64 = 0x8;
/// `P9_GETATTR_RDEV`.
pub const STATS_RDEV: u64 = 0x10;
/// `P9_GETATTR_ATIME`.
pub const STATS_ATIME: u64 = 0x20;
/// `P9_GETATTR_MTIME`.
pub const STATS_MTIME: u64 = 0x40;
/// `P9_GETATTR_CTIME`.
pub const STATS_CTIME: u64 = 0x80;
/// `P9_GETATTR_INO`.
pub const STATS_INO: u64 = 0x100;
/// `P9_GETATTR_SIZE`.
pub const STATS_SIZE: u64 = 0x200;
/// `P9_GETATTR_BLOCKS`.
pub const STATS_BLOCKS: u64 = 0x400;
/// `P9_GETATTR_BTIME`.
pub const STATS_BTIME: u64 = 0x800;
/// `P9_GETATTR_GEN`.
pub const STATS_GEN: u64 = 0x1000;
/// `P9_GETATTR_DATA_VERSION`.
pub const STATS_DATA_VERSION: u64 = 0x2000;
/// Everything the server answers (`P9_STATS_BASIC` plus btime / gen / data_version).
pub const STATS_ALL: u64 = STATS_MODE
    | STATS_NLINK
    | STATS_UID
    | STATS_GID
    | STATS_RDEV
    | STATS_ATIME
    | STATS_MTIME
    | STATS_CTIME
    | STATS_INO
    | STATS_SIZE
    | STATS_BLOCKS
    | STATS_BTIME
    | STATS_GEN
    | STATS_DATA_VERSION;

/// The `Tsetattr` valid bits.
pub const ATTR_MODE: u32 = 0x1;
/// `P9_ATTR_UID`.
pub const ATTR_UID: u32 = 0x2;
/// `P9_ATTR_GID`.
pub const ATTR_GID: u32 = 0x4;
/// `P9_ATTR_SIZE`.
pub const ATTR_SIZE: u32 = 0x8;
/// `P9_ATTR_ATIME` (set to now).
pub const ATTR_ATIME: u32 = 0x10;
/// `P9_ATTR_MTIME` (set to now).
pub const ATTR_MTIME: u32 = 0x20;
/// `P9_ATTR_CTIME`.
pub const ATTR_CTIME: u32 = 0x40;
/// `P9_ATTR_ATIME_SET` (an explicit time follows).
pub const ATTR_ATIME_SET: u32 = 0x80;
/// `P9_ATTR_MTIME_SET`.
pub const ATTR_MTIME_SET: u32 = 0x100;

/// A 9P qid: the type byte, a version and a unique 64-bit path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Qid {
    /// `QTDIR` for a directory, `QTFILE` (`0`) for a file.
    pub kind: u8,
    /// The version of the file (the modification time is not carried; 0).
    pub version: u32,
    /// The unique identifier of the file within the export.
    pub path: u64,
}

impl Qid {
    /// Encode into `writer`.
    pub fn write(&self, writer: &mut Writer) {
        writer.u8(self.kind);
        writer.u32(self.version);
        writer.u64(self.path);
    }

    /// Decode from `reader`.
    pub fn read(reader: &mut Reader<'_>) -> Result<Self, u32> {
        Ok(Self {
            kind: reader.u8()?,
            version: reader.u32()?,
            path: reader.u64()?,
        })
    }
}

/// The one 9P error code the server answers when a request cannot be carried: `EOPNOTSUPP`.
pub const EOPNOTSUPP: u32 = 95;
/// `EINVAL`.
pub const EINVAL: u32 = 22;
/// `EIO`.
pub const EIO: u32 = 5;
/// `ENOENT`.
pub const ENOENT: u32 = 2;
/// `ENODATA`.
pub const ENODATA: u32 = 61;
/// `EBADF` — a fid the connection does not hold.
pub const EBADF: u32 = 9;
/// `ENOSYS` — a message this server does not know.
pub const ENOSYS: u32 = 38;

/// One framed message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msg {
    /// The message type.
    pub r#type: u8,
    /// The tag.
    pub tag: u16,
    /// The body, after `type` and `tag`.
    pub body: Vec<u8>,
}

/// Read one framed message (`size[4] type[1] tag[2] body`) from `reader`. `Ok(None)` on a clean
/// end of stream; a size below the 7-byte header or above `max` is a protocol error.
pub fn read_msg<R: Read>(reader: &mut R, max: usize) -> io::Result<Option<Msg>> {
    let mut header = [0u8; 4];
    match reader.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let size = u32::from_le_bytes(header) as usize;
    if !(7..=max).contains(&size) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("9P message size {size} out of range (7..={max})"),
        ));
    }
    let mut rest = vec![0u8; size - 4];
    reader.read_exact(&mut rest)?;
    Ok(Some(Msg {
        r#type: rest[0],
        tag: u16::from_le_bytes([rest[1], rest[2]]),
        body: rest[3..].to_vec(),
    }))
}

/// Write one framed message.
pub fn write_msg<W: Write>(writer: &mut W, r#type: u8, tag: u16, body: &[u8]) -> io::Result<()> {
    let size = 4 + 1 + 2 + body.len();
    let size = u32::try_from(size).map_err(|_| io::Error::other("9P message too large"))?;
    let mut frame = Vec::with_capacity(size as usize);
    frame.extend_from_slice(&size.to_le_bytes());
    frame.push(r#type);
    frame.extend_from_slice(&tag.to_le_bytes());
    frame.extend_from_slice(body);
    writer.write_all(&frame)?;
    writer.flush()
}

/// The little-endian encoder.
#[derive(Debug, Default)]
pub struct Writer {
    /// The encoded bytes.
    pub buf: Vec<u8>,
}

impl Writer {
    /// A new writer.
    pub fn new() -> Self {
        Self::default()
    }

    /// A `u8`.
    pub fn u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    /// A `u16`.
    pub fn u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// A `u32`.
    pub fn u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// A `u64`.
    pub fn u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Raw bytes.
    pub fn bytes(&mut self, value: &[u8]) {
        self.buf.extend_from_slice(value);
    }

    /// A 9P string (`u16` length + bytes; truncated at 65 535 bytes, an invariant of the type).
    pub fn string(&mut self, value: &str) {
        let bytes = value.as_bytes();
        let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
        self.u16(length);
        self.bytes(&bytes[..usize::from(length)]);
    }

    /// The number of encoded bytes.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Whether nothing has been encoded.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}

/// The little-endian decoder: a short read is `EINVAL`.
#[derive(Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader over a message body.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], u32> {
        let end = self.at.checked_add(count).ok_or(EINVAL)?;
        if end > self.data.len() {
            return Err(EINVAL);
        }
        let slice = &self.data[self.at..end];
        self.at = end;
        Ok(slice)
    }

    /// A `u8`.
    pub fn u8(&mut self) -> Result<u8, u32> {
        Ok(self.take(1)?[0])
    }

    /// A `u16`.
    pub fn u16(&mut self) -> Result<u16, u32> {
        let slice = self.take(2)?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    }

    /// A `u32`.
    pub fn u32(&mut self) -> Result<u32, u32> {
        let slice = self.take(4)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    /// A `u64`.
    pub fn u64(&mut self) -> Result<u64, u32> {
        let slice = self.take(8)?;
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(slice);
        Ok(u64::from_le_bytes(bytes))
    }

    /// A 9P string.
    pub fn string(&mut self) -> Result<String, u32> {
        let length = usize::from(self.u16()?);
        let slice = self.take(length)?;
        String::from_utf8(slice.to_vec()).map_err(|_| EINVAL)
    }

    /// `count` raw bytes.
    pub fn bytes(&mut self, count: usize) -> Result<&'a [u8], u32> {
        self.take(count)
    }

    /// The number of unread bytes.
    pub fn remaining(&self) -> usize {
        self.data.len() - self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_refuse_a_bad_size() {
        let mut writer = Writer::new();
        writer.u32(7);
        writer.string("9P2000.L");
        let mut framed = Vec::new();
        write_msg(&mut framed, TVERSION, NOTAG, &writer.buf).expect("write");
        let mut cursor = std::io::Cursor::new(framed);
        let msg = read_msg(&mut cursor, 1024).expect("read").expect("message");
        assert_eq!(msg.r#type, TVERSION);
        assert_eq!(msg.tag, NOTAG);
        let mut reader = Reader::new(&msg.body);
        assert_eq!(reader.u32().expect("msize"), 7);
        assert_eq!(reader.string().expect("version"), "9P2000.L");
        assert_eq!(reader.remaining(), 0);
        // a size below the header is refused
        let mut bad = std::io::Cursor::new(3u32.to_le_bytes().to_vec());
        assert!(read_msg(&mut bad, 1024).is_err());
        // a short body is an EINVAL
        assert_eq!(Reader::new(&[1, 2]).u32(), Err(EINVAL));
    }
}
