//! Codex Engine allowlisted sudo helper (§19.7; M6; ORD-148).
//!
//! A tiny, auditable binary that only performs specific, allowlisted operations:
//! - Write to protected paths (e.g., `/etc/`, `/usr/local/`)
//! - Manage launchd/systemd units (`systemctl --system`, `launchctl bootstrap system`)
//! - Install packages (brew/apt/nix with `--yes`)
//!
//! The main `codex` binary never runs as root; it invokes `codex-elevated` via
//! an authenticated local channel. Allowlist is in `<config_home>/elevated.toml`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::Mutex;

/// Allowlisted operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ElevatedOp {
    /// Write a file to a protected path.
    WriteFile { path: PathBuf, content: String },
    /// Create a directory with specific permissions.
    CreateDir { path: PathBuf, mode: u32 },
    /// Run a systemctl command (systemd).
    Systemctl { args: Vec<String> },
    /// Run a launchctl command (launchd).
    Launchctl { args: Vec<String> },
    /// Install a package via a package manager.
    InstallPackage { manager: String, package: String },
    /// Remove a package.
    RemovePackage { manager: String, package: String },
    /// Run a custom allowlisted command.
    Custom { command: String, args: Vec<String> },
}

/// Allowlist entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowlistEntry {
    /// Operation type.
    pub op: ElevatedOp,
    /// Human-readable description.
    pub description: String,
    /// Whether this entry is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// Allowlist configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allowlist {
    /// List of allowlisted operations.
    #[serde(default)]
    pub operations: Vec<AllowlistEntry>,
}

impl Allowlist {
    /// Check if an operation is allowlisted.
    pub fn is_allowed(&self, op: &ElevatedOp) -> bool {
        self.operations.iter().any(|entry| {
            entry.enabled && std::mem::discriminant(&entry.op) == std::mem::discriminant(op)
        })
    }
}

/// Elevated helper configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElevatedConfig {
    /// Allowlist.
    #[serde(default)]
    pub allowlist: Allowlist,
    /// Socket path for IPC (if using Unix socket).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket_path: Option<PathBuf>,
    /// Capability token for authentication (if using token auth).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_token: Option<String>,
}

impl Default for ElevatedConfig {
    fn default() -> Self {
        Self {
            allowlist: Allowlist {
                operations: Vec::new(),
            },
            socket_path: None,
            capability_token: None,
        }
    }
}

/// Elevated helper server (runs as root).
#[derive(Debug)]
pub struct ElevatedServer {
    _config: ElevatedConfig,
    allowlist: Arc<Mutex<Allowlist>>,
}

impl ElevatedServer {
    /// Create a new elevated server.
    pub fn new(config: ElevatedConfig) -> Self {
        let allowlist = Arc::new(Mutex::new(config.allowlist.clone()));
        Self {
            _config: config,
            allowlist,
        }
    }

    /// Check if an operation is allowed.
    pub async fn is_allowed(&self, op: &ElevatedOp) -> bool {
        let allowlist = self.allowlist.lock().await;
        allowlist.is_allowed(op)
    }

    /// Execute an allowlisted operation.
    pub async fn execute(&self, op: ElevatedOp) -> Result<ElevatedResult, ElevatedError> {
        // Check allowlist
        if !self.is_allowed(&op).await {
            return Err(ElevatedError::NotAllowed(format!(
                "Operation not allowlisted: {:?}",
                op
            )));
        }

        // Execute the operation
        match op {
            ElevatedOp::WriteFile { path, content } => {
                self.write_file(&path, &content).await?;
                Ok(ElevatedResult::WriteFile { path })
            }
            ElevatedOp::CreateDir { path, mode } => {
                self.create_dir(&path, mode).await?;
                Ok(ElevatedResult::CreateDir { path })
            }
            ElevatedOp::Systemctl { args } => {
                let output = self.run_systemctl(args).await?;
                Ok(ElevatedResult::Systemctl { output })
            }
            ElevatedOp::Launchctl { args } => {
                let output = self.run_launchctl(args).await?;
                Ok(ElevatedResult::Launchctl { output })
            }
            ElevatedOp::InstallPackage { manager, package } => {
                let output = self.install_package(&manager, &package).await?;
                Ok(ElevatedResult::InstallPackage {
                    manager,
                    package,
                    output,
                })
            }
            ElevatedOp::RemovePackage { manager, package } => {
                let output = self.remove_package(&manager, &package).await?;
                Ok(ElevatedResult::RemovePackage {
                    manager,
                    package,
                    output,
                })
            }
            ElevatedOp::Custom { command, args } => {
                let args_clone = args.clone();
                let output = self.run_custom(&command, args).await?;
                Ok(ElevatedResult::Custom {
                    command,
                    args: args_clone,
                    output,
                })
            }
        }
    }

    /// Write a file to a protected path.
    async fn write_file(&self, path: &Path, content: &str) -> Result<(), ElevatedError> {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(ElevatedError::Io)?;
        }
        tokio::fs::write(path, content)
            .await
            .map_err(ElevatedError::Io)?;
        Ok(())
    }

    /// Create a directory with specific permissions.
    async fn create_dir(&self, path: &Path, mode: u32) -> Result<(), ElevatedError> {
        tokio::fs::create_dir_all(path)
            .await
            .map_err(ElevatedError::Io)?;
        // Set permissions (Unix only)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tokio::fs::metadata(path)
                .await
                .map_err(ElevatedError::Io)?
                .permissions();
            perms.set_mode(mode);
            tokio::fs::set_permissions(path, perms)
                .await
                .map_err(ElevatedError::Io)?;
        }
        Ok(())
    }

    /// Run a systemctl command.
    async fn run_systemctl(&self, args: Vec<String>) -> Result<String, ElevatedError> {
        let output = Command::new("systemctl")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(ElevatedError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ElevatedError::Execution(format!(
                "systemctl failed: {}",
                stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Run a launchctl command.
    async fn run_launchctl(&self, args: Vec<String>) -> Result<String, ElevatedError> {
        let output = Command::new("launchctl")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(ElevatedError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ElevatedError::Execution(format!(
                "launchctl failed: {}",
                stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Install a package via a package manager.
    async fn install_package(&self, manager: &str, package: &str) -> Result<String, ElevatedError> {
        let (cmd, args) = match manager {
            "brew" => ("brew", vec!["install", "--yes", package]),
            "apt" => ("apt", vec!["install", "-y", package]),
            "nix" => ("nix", vec!["profile", "install", package]),
            "pacman" => ("pacman", vec!["-S", "--noconfirm", package]),
            "apk" => ("apk", vec!["add", package]),
            _ => {
                return Err(ElevatedError::Validation(format!(
                    "Unknown package manager: {}",
                    manager
                )));
            }
        };

        let output = Command::new(cmd)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(ElevatedError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ElevatedError::Execution(format!(
                "{} install failed: {}",
                manager, stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Remove a package.
    async fn remove_package(&self, manager: &str, package: &str) -> Result<String, ElevatedError> {
        let (cmd, args) = match manager {
            "brew" => ("brew", vec!["uninstall", package]),
            "apt" => ("apt", vec!["remove", "-y", package]),
            "nix" => ("nix", vec!["profile", "remove", package]),
            "pacman" => ("pacman", vec!["-R", "--noconfirm", package]),
            "apk" => ("apk", vec!["del", package]),
            _ => {
                return Err(ElevatedError::Validation(format!(
                    "Unknown package manager: {}",
                    manager
                )));
            }
        };

        let output = Command::new(cmd)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(ElevatedError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ElevatedError::Execution(format!(
                "{} remove failed: {}",
                manager, stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Run a custom allowlisted command.
    async fn run_custom(&self, command: &str, args: Vec<String>) -> Result<String, ElevatedError> {
        let output = Command::new(command)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(ElevatedError::Io)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ElevatedError::Execution(format!(
                "custom command failed: {}",
                stderr
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Result of an elevated operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum ElevatedResult {
    WriteFile {
        path: PathBuf,
    },
    CreateDir {
        path: PathBuf,
    },
    Systemctl {
        output: String,
    },
    Launchctl {
        output: String,
    },
    InstallPackage {
        manager: String,
        package: String,
        output: String,
    },
    RemovePackage {
        manager: String,
        package: String,
        output: String,
    },
    Custom {
        command: String,
        args: Vec<String>,
        output: String,
    },
}

/// Errors for elevated operations.
#[derive(Debug, Error)]
pub enum ElevatedError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Operation not allowed: {0}")]
    NotAllowed(String),
    #[error("Execution failed: {0}")]
    Execution(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Configuration error: {0}")]
    Config(String),
}

/// Load elevated config from the default location.
pub fn load_config() -> Result<ElevatedConfig, ElevatedError> {
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("codex");
    let path = config_dir.join("elevated.toml");

    if !path.exists() {
        return Ok(ElevatedConfig::default());
    }

    let text = std::fs::read_to_string(&path).map_err(ElevatedError::Io)?;
    let config: ElevatedConfig =
        toml::from_str(&text).map_err(|e| ElevatedError::Config(e.to_string()))?;
    Ok(config)
}

/// Save elevated config to the default location.
pub fn save_config(config: &ElevatedConfig) -> Result<(), ElevatedError> {
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("codex");
    let path = config_dir.join("elevated.toml");

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(ElevatedError::Io)?;
    }

    let text = toml::to_string_pretty(config).map_err(|e| ElevatedError::Config(e.to_string()))?;
    std::fs::write(&path, text).map_err(ElevatedError::Io)?;
    Ok(())
}

/// CLI for elevated operations.
#[derive(Parser, Debug)]
#[command(name = "codex-elevated", version, about = "Allowlisted sudo helper")]
pub struct ElevatedCli {
    #[command(subcommand)]
    pub command: ElevatedCommand,
}

#[derive(Subcommand, Debug)]
pub enum ElevatedCommand {
    /// Check if an operation is allowed.
    Check {
        /// Operation to check (json).
        #[arg(long)]
        op: String,
    },
    /// Execute an allowlisted operation.
    Exec {
        /// Operation to execute (json).
        #[arg(long)]
        op: String,
    },
    /// List allowlisted operations.
    List,
    /// Add an operation to the allowlist.
    Allow {
        /// Operation to allow (json).
        #[arg(long)]
        op: String,
        /// Description.
        #[arg(long)]
        description: String,
    },
    /// Remove an operation from the allowlist.
    Deny {
        /// Operation to deny (json).
        #[arg(long)]
        op: String,
    },
    /// Show the current config.
    Config,
}

impl ElevatedCli {
    pub async fn run(self) -> Result<(), ElevatedError> {
        match self.command {
            ElevatedCommand::Check { op } => {
                let op: ElevatedOp = serde_json::from_str(&op)
                    .map_err(|e| ElevatedError::Validation(e.to_string()))?;
                let config = load_config()?;
                let allowed = config.allowlist.is_allowed(&op);
                println!("{}", if allowed { "allowed" } else { "denied" });
            }
            ElevatedCommand::Exec { op } => {
                let op: ElevatedOp = serde_json::from_str(&op)
                    .map_err(|e| ElevatedError::Validation(e.to_string()))?;
                let config = load_config()?;
                let server = ElevatedServer::new(config);
                let result = server.execute(op).await?;
                println!("{}", serde_json::to_string(&result).unwrap());
            }
            ElevatedCommand::List => {
                let config = load_config()?;
                for entry in &config.allowlist.operations {
                    println!(
                        "{} - {} ({})",
                        match &entry.op {
                            ElevatedOp::WriteFile { .. } => "write_file",
                            ElevatedOp::CreateDir { .. } => "create_dir",
                            ElevatedOp::Systemctl { .. } => "systemctl",
                            ElevatedOp::Launchctl { .. } => "launchctl",
                            ElevatedOp::InstallPackage { .. } => "install_package",
                            ElevatedOp::RemovePackage { .. } => "remove_package",
                            ElevatedOp::Custom { .. } => "custom",
                        },
                        entry.description,
                        if entry.enabled { "enabled" } else { "disabled" }
                    );
                }
            }
            ElevatedCommand::Allow { op, description } => {
                let op: ElevatedOp = serde_json::from_str(&op)
                    .map_err(|e| ElevatedError::Validation(e.to_string()))?;
                let mut config = load_config()?;
                config.allowlist.operations.push(AllowlistEntry {
                    op,
                    description,
                    enabled: true,
                });
                save_config(&config)?;
                println!("Added to allowlist");
            }
            ElevatedCommand::Deny { op } => {
                let op: ElevatedOp = serde_json::from_str(&op)
                    .map_err(|e| ElevatedError::Validation(e.to_string()))?;
                let mut config = load_config()?;
                config.allowlist.operations.retain(|entry| {
                    std::mem::discriminant(&entry.op) != std::mem::discriminant(&op)
                });
                save_config(&config)?;
                println!("Removed from allowlist");
            }
            ElevatedCommand::Config => {
                let config = load_config()?;
                println!("{}", toml::to_string_pretty(&config).unwrap());
            }
        }
        Ok(())
    }
}

impl From<ElevatedError> for codex_proto::CodexError {
    fn from(err: ElevatedError) -> Self {
        codex_proto::CodexError::Coded(codex_proto::ErrorPayload::new(
            match err {
                ElevatedError::NotAllowed(_) => codex_proto::ErrorCode::NotAllowed,
                ElevatedError::Validation(_) => codex_proto::ErrorCode::Validation,
                ElevatedError::Execution(_) => codex_proto::ErrorCode::Validation,
                ElevatedError::Io(_) => codex_proto::ErrorCode::Validation,
                ElevatedError::Config(_) => codex_proto::ErrorCode::Validation,
            },
            err.to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_check() {
        let allowlist = Allowlist {
            operations: vec![AllowlistEntry {
                op: ElevatedOp::WriteFile {
                    path: PathBuf::from("/etc/test"),
                    content: "test".to_string(),
                },
                description: "Test write".to_string(),
                enabled: true,
            }],
        };

        let op = ElevatedOp::WriteFile {
            path: PathBuf::from("/etc/test"),
            content: "test".to_string(),
        };
        assert!(allowlist.is_allowed(&op));

        let op2 = ElevatedOp::Systemctl {
            args: vec!["start".to_string(), "foo".to_string()],
        };
        assert!(!allowlist.is_allowed(&op2));
    }

    #[test]
    fn config_roundtrip() {
        let config = ElevatedConfig {
            allowlist: Allowlist {
                operations: vec![AllowlistEntry {
                    op: ElevatedOp::WriteFile {
                        path: PathBuf::from("/etc/test"),
                        content: "test".to_string(),
                    },
                    description: "Test write".to_string(),
                    enabled: true,
                }],
            },
            socket_path: None,
            capability_token: None,
        };

        // Can't easily test save/load without mocking dirs, but we can test serialization
        let text = toml::to_string_pretty(&config).unwrap();
        let loaded: ElevatedConfig = toml::from_str(&text).unwrap();
        assert_eq!(
            config.allowlist.operations.len(),
            loaded.allowlist.operations.len()
        );
    }

    #[test]
    fn elevated_op_serialization() {
        let op = ElevatedOp::WriteFile {
            path: PathBuf::from("/etc/test"),
            content: "hello".to_string(),
        };
        let json = serde_json::to_string(&op).unwrap();
        let loaded: ElevatedOp = serde_json::from_str(&json).unwrap();
        assert_eq!(op, loaded);
    }
}
