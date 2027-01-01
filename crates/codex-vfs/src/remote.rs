//! The RPC client: a [`Volume`] that speaks the framed protocol of [`crate::rpc`] over a Unix
//! socket (ORD-191 / T195). `codex-mount-fuse` is this client plus the libfuse translation, so the
//! FUSE helper holds no filesystem semantics.

use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::caps::Capabilities;
use crate::rpc::{
    Request, Response, attr_from_value, entries_from_json, read_frame, statfs_from_value,
    write_frame,
};
use crate::{Attr, DirEntry, StatFs, VfsError, Volume};

/// What a volume endpoint answers to `Info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeInfo {
    /// The volume's name (the share or workspace set).
    pub name: String,
    /// `share`, `home` or `memory`.
    pub kind: String,
    /// Whether the volume refuses writes.
    pub read_only: bool,
    /// The capabilities the source declares.
    pub capabilities: Capabilities,
    /// The RPC protocol version the endpoint speaks.
    pub protocol: u32,
}

/// The RPC client volume.
#[derive(Debug)]
pub struct RemoteVolume {
    stream: Mutex<UnixStream>,
    info: VolumeInfo,
}

impl RemoteVolume {
    /// Connect to a volume endpoint (`$runtime/<volume>.sock`) and complete the handshake.
    pub fn connect(socket: &Path) -> Result<Self, String> {
        let stream = UnixStream::connect(socket).map_err(|error| {
            format!(
                "cannot reach the mount endpoint {}: {error}",
                socket.display()
            )
        })?;
        Self::from_stream(stream)
    }

    /// Wrap a connected stream and complete the handshake.
    pub fn from_stream(stream: UnixStream) -> Result<Self, String> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
        let volume = Self {
            stream: Mutex::new(stream),
            info: VolumeInfo {
                name: String::new(),
                kind: String::new(),
                read_only: false,
                capabilities: Capabilities::fuse_t(),
                protocol: 0,
            },
        };
        let hello = volume
            .call(Request::Hello {
                version: crate::rpc::RPC_VERSION,
            })
            .map_err(|error| format!("the mount endpoint refused the handshake: {error}"))?;
        let protocol = hello["protocol"].as_u64().unwrap_or(0) as u32;
        let info = volume
            .call(Request::Info)
            .map_err(|error| format!("the mount endpoint answered no info: {error}"))?;
        let capabilities: Capabilities = serde_json::from_value(info["capabilities"].clone())
            .map_err(|error| format!("the endpoint declared no capabilities: {error}"))?;
        let mut volume = volume;
        volume.info = VolumeInfo {
            name: info["name"].as_str().unwrap_or("").to_string(),
            kind: info["kind"].as_str().unwrap_or("").to_string(),
            read_only: info["read_only"].as_bool().unwrap_or(false),
            capabilities,
            protocol,
        };
        Ok(volume)
    }

    /// What the endpoint answered to `Info`.
    pub fn info(&self) -> &VolumeInfo {
        &self.info
    }

    /// The capabilities the source declared.
    pub fn capabilities(&self) -> &Capabilities {
        &self.info.capabilities
    }

    /// One request/response exchange on the connection.
    pub fn call(&self, request: Request) -> Result<Value, VfsError> {
        let mut stream = self
            .stream
            .lock()
            .map_err(|_| VfsError::Io("the RPC stream lock is poisoned".to_string()))?;
        let frame = serde_json::to_value(&request)
            .map_err(|error| VfsError::Invalid(format!("request: {error}")))?;
        write_frame(&mut *stream, &frame)
            .map_err(|error| VfsError::Io(format!("rpc write: {error}")))?;
        let Some(answer) =
            read_frame(&mut *stream).map_err(|error| VfsError::Io(format!("rpc read: {error}")))?
        else {
            return Err(VfsError::Io(
                "the mount endpoint closed the connection".to_string(),
            ));
        };
        let response: Response = serde_json::from_value(answer)
            .map_err(|error| VfsError::Io(format!("rpc answer: {error}")))?;
        if response.ok {
            Ok(response.value.unwrap_or(Value::Null))
        } else {
            Err(VfsError::from_rpc(&response.error.unwrap_or(
                crate::rpc::RpcError {
                    code: "E_IO".to_string(),
                    errno: 5,
                    message: "empty error frame".to_string(),
                },
            )))
        }
    }
}

impl Volume for RemoteVolume {
    fn getattr(&self, path: &str) -> Result<Attr, VfsError> {
        let value = self.call(Request::Getattr {
            path: path.to_string(),
        })?;
        attr_from_value(&value)
    }

    fn lookup(&self, parent: &str, name: &str) -> Result<Attr, VfsError> {
        let value = self.call(Request::Lookup {
            parent: parent.to_string(),
            name: name.to_string(),
        })?;
        attr_from_value(&value)
    }

    fn readdir(&self, path: &str) -> Result<Vec<DirEntry>, VfsError> {
        let value = self.call(Request::Readdir {
            path: path.to_string(),
        })?;
        entries_from_json(&value)
    }

    fn read(&self, path: &str, offset: u64, size: u32) -> Result<Vec<u8>, VfsError> {
        let value = self.call(Request::Read {
            path: path.to_string(),
            offset,
            size,
        })?;
        crate::rpc::hex_decode(value["data"].as_str().unwrap_or(""))
    }

    fn write(&self, path: &str, offset: u64, data: &[u8]) -> Result<u32, VfsError> {
        let value = self.call(Request::Write {
            path: path.to_string(),
            offset,
            data: crate::rpc::hex_encode(data),
        })?;
        Ok(value["written"].as_u64().unwrap_or(0) as u32)
    }

    fn flush(&self, path: &str) -> Result<(), VfsError> {
        self.call(Request::Flush {
            path: path.to_string(),
        })?;
        Ok(())
    }

    fn create(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        self.call(Request::Create {
            path: path.to_string(),
            mode,
        })?;
        Ok(())
    }

    fn unlink(&self, path: &str) -> Result<(), VfsError> {
        self.call(Request::Unlink {
            path: path.to_string(),
        })?;
        Ok(())
    }

    fn mkdir(&self, path: &str, mode: u32) -> Result<(), VfsError> {
        self.call(Request::Mkdir {
            path: path.to_string(),
            mode,
        })?;
        Ok(())
    }

    fn rmdir(&self, path: &str) -> Result<(), VfsError> {
        self.call(Request::Rmdir {
            path: path.to_string(),
        })?;
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        self.call(Request::Rename {
            from: from.to_string(),
            to: to.to_string(),
        })?;
        Ok(())
    }

    fn truncate(&self, path: &str, size: u64) -> Result<(), VfsError> {
        self.call(Request::Truncate {
            path: path.to_string(),
            size,
        })?;
        Ok(())
    }

    fn statfs(&self) -> Result<StatFs, VfsError> {
        let value = self.call(Request::Statfs)?;
        Ok(statfs_from_value(&value))
    }

    fn read_only(&self) -> bool {
        self.info.read_only
    }

    fn getxattr(&self, path: &str, name: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let value = self.call(Request::Getxattr {
            path: path.to_string(),
            name: name.to_string(),
        })?;
        match value["value"].as_str() {
            Some(hex) => Ok(Some(crate::rpc::hex_decode(hex)?)),
            None => Ok(None),
        }
    }

    fn setxattr(&self, path: &str, name: &str, value: &[u8]) -> Result<(), VfsError> {
        self.call(Request::Setxattr {
            path: path.to_string(),
            name: name.to_string(),
            value: crate::rpc::hex_encode(value),
        })?;
        Ok(())
    }

    fn listxattr(&self, path: &str) -> Result<Vec<String>, VfsError> {
        let value = self.call(Request::Listxattr {
            path: path.to_string(),
        })?;
        Ok(value["names"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn capabilities(&self) -> Option<Capabilities> {
        Some(self.info.capabilities)
    }
}
