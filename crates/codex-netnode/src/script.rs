//! The dispatch script language (part B, §37.5): a small line-based program evaluated **on the
//! node that receives the `DISPATCH`** — its CPU, its namespace, its gate. Statements:
//!
//! * `get <path>` — read a path (`config.*`, `overlay.<key>`);
//! * `set <path> <value>` — write a config path (JSON value, else text);
//! * `append <path> <value>` — append to a list at a config path (for example `append fish.path /opt/bin`);
//! * `run <argv…>` — run an argv-allowlisted external command;
//! * `bundle <id> <entry>` — run a bundle's entry script that reached this node.
//!
//! `#` starts a comment; blank lines are ignored. The caller may carry an overlay: read-only values
//! it mounts into the remote evaluation namespace, read as `overlay.<key>` (never written).

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

/// One dispatch statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// Read a path.
    Get(String),
    /// Write a config path.
    Set {
        /// The path.
        path: String,
        /// The value text (JSON or plain text).
        value: String,
    },
    /// Append to a list at a config path.
    Append {
        /// The path.
        path: String,
        /// The value appended.
        value: String,
    },
    /// Run an argv-allowlisted command.
    Run(Vec<String>),
    /// Run a bundle's entry script.
    Bundle {
        /// The bundle id.
        id: String,
        /// The entry script inside the bundle.
        entry: String,
    },
}

/// The outcome of a dispatch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DispatchResult {
    /// The last `get` value (or null).
    pub value: JsonValue,
    /// One log line per statement.
    #[serde(default)]
    pub log: Vec<String>,
    /// The artifacts the script produced (`{path, value}` for every write).
    #[serde(default)]
    pub artifacts: Vec<JsonValue>,
    /// The overlay keys the caller mounted.
    #[serde(default)]
    pub overlay: Vec<String>,
    /// The error, when a statement failed (the §17.3 code and the message).
    #[serde(default)]
    pub error: Option<JsonValue>,
}

impl DispatchResult {
    /// A result with an error.
    pub fn failure(code: &str, message: &str, log: Vec<String>) -> Self {
        Self {
            value: JsonValue::Null,
            log,
            artifacts: Vec::new(),
            overlay: Vec::new(),
            error: Some(json!({"code": code, "message": message})),
        }
    }
}

/// Parse a script into statements.
pub fn parse(script: &str) -> Result<Vec<Stmt>, String> {
    let mut statements = Vec::new();
    for (index, line) in script.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (verb, rest) = match trimmed.split_once(char::is_whitespace) {
            Some((verb, rest)) => (verb, rest.trim()),
            None => (trimmed, ""),
        };
        let stmt = match verb {
            "get" => {
                if rest.is_empty() {
                    return Err(format!("line {}: `get` needs a path", index + 1));
                }
                Stmt::Get(rest.to_string())
            }
            "set" => {
                let (path, value) = rest
                    .split_once(char::is_whitespace)
                    .ok_or_else(|| format!("line {}: `set` needs a path and a value", index + 1))?;
                Stmt::Set {
                    path: path.to_string(),
                    value: value.trim().to_string(),
                }
            }
            "append" => {
                let (path, value) = rest.split_once(char::is_whitespace).ok_or_else(|| {
                    format!("line {}: `append` needs a path and a value", index + 1)
                })?;
                Stmt::Append {
                    path: path.to_string(),
                    value: value.trim().to_string(),
                }
            }
            "run" => {
                let argv: Vec<String> = rest.split_whitespace().map(str::to_string).collect();
                if argv.is_empty() {
                    return Err(format!("line {}: `run` needs an argv", index + 1));
                }
                Stmt::Run(argv)
            }
            "bundle" => {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() != 2 {
                    return Err(format!(
                        "line {}: `bundle` needs an id and an entry",
                        index + 1
                    ));
                }
                Stmt::Bundle {
                    id: parts[0].to_string(),
                    entry: parts[1].to_string(),
                }
            }
            other => return Err(format!("line {}: unknown statement `{other}`", index + 1)),
        };
        statements.push(stmt);
    }
    Ok(statements)
}

/// Parse a value text as JSON when it parses, else as a plain string.
pub fn parse_value(text: &str) -> JsonValue {
    serde_json::from_str(text).unwrap_or_else(|_| JsonValue::String(text.to_string()))
}

/// The overlay map carried by a dispatch (key → JSON value).
pub fn overlay_from(fields: &[(String, String)]) -> JsonValue {
    let mut map = serde_json::Map::new();
    for (key, value) in fields {
        map.insert(key.clone(), parse_value(value));
    }
    JsonValue::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_parse_into_statements() {
        let script = "# edit the remote fish PATH\nappend fish.path /opt/new/bin\nget fish.path\nrun echo hi\nbundle b1 run.sh\n";
        let statements = parse(script).expect("parse");
        assert_eq!(statements.len(), 4);
        assert_eq!(
            statements[0],
            Stmt::Append {
                path: "fish.path".to_string(),
                value: "/opt/new/bin".to_string()
            }
        );
        assert_eq!(statements[1], Stmt::Get("fish.path".to_string()));
        assert_eq!(
            statements[2],
            Stmt::Run(vec!["echo".to_string(), "hi".to_string()])
        );
        assert_eq!(
            statements[3],
            Stmt::Bundle {
                id: "b1".to_string(),
                entry: "run.sh".to_string()
            }
        );
        assert!(parse("bogus thing").is_err());
        assert!(parse("set onlypath").is_err());
        assert_eq!(parse_value("42"), serde_json::json!(42));
        assert_eq!(parse_value("hello"), serde_json::json!("hello"));
    }
}
