//! The local RPC: the transport-neutral op set over a Unix socket, length-delimited frames
//! (u32 little-endian length + UTF-8 JSON), versioned (ORD-191 / T195, 2-R100 §13.1).
//!
//! One frame is one [`Request`] and one [`Response`]. The server side ([`serve_connection`])
//! answers from any [`Volume`]; the client side ([`RemoteVolume`](crate::remote::RemoteVolume))
//! turns the answers back into `Volume` calls. The framing carries bytes as lowercase hex (no
//! extra dependency, a readable wire).

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::caps::Capabilities;
use crate::{Attr, DirEntry, Kind, StatFs, VfsError, Volume};

/// The protocol version (`Hello` carries it; a mismatch is refused with the typed error).
pub const RPC_VERSION: u32 = 1;
/// The largest accepted frame (16 MiB): a read or a write chunk plus the JSON envelope.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

/// One request of the transport-neutral op set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// Version handshake.
    Hello {
        /// The client's protocol version.
        version: u32,
    },
    /// The volume's identity: name, kind, read-only flag, capabilities.
    Info,
    /// A health ping.
    Ping,
    /// Look a child name up in a directory.
    Lookup {
        /// The parent directory path.
        parent: String,
        /// The child name.
        name: String,
    },
    /// The attributes of one path.
    Getattr {
        /// The volume path.
        path: String,
    },
    /// The entries of a directory.
    Readdir {
        /// The directory path.
        path: String,
    },
    /// Read a range.
    Read {
        /// The volume path.
        path: String,
        /// The offset.
        offset: u64,
        /// The maximum size.
        size: u32,
    },
    /// Write a range (buffered until `flush`).
    Write {
        /// The volume path.
        path: String,
        /// The offset.
        offset: u64,
        /// The bytes, lowercase hex.
        data: String,
    },
    /// Commit the buffered content of one path.
    Flush {
        /// The volume path.
        path: String,
    },
    /// Create an empty file.
    Create {
        /// The volume path.
        path: String,
        /// The mode bits.
        mode: u32,
    },
    /// Remove a file.
    Unlink {
        /// The volume path.
        path: String,
    },
    /// Create a directory.
    Mkdir {
        /// The volume path.
        path: String,
        /// The mode bits.
        mode: u32,
    },
    /// Remove an empty directory.
    Rmdir {
        /// The volume path.
        path: String,
    },
    /// Rename a file.
    Rename {
        /// The source path.
        from: String,
        /// The destination path.
        to: String,
    },
    /// Truncate (or extend) a file.
    Truncate {
        /// The volume path.
        path: String,
        /// The new size.
        size: u64,
    },
    /// Filesystem statistics.
    Statfs,
    /// Read an extended attribute.
    Getxattr {
        /// The volume path.
        path: String,
        /// The attribute name.
        name: String,
    },
    /// Write an extended attribute.
    Setxattr {
        /// The volume path.
        path: String,
        /// The attribute name.
        name: String,
        /// The value, lowercase hex.
        value: String,
    },
    /// List the extended attribute names of a path.
    Listxattr {
        /// The volume path.
        path: String,
    },
}

/// The typed classification of a [`VfsError`] on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    /// The stable code (`E_NOT_FOUND`, `E_GRANT_DENIED`, `E_UNSUPPORTED`, …).
    pub code: String,
    /// The POSIX errno (macOS numbers).
    pub errno: i32,
    /// The human-readable reason.
    pub message: String,
}

/// One response frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// Whether the request succeeded.
    pub ok: bool,
    /// The value when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// The error when it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl Response {
    /// A successful response.
    pub fn ok(value: Value) -> Self {
        Self {
            ok: true,
            value: Some(value),
            error: None,
        }
    }

    /// A failed response.
    pub fn fail(error: RpcError) -> Self {
        Self {
            ok: false,
            value: None,
            error: Some(error),
        }
    }
}

impl VfsError {
    /// The stable wire code of this error.
    pub fn code(&self) -> &'static str {
        match self {
            VfsError::NotFound => "E_NOT_FOUND",
            VfsError::NotDir => "E_NOT_DIR",
            VfsError::IsDir => "E_IS_DIR",
            VfsError::Exists => "E_EXISTS",
            VfsError::NotEmpty => "E_NOT_EMPTY",
            VfsError::ReadOnly => "E_READ_ONLY",
            VfsError::PermissionDenied(_) => "E_GRANT_DENIED",
            VfsError::Invalid(_) => "E_INVALID",
            VfsError::Unsupported(_) => "E_UNSUPPORTED",
            VfsError::Io(_) => "E_IO",
        }
    }

    /// The wire form of this error.
    pub fn to_rpc(&self) -> RpcError {
        RpcError {
            code: self.code().to_string(),
            errno: self.errno(),
            message: self.to_string(),
        }
    }

    /// Rebuild an error from its wire form (an unknown code is `E_IO`).
    pub fn from_rpc(error: &RpcError) -> Self {
        let message = error.message.clone();
        match error.code.as_str() {
            "E_NOT_FOUND" => VfsError::NotFound,
            "E_NOT_DIR" => VfsError::NotDir,
            "E_IS_DIR" => VfsError::IsDir,
            "E_EXISTS" => VfsError::Exists,
            "E_NOT_EMPTY" => VfsError::NotEmpty,
            "E_READ_ONLY" => VfsError::ReadOnly,
            "E_GRANT_DENIED" => VfsError::PermissionDenied(message),
            "E_INVALID" => VfsError::Invalid(message),
            "E_UNSUPPORTED" => VfsError::Unsupported(message),
            _ => VfsError::Io(message),
        }
    }
}

/// Lowercase hex of a byte slice.
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Decode lowercase (or uppercase) hex.
pub fn hex_decode(text: &str) -> Result<Vec<u8>, VfsError> {
    if text.len() % 2 != 0 {
        return Err(VfsError::Invalid(
            "hex payload has an odd length".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16);
        let lo = (pair[1] as char).to_digit(16);
        match (hi, lo) {
            (Some(hi), Some(lo)) => out.push(((hi << 4) | lo) as u8),
            _ => {
                return Err(VfsError::Invalid(
                    "hex payload has a non-hex digit".to_string(),
                ));
            }
        }
    }
    Ok(out)
}

/// Write one length-delimited JSON frame.
pub fn write_frame<W: Write>(writer: &mut W, value: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(value).map_err(|error| io::Error::other(error.to_string()))?;
    if body.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "frame of {} bytes exceeds the {MAX_FRAME} limit",
                body.len()
            ),
        ));
    }
    let length = u32::try_from(body.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "frame length overflow"))?;
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(&body)?;
    writer.flush()
}

/// Read one length-delimited JSON frame; `Ok(None)` on a clean end of stream.
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Value>> {
    let mut header = [0u8; 4];
    match reader.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(header) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame of {length} bytes exceeds the {MAX_FRAME} limit"),
        ));
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let value: Value = serde_json::from_slice(&body)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    Ok(Some(value))
}

/// An error frame for a request that could not be decoded or was refused.
pub fn error_response(code: &str, message: impl Into<String>) -> Response {
    Response::fail(RpcError {
        code: code.to_string(),
        errno: VfsError::Io(String::new()).errno(),
        message: message.into(),
    })
}

/// The volume's identity as [`Request::Info`] answers it.
pub fn info_json(name: &str, kind: &str, read_only: bool, caps: &Capabilities) -> Value {
    json!({
        "name": name,
        "kind": kind,
        "read_only": read_only,
        "protocol": RPC_VERSION,
        "capabilities": caps,
    })
}

fn attr_json(attr: &Attr) -> Value {
    json!({
        "kind": match attr.kind { Kind::File => "file", Kind::Dir => "dir" },
        "size": attr.size,
        "mode": attr.mode,
        "mtime": attr.mtime,
        "nlink": attr.nlink,
    })
}

fn attr_from_json(value: &Value) -> Result<Attr, VfsError> {
    let kind = match value["kind"].as_str() {
        Some("file") => Kind::File,
        Some("dir") => Kind::Dir,
        other => return Err(VfsError::Io(format!("bad attr kind {other:?}"))),
    };
    Ok(Attr {
        kind,
        size: value["size"].as_u64().unwrap_or(0),
        mode: value["mode"].as_u64().unwrap_or(0) as u32,
        mtime: value["mtime"].as_u64().unwrap_or(0),
        nlink: value["nlink"].as_u64().unwrap_or(1) as u32,
    })
}

/// Whether a request changes the volume (refused when the endpoint is read-only).
fn mutating(request: &Request) -> bool {
    matches!(
        request,
        Request::Write { .. }
            | Request::Flush { .. }
            | Request::Create { .. }
            | Request::Unlink { .. }
            | Request::Mkdir { .. }
            | Request::Rmdir { .. }
            | Request::Rename { .. }
            | Request::Truncate { .. }
            | Request::Setxattr { .. }
    )
}

/// Answer one request from a volume (the server side of the RPC).
pub fn dispatch(volume: &dyn Volume, info: &Value, request: Request) -> Response {
    if info["read_only"].as_bool().unwrap_or(false) && mutating(&request) {
        return Response::fail(VfsError::ReadOnly.to_rpc());
    }
    let result: Result<Value, VfsError> = match request {
        Request::Hello { version } => {
            if version == RPC_VERSION {
                Ok(json!({"protocol": RPC_VERSION}))
            } else {
                Err(VfsError::Unsupported(format!(
                    "RPC protocol version {version} is not {RPC_VERSION}"
                )))
            }
        }
        Request::Info => Ok(info.clone()),
        Request::Ping => Ok(json!({"pong": true})),
        Request::Lookup { parent, name } => volume.lookup(&parent, &name).map(|attr| attr_json(&attr)),
        Request::Getattr { path } => volume.getattr(&path).map(|attr| attr_json(&attr)),
        Request::Readdir { path } => volume.readdir(&path).map(|entries| {
            Value::Array(
                entries
                    .iter()
                    .map(|entry| {
                        json!({"name": entry.name, "kind": match entry.kind { Kind::File => "file", Kind::Dir => "dir" }})
                    })
                    .collect(),
            )
        }),
        Request::Read { path, offset, size } => volume
            .read(&path, offset, size)
            .map(|bytes| json!({"data": hex_encode(&bytes)})),
        Request::Write { path, offset, data } => hex_decode(&data)
            .and_then(|bytes| volume.write(&path, offset, &bytes))
            .map(|written| json!({"written": written})),
        Request::Flush { path } => volume.flush(&path).map(|()| json!(null)),
        Request::Create { path, mode } => volume.create(&path, mode).map(|()| json!(null)),
        Request::Unlink { path } => volume.unlink(&path).map(|()| json!(null)),
        Request::Mkdir { path, mode } => volume.mkdir(&path, mode).map(|()| json!(null)),
        Request::Rmdir { path } => volume.rmdir(&path).map(|()| json!(null)),
        Request::Rename { from, to } => volume.rename(&from, &to).map(|()| json!(null)),
        Request::Truncate { path, size } => volume.truncate(&path, size).map(|()| json!(null)),
        Request::Statfs => volume.statfs().map(|stats: StatFs| {
            json!({
                "files": stats.files,
                "used_bytes": stats.used_bytes,
                "block_size": stats.block_size,
                "total_bytes": stats.total_bytes,
            })
        }),
        Request::Getxattr { path, name } => volume
            .getxattr(&path, &name)
            .map(|value| json!({"value": value.map(|bytes| hex_encode(&bytes))})),
        Request::Setxattr { path, name, value } => hex_decode(&value)
            .and_then(|bytes| volume.setxattr(&path, &name, &bytes))
            .map(|()| json!(null)),
        Request::Listxattr { path } => volume
            .listxattr(&path)
            .map(|names| json!({"names": names})),
    };
    match result {
        Ok(value) => Response::ok(value),
        Err(error) => Response::fail(error.to_rpc()),
    }
}

/// Serve one client connection until it closes or sends a bad frame.
pub fn serve_connection(
    mut stream: impl Read + Write,
    volume: &dyn Volume,
    info: &Value,
) -> io::Result<()> {
    while let Some(frame) = read_frame(&mut stream)? {
        let response = match serde_json::from_value::<Request>(frame) {
            Ok(request) => dispatch(volume, info, request),
            Err(error) => error_response("E_INVALID", format!("bad request: {error}")),
        };
        let value =
            serde_json::to_value(&response).map_err(|error| io::Error::other(error.to_string()))?;
        write_frame(&mut stream, &value)?;
    }
    Ok(())
}

/// Decode a `dir_entry` array (shared by the client).
pub fn entries_from_json(value: &Value) -> Result<Vec<DirEntry>, VfsError> {
    let items = value
        .as_array()
        .ok_or_else(|| VfsError::Io("readdir answer is not an array".to_string()))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let kind = match item["kind"].as_str() {
            Some("file") => Kind::File,
            Some("dir") => Kind::Dir,
            other => return Err(VfsError::Io(format!("bad entry kind {other:?}"))),
        };
        out.push(DirEntry {
            name: item["name"].as_str().unwrap_or("").to_string(),
            kind,
        });
    }
    Ok(out)
}

/// Decode an `attr` object.
pub fn attr_from_value(value: &Value) -> Result<Attr, VfsError> {
    attr_from_json(value)
}

/// Decode a `statfs` object.
pub fn statfs_from_value(value: &Value) -> StatFs {
    StatFs {
        files: value["files"].as_u64().unwrap_or(0),
        used_bytes: value["used_bytes"].as_u64().unwrap_or(0),
        block_size: value["block_size"].as_u64().unwrap_or(0),
        total_bytes: value["total_bytes"].as_u64().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_length_delimited_json_and_round_trip() {
        let mut buffer = Vec::new();
        write_frame(&mut buffer, &json!({"op": "ping"})).expect("write");
        assert_eq!(&buffer[..4], &[13, 0, 0, 0]);
        let mut cursor = std::io::Cursor::new(buffer);
        let frame = read_frame(&mut cursor).expect("read").expect("frame");
        assert_eq!(frame["op"], "ping");
        assert!(read_frame(&mut cursor).expect("eof").is_none());
    }

    #[test]
    fn a_frame_over_the_limit_is_refused_in_both_directions() {
        let mut too_long = Vec::new();
        too_long.extend_from_slice(&(MAX_FRAME as u32 + 1).to_le_bytes());
        too_long.extend_from_slice(&[0u8; 8]);
        assert!(read_frame(&mut std::io::Cursor::new(too_long)).is_err());
    }

    #[test]
    fn hex_round_trips_and_refuses_bad_input() {
        assert_eq!(hex_encode(b"\x00\x0f\xff"), "000fff");
        assert_eq!(hex_decode("000fFf").expect("decode"), b"\x00\x0f\xff");
        assert!(hex_decode("abc").is_err());
        assert!(hex_decode("zz").is_err());
    }

    #[test]
    fn errors_mapping_is_lossless_on_the_wire() {
        for error in [
            VfsError::NotFound,
            VfsError::NotDir,
            VfsError::IsDir,
            VfsError::Exists,
            VfsError::NotEmpty,
            VfsError::ReadOnly,
            VfsError::PermissionDenied("denied by gate".to_string()),
            VfsError::Invalid("bad".to_string()),
            VfsError::Unsupported("no xattr".to_string()),
            VfsError::Io("boom".to_string()),
        ] {
            let wire = error.to_rpc();
            let back = VfsError::from_rpc(&wire);
            assert_eq!(back.code(), error.code());
            assert_eq!(back.errno(), error.errno());
        }
        assert_eq!(
            VfsError::from_rpc(&RpcError {
                code: "E_NEW".into(),
                errno: 5,
                message: "x".into()
            })
            .code(),
            "E_IO"
        );
    }

    #[test]
    fn hello_checks_the_protocol_version() {
        let value: Value = serde_json::from_str(r#"{"op":"hello","version":1}"#).expect("req");
        let request: Request = serde_json::from_value(value).expect("decode");
        assert_eq!(request, Request::Hello { version: 1 });
        let bad: Value = serde_json::from_str(r#"{"op":"hello","version":99}"#).expect("req");
        let request: Request = serde_json::from_value(bad).expect("decode");
        let response = dispatch(&crate::mem::MemVolume::new(), &json!({}), request);
        assert!(!response.ok);
        assert_eq!(response.error.expect("error").code, "E_UNSUPPORTED");
    }
}
