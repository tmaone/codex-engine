//! `codex secret` — the `.codex/.secrets` encrypted vault CLI (ORD-150, T154).
//!
//! The vault lives at `~/.codex/.secrets` (dir 0700, file 0600). The DEK is unwrapped only for the
//! duration of a command (or, in the daemon, for its lifetime). Every human-facing extraction
//! (`get`, `list --reveal`, `export`) asks for the **password** unless `--via-daemon` is used while
//! the daemon is unlocked. `CODEX_SECRET_PASSWORD` is the documented ephemeral/CI fallback.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use codex_secrets::Unlocked;
use codex_secrets::export;
use codex_secrets::keychain;
use codex_secrets::vault::{self, Vault};
use serde_json::{Value as JsonValue, json};

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn home() -> Result<PathBuf, CodexError> {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| validation("cannot locate HOME"))
}

/// The vault path: `~/.codex/.secrets`.
pub(crate) fn vault_path() -> Result<PathBuf, CodexError> {
    Ok(vault::default_path(&home()?))
}

/// Prompt on the terminal with echo off; `None` when stdin is not a terminal.
pub(crate) fn prompt_password(prompt: &str) -> Option<String> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    let tty_in = std::fs::File::open("/dev/tty").ok()?;
    let _ = std::process::Command::new("stty")
        .arg("-echo")
        .stdin(tty_in.try_clone().ok()?)
        .status();
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let mut reader = std::io::BufReader::new(tty_in);
    let mut line = String::new();
    let read = reader.read_line(&mut line);
    if let Ok(tty) = std::fs::File::open("/dev/tty") {
        let _ = std::process::Command::new("stty")
            .arg("echo")
            .stdin(tty)
            .status();
    }
    eprintln!();
    read.ok()?;
    Some(line.trim_end_matches(['\n', '\r']).to_string())
}

/// One secret input: `CODEX_SECRET_PASSWORD` → terminal prompt → one stdin line.
fn secret_input(prompt: &str) -> Result<String, CodexError> {
    if let Some(password) = std::env::var("CODEX_SECRET_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return Ok(password);
    }
    if let Some(password) = prompt_password(prompt) {
        return Ok(password);
    }
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    let trimmed = line.trim_end_matches(['\n', '\r']).to_string();
    if trimmed.is_empty() {
        return Err(validation(
            "no input: set CODEX_SECRET_PASSWORD or run on a terminal",
        ));
    }
    Ok(trimmed)
}

/// A new password: the env fallback counts as confirmed (ephemeral/CI), a terminal asks twice.
fn new_password() -> Result<String, CodexError> {
    if let Some(password) = std::env::var("CODEX_SECRET_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return Ok(password);
    }
    let first = secret_input("New password: ")?;
    let second = secret_input("Confirm password: ")?;
    if first != second {
        return Err(validation("the passwords do not match"));
    }
    Ok(first)
}

fn open_vault() -> Result<Vault, CodexError> {
    let path = vault_path()?;
    Vault::open(&path).map_err(|error| validation(error.to_string()))
}

fn unlock(vault: &Vault, password: &str) -> Result<Unlocked, CodexError> {
    vault
        .unlock(password)
        .map_err(|error| validation(error.to_string()))
}

fn random_key() -> Result<[u8; 32], CodexError> {
    let bytes =
        codex_secrets::kdf::random_bytes(32).map_err(|error| validation(error.to_string()))?;
    bytes
        .try_into()
        .map_err(|_| validation("internal: random key length"))
}

fn entry_json(vault: &Vault, unlocked: &Unlocked, name: &str) -> Result<JsonValue, CodexError> {
    let value = vault
        .get(unlocked, name)
        .map_err(|error| validation(error.to_string()))?;
    let meta = vault
        .list()
        .into_iter()
        .find(|meta| meta.name == name)
        .ok_or_else(|| validation(format!("no secret named `{name}`")))?;
    Ok(json!({
        "name": meta.name,
        "value": value,
        "created_at": meta.created_at,
        "updated_at": meta.updated_at,
        "kind": meta.kind,
        "note": meta.note,
    }))
}

/// The value from the unlocked daemon (`--via-daemon`).
fn daemon_reveal(name: &str) -> Result<String, CodexError> {
    let reply =
        crate::daemon_cmd::socket_call(&json!({"op": "vault.get", "key": name}).to_string())
            .ok_or_else(|| {
                validation("the daemon is not running (start it with `codex daemon run`)")
            })?;
    if reply["ok"] == true {
        return Ok(reply["value"].as_str().unwrap_or("").to_string());
    }
    match reply["error"].as_str().unwrap_or("E_VAULT") {
        "E_VAULT_LOCKED" => Err(validation("vault locked — run `codex secret unlock`")),
        code => Err(validation(format!(
            "{code}: {}",
            reply["message"].as_str().unwrap_or("")
        ))),
    }
}

fn export_passphrase() -> Result<String, CodexError> {
    if let Some(value) = std::env::var("CODEX_SECRET_EXPORT_PASSPHRASE")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return Ok(value);
    }
    secret_input("Export passphrase: ")
}

/// Run `codex secret …`.
pub(crate) fn run_secret(cmd: codex_client::cli::SecretCommand) -> Result<String, CodexError> {
    use codex_client::cli::SecretCommand;
    match cmd {
        SecretCommand::Init { json } => {
            let path = vault_path()?;
            let password = new_password()?;
            let (vault, _unlocked, phrase) = Vault::init(&path, &password, now())
                .map_err(|error| validation(error.to_string()))?;
            let params = vault.kdf_params().clone();
            if json {
                Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "vault": vault.path().display().to_string(),
                        "version": codex_secrets::VAULT_VERSION,
                        "kdf": "argon2id",
                        "kdf_params": {"m": params.m, "t": params.t, "p": params.p},
                        "mnemonic": phrase,
                        "warning": "write the 12 recovery words down now; they are shown once",
                    }))
                    .unwrap_or_default()
                ))
            } else {
                Ok(format!(
                    "vault created at {}\n\nRecovery words (shown once — write them down and keep them offline):\n\n    {}\n\nAnyone with these words can recover the vault; anyone without them (and without the password) cannot.\n",
                    vault.path().display(),
                    phrase
                ))
            }
        }
        SecretCommand::Set {
            key,
            value,
            kind,
            note,
            json,
        } => {
            let mut vault = open_vault()?;
            let password = secret_input("Vault password: ")?;
            let unlocked = unlock(&vault, &password)?;
            let value = match value {
                Some(value) => value,
                None => match prompt_password(&format!("Value for {key}: ")) {
                    Some(value) => value,
                    None => secret_input("")?,
                },
            };
            vault
                .set(&unlocked, &key, &value, now())
                .map_err(|error| validation(error.to_string()))?;
            if kind.is_some() || note.is_some() {
                vault
                    .annotate(&key, kind.clone(), note.clone())
                    .map_err(|error| validation(error.to_string()))?;
            }
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.set.v1", "key": key, "ok": true})
                ))
            } else {
                Ok(format!("{key} stored\n"))
            }
        }
        SecretCommand::Get {
            key,
            json,
            via_daemon,
        } => {
            if via_daemon {
                let value = daemon_reveal(&key)?;
                if json {
                    return Ok(format!(
                        "{}\n",
                        json!({"schema": "codex.secret.get.v1", "key": key, "value": value, "via": "daemon"})
                    ));
                }
                return Ok(format!("{value}\n"));
            }
            let vault = open_vault()?;
            let password = secret_input("Vault password: ")?;
            let unlocked = unlock(&vault, &password)?;
            let entry = entry_json(&vault, &unlocked, &key)?;
            if json {
                Ok(format!("{entry}\n"))
            } else {
                Ok(format!("{}\n", entry["value"].as_str().unwrap_or("")))
            }
        }
        SecretCommand::List {
            json,
            reveal,
            via_daemon,
        } => {
            let vault = open_vault()?;
            let metas = vault.list();
            if reveal {
                let unlocked = if via_daemon {
                    None
                } else {
                    let password = secret_input("Vault password: ")?;
                    Some(unlock(&vault, &password)?)
                };
                let mut rows = Vec::new();
                for meta in &metas {
                    let value = match &unlocked {
                        Some(unlocked) => vault
                            .get(unlocked, &meta.name)
                            .map_err(|error| validation(error.to_string()))?,
                        None => daemon_reveal(&meta.name)?,
                    };
                    rows.push(json!({
                        "name": meta.name,
                        "value": value,
                        "created_at": meta.created_at,
                        "updated_at": meta.updated_at,
                        "kind": meta.kind,
                        "note": meta.note,
                    }));
                }
                if json {
                    return Ok(format!(
                        "{}\n",
                        serde_json::to_string_pretty(
                            &json!({"schema": "codex.secret.list.v1", "entries": rows})
                        )
                        .unwrap_or_default()
                    ));
                }
                let mut out = String::new();
                for row in rows {
                    out.push_str(&format!(
                        "{} = {}\n",
                        row["name"].as_str().unwrap_or(""),
                        row["value"].as_str().unwrap_or("")
                    ));
                }
                return Ok(out);
            }
            if json {
                let rows: Vec<JsonValue> = metas
                    .iter()
                    .map(|meta| {
                        json!({
                            "name": meta.name,
                            "value": null,
                            "redacted": true,
                            "created_at": meta.created_at,
                            "updated_at": meta.updated_at,
                            "kind": meta.kind,
                            "note": meta.note,
                            "ciphertext_bytes": meta.ciphertext_bytes,
                        })
                    })
                    .collect();
                Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&json!({
                        "schema": "codex.secret.list.v1",
                        "entries": rows,
                        "revealed": false,
                    }))
                    .unwrap_or_default()
                ))
            } else if metas.is_empty() {
                Ok("no secrets stored\n".to_string())
            } else {
                let mut out = String::new();
                for meta in metas {
                    let kind = meta
                        .kind
                        .map(|kind| format!("  kind: {kind}"))
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "{:<20} ●●●●●●●●  updated {}s{}  (--reveal to show)\n",
                        meta.name, meta.updated_at, kind
                    ));
                }
                Ok(out)
            }
        }
        SecretCommand::Rm { key } => {
            let mut vault = open_vault()?;
            let removed = vault
                .remove(&key)
                .map_err(|error| validation(error.to_string()))?;
            if removed {
                Ok(format!("{key} removed\n"))
            } else {
                Err(validation(format!("no secret named `{key}`")))
            }
        }
        SecretCommand::Recover { json } => {
            let mut vault = open_vault()?;
            let phrase = if let Some(phrase) = std::env::var("CODEX_SECRET_MNEMONIC")
                .ok()
                .filter(|value| !value.is_empty())
            {
                phrase
            } else if let Some(phrase) = prompt_password("Recovery words: ") {
                phrase
            } else {
                let mut line = String::new();
                let _ = std::io::stdin().lock().read_line(&mut line);
                line.trim_end_matches(['\n', '\r']).to_string()
            };
            let password = new_password()?;
            let unlocked = vault
                .recover(&phrase, &password)
                .map_err(|error| validation(error.to_string()))?;
            let entries = vault.list().len();
            let _ = unlocked;
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.recover.v1", "ok": true, "entries": entries})
                ))
            } else {
                Ok(format!(
                    "password reset from the recovery words; {entries} entries readable under the new password\n"
                ))
            }
        }
        SecretCommand::RotatePassword { json } => {
            let mut vault = open_vault()?;
            let current = secret_input("Current password: ")?;
            let unlocked = unlock(&vault, &current)?;
            let password = new_password()?;
            vault
                .rotate_password(&unlocked, &password, None)
                .map_err(|error| validation(error.to_string()))?;
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.rotate.v1", "ok": true, "auto_unlock": vault.has_auto_unlock()})
                ))
            } else {
                Ok(
                    "password rotated; the recovery and auto-unlock wraps are unchanged\n"
                        .to_string(),
                )
            }
        }
        SecretCommand::Unlock { remember } => {
            let mut vault = open_vault()?;
            let password = secret_input("Vault password: ")?;
            let unlocked = unlock(&vault, &password)?;
            if remember {
                let key = random_key()?;
                vault
                    .enable_auto_unlock(&unlocked, &key)
                    .map_err(|error| validation(error.to_string()))?;
                keychain::set(
                    keychain::VAULT_SERVICE,
                    keychain::VAULT_ACCOUNT,
                    &codex_secrets::kdf::b64(&key),
                )
                .map_err(|error| validation(error.to_string()))?;
                Ok("vault unlocked; the auto-unlock key is stored in the credential store (the daemon starts unlocked)\n".to_string())
            } else {
                Ok(
                    "vault unlocked (the daemon will ask or read CODEX_SECRET_PASSWORD at start)\n"
                        .to_string(),
                )
            }
        }
        SecretCommand::Forget { json } => {
            let mut vault = open_vault()?;
            let wrap_removed = vault
                .disable_auto_unlock()
                .map_err(|error| validation(error.to_string()))?;
            let item_removed = keychain::delete(keychain::VAULT_SERVICE, keychain::VAULT_ACCOUNT)
                .map_err(|error| validation(error.to_string()))?;
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.forget.v1", "wrap_removed": wrap_removed, "keychain_removed": item_removed})
                ))
            } else {
                Ok(format!(
                    "auto-unlock removed (wrap: {wrap_removed}, credential-store item: {item_removed})\n"
                ))
            }
        }
        SecretCommand::Export {
            format,
            output,
            json,
        } => {
            let vault = open_vault()?;
            let password = secret_input("Vault password: ")?;
            let unlocked = unlock(&vault, &password)?;
            let entries = vault.list().len();
            let written = match format.as_str() {
                "age" => {
                    let passphrase = export_passphrase()?;
                    let bytes = export::export_age(&unlocked, &vault, &passphrase)
                        .map_err(|error| validation(error.to_string()))?;
                    write_private(&output, &bytes)?;
                    "age"
                }
                "sops" => {
                    let passphrase = export_passphrase()?;
                    let yaml = export::export_sops(&unlocked, &vault, &passphrase)
                        .map_err(|error| validation(error.to_string()))?;
                    write_private(&output, yaml.as_bytes())?;
                    "sops"
                }
                "json" => {
                    eprintln!(
                        "warning: the `json` export is plaintext — controlled migration only"
                    );
                    let text = export::export_json(&unlocked, &vault)
                        .map_err(|error| validation(error.to_string()))?;
                    write_private(&output, text.as_bytes())?;
                    "json"
                }
                other => {
                    return Err(validation(format!(
                        "unknown export format `{other}` (age, sops, json)"
                    )));
                }
            };
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.export.v1", "format": written, "output": output.display().to_string(), "entries": entries})
                ))
            } else {
                Ok(format!(
                    "exported {entries} entries to {} ({written})\n",
                    output.display()
                ))
            }
        }
        SecretCommand::Import { format, file, json } => {
            let mut vault = open_vault()?;
            let password = secret_input("Vault password: ")?;
            let unlocked = unlock(&vault, &password)?;
            let bytes = std::fs::read(&file)
                .map_err(|error| validation(format!("{}: {error}", file.display())))?;
            let count = match format.as_str() {
                "age" => {
                    let passphrase = export_passphrase()?;
                    export::import_age(&mut vault, &unlocked, &bytes, &passphrase, now())
                        .map_err(|error| validation(error.to_string()))?
                }
                "sops" => {
                    let text = String::from_utf8(bytes)
                        .map_err(|_| validation("the SOPS file is not UTF-8"))?;
                    let passphrase = export_passphrase()?;
                    export::import_sops(&mut vault, &unlocked, &text, &passphrase, now())
                        .map_err(|error| validation(error.to_string()))?
                }
                "json" => {
                    let text = String::from_utf8(bytes)
                        .map_err(|_| validation("the JSON file is not UTF-8"))?;
                    export::import_json(&mut vault, &unlocked, &text, now())
                        .map_err(|error| validation(error.to_string()))?
                }
                other => {
                    return Err(validation(format!(
                        "unknown import format `{other}` (age, sops, json)"
                    )));
                }
            };
            if json {
                Ok(format!(
                    "{}\n",
                    json!({"schema": "codex.secret.import.v1", "format": format, "entries": count})
                ))
            } else {
                Ok(format!(
                    "imported {count} entries from {}\n",
                    file.display()
                ))
            }
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| validation(format!("{}: {error}", parent.display())))?;
    }
    std::fs::write(path, bytes)
        .map_err(|error| validation(format!("{}: {error}", path.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|error| validation(format!("chmod {}: {error}", path.display())))?;
    }
    Ok(())
}
