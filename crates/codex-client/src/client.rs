//! The engine RPC client: one newline-delimited JSON request/reply per call over the control
//! socket, preceded by the protocol handshake.
//!
//! The engine serves a connection in a loop but closes it after a short idle time (its read
//! timeout), so a client keeps its connection where the engine allows and opens a fresh one
//! (handshake included) when the previous has gone: [`Client::call`] retries once on a closed
//! connection.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::protocol::{
    ClientError, Hello, OP_HELLO, PROTOCOL_MAX, PROTOCOL_MIN, PROTOCOL_VERSION, hello_request,
};

/// The default read/write timeout of a control call.
pub const CALL_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug)]
struct Conn {
    writer: UnixStream,
    reader: BufReader<UnixStream>,
}

/// A connection to the engine's control socket, handshake done.
#[derive(Debug)]
pub struct Client {
    socket: PathBuf,
    timeout: Duration,
    hello: Option<Hello>,
    conn: Option<Conn>,
}

impl Client {
    /// Connect to the engine at `socket` and perform the protocol handshake.
    pub fn connect(socket: &Path) -> Result<Self, ClientError> {
        Self::connect_with_timeout(socket, CALL_TIMEOUT)
    }

    /// Connect with an explicit timeout for the handshake and the calls.
    pub fn connect_with_timeout(socket: &Path, timeout: Duration) -> Result<Self, ClientError> {
        let (conn, hello) = Self::open(socket, timeout)?;
        Ok(Self {
            socket: socket.to_path_buf(),
            timeout,
            hello: Some(hello),
            conn: Some(conn),
        })
    }

    /// The socket this client is connected to.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// The engine's hello answer (always present after `connect`).
    pub fn hello(&self) -> Option<&Hello> {
        self.hello.as_ref()
    }

    fn open(socket: &Path, timeout: Duration) -> Result<(Conn, Hello), ClientError> {
        let stream = UnixStream::connect(socket).map_err(|_| ClientError::Down {
            socket: socket.display().to_string(),
        })?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        let writer = stream.try_clone().map_err(|error| ClientError::Io {
            message: format!("cannot clone the daemon socket: {error}"),
        })?;
        let mut conn = Conn {
            writer,
            reader: BufReader::new(stream),
        };
        let hello = Self::handshake(&mut conn)?;
        Ok((conn, hello))
    }

    fn write_read(conn: &mut Conn, request: &Value) -> Result<Value, ClientError> {
        let mut line = request.to_string();
        line.push('\n');
        conn.writer
            .write_all(line.as_bytes())
            .and_then(|()| conn.writer.flush())
            .map_err(|error| ClientError::Io {
                message: format!("cannot write to the engine socket: {error}"),
            })?;
        let mut reply = String::new();
        match conn.reader.read_line(&mut reply) {
            Ok(0) => Err(ClientError::Io {
                message: "the engine closed the socket without a reply".to_string(),
            }),
            Ok(_) => serde_json::from_str(reply.trim()).map_err(|error| ClientError::Io {
                message: format!("the engine answered a line that is not JSON: {error}"),
            }),
            Err(error) => Err(ClientError::Io {
                message: format!("cannot read the engine's reply: {error}"),
            }),
        }
    }

    fn handshake(conn: &mut Conn) -> Result<Hello, ClientError> {
        let reply = Self::write_read(conn, &hello_request())?;
        let ok = reply.get("ok").and_then(Value::as_bool).unwrap_or(false);
        if ok {
            let protocol = reply.get("protocol").and_then(Value::as_u64).unwrap_or(0);
            let min = reply.get("min").and_then(Value::as_u64).unwrap_or(protocol);
            let max = reply.get("max").and_then(Value::as_u64).unwrap_or(protocol);
            if !(min <= PROTOCOL_VERSION && PROTOCOL_VERSION <= max) {
                return Err(ClientError::Protocol {
                    client: PROTOCOL_VERSION,
                    engine: Some(protocol),
                    min: Some(min),
                    max: Some(max),
                    detail: "the engine's supported range does not include this client's protocol"
                        .to_string(),
                });
            }
            return Ok(Hello {
                protocol,
                engine: reply
                    .get("engine")
                    .and_then(Value::as_str)
                    .unwrap_or("codexd")
                    .to_string(),
                min,
                max,
                version: reply
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
            });
        }
        let error = reply
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("E_VALIDATION");
        if error == "E_PROTOCOL_MISMATCH" {
            return Err(ClientError::Protocol {
                client: reply
                    .get("client")
                    .and_then(Value::as_u64)
                    .unwrap_or(PROTOCOL_VERSION),
                engine: reply.get("engine").and_then(Value::as_u64),
                min: reply.get("min").and_then(Value::as_u64),
                max: reply.get("max").and_then(Value::as_u64),
                detail: "the engine refused the handshake".to_string(),
            });
        }
        if error == "E_NOT_FOUND" {
            // an engine older than the handshake: it does not know the `hello` op
            return Err(ClientError::Protocol {
                client: PROTOCOL_VERSION,
                engine: None,
                min: Some(PROTOCOL_MIN),
                max: Some(PROTOCOL_MAX),
                detail: "the engine does not answer the protocol handshake (an engine older than protocol 1)"
                    .to_string(),
            });
        }
        Err(ClientError::Io {
            message: format!("the engine refused the handshake: {error}"),
        })
    }

    /// Send one request line and read the reply line on the current connection.
    fn send(&mut self, request: &Value) -> Result<Value, ClientError> {
        let mut last_error = None;
        for attempt in 0..2 {
            if self.conn.is_none() {
                let (conn, hello) = Self::open(&self.socket, self.timeout)?;
                self.hello = Some(hello);
                self.conn = Some(conn);
            }
            let Some(conn) = self.conn.as_mut() else {
                unreachable!("the connection was just ensured");
            };
            match Self::write_read(conn, request) {
                Ok(reply) => return Ok(reply),
                Err(error) => {
                    self.conn = None;
                    if attempt == 0 {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
            }
        }
        Err(last_error.unwrap_or(ClientError::Io {
            message: "the engine did not answer".to_string(),
        }))
    }

    /// One request/reply after the handshake. The reply is returned whole (its `ok` field says
    /// whether the op succeeded); transport and protocol failures are `Err`.
    pub fn call(&mut self, request: &Value) -> Result<Value, ClientError> {
        if request.get("op").and_then(Value::as_str) == Some(OP_HELLO) {
            return Err(ClientError::Io {
                message: "`hello` is sent by the handshake, not by call".to_string(),
            });
        }
        self.send(request)
    }

    /// Send a raw pre-encoded request line (kept for callers that already hold JSON text).
    pub fn call_line(&mut self, request: &str) -> Result<Value, ClientError> {
        let value: Value = serde_json::from_str(request).map_err(|error| ClientError::Io {
            message: format!("the request is not JSON: {error}"),
        })?;
        self.call(&value)
    }

    /// Liveness: the engine's pid.
    pub fn ping(&mut self) -> Result<u64, ClientError> {
        let reply = self.call(&serde_json::json!({"op": "ping"}))?;
        Ok(reply.get("pid").and_then(Value::as_u64).unwrap_or(0))
    }
}
