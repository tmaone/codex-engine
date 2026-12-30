//! `codex elevated` handlers — list, check, exec, allow, deny, config (§19.7; M6; ORD-148).

use codex_elevated::{AllowlistEntry, ElevatedOp, ElevatedServer, load_config, save_config};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

fn validation_err(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn parse_op(op_json: &str) -> Result<ElevatedOp, CodexError> {
    serde_json::from_str(op_json)
        .map_err(|e| validation_err(format!("Invalid operation JSON: {e}")))
}

fn op_name(op: &ElevatedOp) -> &'static str {
    match op {
        ElevatedOp::WriteFile { .. } => "write_file",
        ElevatedOp::CreateDir { .. } => "create_dir",
        ElevatedOp::Systemctl { .. } => "systemctl",
        ElevatedOp::Launchctl { .. } => "launchctl",
        ElevatedOp::InstallPackage { .. } => "install_package",
        ElevatedOp::RemovePackage { .. } => "remove_package",
        ElevatedOp::Custom { .. } => "custom",
    }
}

/// Run the `codex elevated` subcommand.
pub(crate) async fn run_elevated(cmd: crate::cli::ElevatedCommand) -> Result<String, CodexError> {
    match cmd {
        crate::cli::ElevatedCommand::List => run_elevated_list().await,
        crate::cli::ElevatedCommand::Check { op } => run_elevated_check(&op).await,
        crate::cli::ElevatedCommand::Exec { op } => run_elevated_exec(&op).await,
        crate::cli::ElevatedCommand::Allow { op, description } => {
            run_elevated_allow(&op, &description).await
        }
        crate::cli::ElevatedCommand::Deny { op } => run_elevated_deny(&op).await,
        crate::cli::ElevatedCommand::Config => run_elevated_config().await,
    }
}

async fn run_elevated_list() -> Result<String, CodexError> {
    let config = load_config()?;
    let mut output = String::new();
    if config.allowlist.operations.is_empty() {
        output.push_str("No allowlisted operations.\n");
    } else {
        for entry in &config.allowlist.operations {
            output.push_str(&format!(
                "{} - {} ({})\n",
                op_name(&entry.op),
                entry.description,
                if entry.enabled { "enabled" } else { "disabled" }
            ));
        }
    }
    Ok(output)
}

async fn run_elevated_check(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let config = load_config()?;
    let output = if config.allowlist.is_allowed(&op) {
        "allowed".to_string()
    } else {
        "denied".to_string()
    };
    Ok(output)
}

async fn run_elevated_exec(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let config = load_config()?;
    let server = ElevatedServer::new(config);
    let result = server.execute(op).await?;
    let output = serde_json::to_string_pretty(&result).unwrap();
    Ok(output)
}

async fn run_elevated_allow(op_json: &str, description: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let mut config = load_config()?;
    config.allowlist.operations.push(AllowlistEntry {
        op,
        description: description.to_string(),
        enabled: true,
    });
    save_config(&config)?;
    let output = "Added to allowlist".to_string();
    Ok(output)
}

async fn run_elevated_deny(op_json: &str) -> Result<String, CodexError> {
    let op = parse_op(op_json)?;
    let mut config = load_config()?;
    config
        .allowlist
        .operations
        .retain(|entry| std::mem::discriminant(&entry.op) != std::mem::discriminant(&op));
    save_config(&config)?;
    let output = "Removed from allowlist".to_string();
    Ok(output)
}

async fn run_elevated_config() -> Result<String, CodexError> {
    let config = load_config()?;
    let output = toml::to_string_pretty(&config).unwrap();
    Ok(output)
}
