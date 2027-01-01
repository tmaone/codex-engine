//! Helpers of the `models` verb that edit the config file: `models.dir` in `<home>/config.toml`
//! (the same line edit the front's `config set models.dir` performs; T204).

use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

fn config_error(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

fn models_config_root() -> Result<PathBuf, CodexError> {
    codex_proto::home::config_root(&codex_proto::home::env_lookup)
        .map(|resolved| resolved.dir)
        .ok_or_else(|| config_error("cannot locate the codex config home: set HOME or CODEX_HOME"))
}

fn toml_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Set (or reset) `[models] dir` in the config file; returns the config path.
pub(super) fn set_models_dir(dir: Option<&str>) -> Result<PathBuf, CodexError> {
    let root = models_config_root()?;
    let path = root.join("config.toml");
    match dir {
        Some(dir) => {
            let literal = toml_string(dir);
            set_in_file(&path, Some("models"), "dir", &literal)?;
        }
        None => {
            reset_in_file(&path, Some("models"), "dir")?;
        }
    }
    Ok(path)
}

fn is_key_line(line: &str, key: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with(&format!("{key} =")) || trimmed.starts_with(&format!("{key}="))
}

fn set_in_file(
    path: &Path,
    table: Option<&str>,
    key: &str,
    literal: &str,
) -> Result<(), CodexError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| config_error(format!("{}: {error}", parent.display())))?;
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match table {
        Some(table_name) => {
            let header = format!("[{table_name}]");
            let Some(header_index) = lines.iter().position(|line| line.trim() == header) else {
                if !lines.is_empty() && !lines.last().is_some_and(|line| line.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(header);
                lines.push(format!("{key} = {literal}"));
                let content = format!("{}\n", lines.join("\n").trim_end());
                std::fs::write(path, content)
                    .map_err(|error| config_error(format!("{}: {error}", path.display())))?;
                return Ok(());
            };
            let end = lines
                .iter()
                .enumerate()
                .skip(header_index + 1)
                .find(|(_, line)| line.trim_start().starts_with('['))
                .map(|(index, _)| index)
                .unwrap_or(lines.len());
            if let Some(index) =
                (header_index + 1..end).find(|&index| is_key_line(&lines[index], key))
            {
                lines[index] = format!("{key} = {literal}");
            } else {
                let mut insert = end;
                while insert > header_index + 1 && lines[insert - 1].trim().is_empty() {
                    insert -= 1;
                }
                lines.insert(insert, format!("{key} = {literal}"));
            }
        }
        None => {
            let end = lines
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .unwrap_or(lines.len());
            if let Some(index) = (0..end).find(|&index| is_key_line(&lines[index], key)) {
                lines[index] = format!("{key} = {literal}");
            } else {
                let mut insert = end;
                while insert > 0 && lines[insert - 1].trim().is_empty() {
                    insert -= 1;
                }
                lines.insert(insert, format!("{key} = {literal}"));
            }
        }
    }
    let content = format!("{}\n", lines.join("\n").trim_end());
    std::fs::write(path, content)
        .map_err(|error| config_error(format!("{}: {error}", path.display())))?;
    Ok(())
}

fn reset_in_file(path: &Path, table: Option<&str>, key: &str) -> Result<bool, CodexError> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(false);
    };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let range = match table {
        Some(table_name) => {
            let header = format!("[{table_name}]");
            match lines.iter().position(|line| line.trim() == header) {
                Some(header_index) => {
                    let end = lines
                        .iter()
                        .enumerate()
                        .skip(header_index + 1)
                        .find(|(_, line)| line.trim_start().starts_with('['))
                        .map(|(index, _)| index)
                        .unwrap_or(lines.len());
                    header_index + 1..end
                }
                None => return Ok(false),
            }
        }
        None => {
            let end = lines
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .unwrap_or(lines.len());
            0..end
        }
    };
    let Some(index) = range
        .into_iter()
        .find(|&index| is_key_line(&lines[index], key))
    else {
        return Ok(false);
    };
    lines.remove(index);
    let content = format!("{}\n", lines.join("\n").trim_end());
    std::fs::write(path, content)
        .map_err(|error| config_error(format!("{}: {error}", path.display())))?;
    Ok(true)
}
