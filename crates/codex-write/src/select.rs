//! The adapter registry: extension hint first (`.fish`, `.toml`, `.json`), then the shell / env
//! name hint (`~/.zshrc`, `~/.bashrc`, `environment`, `environment.d/*.conf` — the zsh, bash and
//! env adapters of T170), then `sniff` (a content signature must be `Strong` and unique), else
//! `E_UNSUPPORTED_FORMAT` naming the format and its read-only status.

use std::path::Path;
use std::sync::LazyLock;

use codex_formats::{
    Adapter, BashAdapter, Confidence, EnvAdapter, FishAdapter, JsonAdapter, TomlAdapter, ZshAdapter,
};
use codex_proto::{CodexError, ErrorCode};

use crate::error_hint;

static JSON: LazyLock<JsonAdapter> = LazyLock::new(JsonAdapter::new);
static TOML: LazyLock<TomlAdapter> = LazyLock::new(TomlAdapter::new);
static FISH: LazyLock<FishAdapter> = LazyLock::new(FishAdapter::new);
static ZSH: ZshAdapter = ZshAdapter;
static BASH: BashAdapter = BashAdapter;
static ENV: EnvAdapter = EnvAdapter;

/// All registered adapters in tie order: json, toml, fish, zsh, bash, env.
pub(crate) fn all() -> [&'static dyn Adapter; 6] {
    [&*JSON, &*TOML, &*FISH, &ZSH, &BASH, &ENV]
}

/// Pick the writable adapter for a target file.
///
/// The extension decides when it names an adapter (`.json`, `.toml`, `.fish`); otherwise the
/// content is sniffed and only a unique `Strong` signature is accepted — a `Weak` hit (e.g.
/// `NAME=1` looks a little like TOML) never picks an adapter, so `.env`, YAML, plist, CSV and
/// extension-less files stay read-only.
pub fn adapter_for(path: &Path, bytes: &[u8]) -> Result<&'static dyn Adapter, CodexError> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    match extension.as_deref() {
        Some("json") => return Ok(&*JSON),
        Some("toml") => return Ok(&*TOML),
        Some("fish") => return Ok(&*FISH),
        Some("nix") => return Err(unsupported(path, extension.as_deref())),
        _ => {}
    }
    // shell rc files and ENV surfaces have no distinctive extension: the file name decides
    if let Some(adapter) = codex_formats::adapter_for_path(path) {
        return Ok(adapter);
    }
    let mut strong: Vec<&'static dyn Adapter> = Vec::new();
    for adapter in all() {
        if adapter.sniff(bytes, None) == Confidence::Strong {
            strong.push(adapter);
        }
    }
    match strong.as_slice() {
        [adapter] => Ok(*adapter),
        _ => Err(unsupported(path, extension.as_deref())),
    }
}

/// The `E_UNSUPPORTED_FORMAT` error naming the format and its read-only status.
fn unsupported(path: &Path, extension: Option<&str>) -> CodexError {
    let label = format_label(extension);
    error_hint(
        ErrorCode::UnsupportedFormat,
        format!(
            "no writable adapter for `{}`: {label} is read-only in codex (M1 writes json, toml \
             and fish files); the file is not modified",
            path.display()
        ),
        "set --format json|toml|fish is not needed when the extension names the adapter; a format \
         without an adapter is read-only until its wave ships",
    )
}

/// The human name of a format from its extension.
fn format_label(extension: Option<&str>) -> String {
    match extension {
        Some("yaml" | "yml") => "YAML".to_string(),
        Some("plist") => "plist (binary or XML)".to_string(),
        Some("csv" | "tsv") => "CSV/TSV".to_string(),
        Some("env") => ".env (shell environment)".to_string(),
        Some("ini" | "conf" | "cfg") => "INI/conf".to_string(),
        Some("xml") => "XML".to_string(),
        Some("hcl" | "tf") => "HCL".to_string(),
        Some("nix") => "Nix expressions".to_string(),
        Some("lua") => "Lua".to_string(),
        Some(ext @ ("zsh" | "bash" | "sh")) => format!("`{ext}` shell (wave 2)"),
        Some(other) => format!("the `.{}` format", other.to_lowercase()),
        None => "an extension-less file".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_hint_wins() {
        assert_eq!(
            adapter_for(Path::new("/x/a.fish"), b"{}").unwrap().id(),
            "fish"
        );
        assert_eq!(
            adapter_for(Path::new("/x/a.toml"), b"{}").unwrap().id(),
            "toml"
        );
        assert_eq!(
            adapter_for(Path::new("/x/a.FISH"), b"{}").unwrap().id(),
            "fish"
        );
    }

    #[test]
    fn unknown_extension_needs_a_strong_content_signature() {
        // `.txt` is not an adapter extension; JSON's `{` is Strong, so it is picked.
        let adapter = adapter_for(Path::new("/x/a.txt"), b"{\"a\": 1}\n").unwrap();
        assert_eq!(adapter.id(), "json");
        // A `NAME=1` line is only Weak TOML: no pick, the `.env` stays read-only.
        let err = adapter_for(Path::new("/x/.env"), b"NAME=1\n")
            .err()
            .expect("expected an error");
        assert_eq!(err.code(), ErrorCode::UnsupportedFormat);
        assert!(err.to_payload().message.contains(".env"));
        let err = adapter_for(Path::new("/x/config.yaml"), b"a: 1\n")
            .err()
            .expect("expected an error");
        assert_eq!(err.code(), ErrorCode::UnsupportedFormat);
        assert!(err.to_payload().message.contains("YAML"));
        assert!(err.to_payload().message.contains("read-only"));
        let err = adapter_for(Path::new("/x/conf"), b"set -gx A 1\n")
            .err()
            .expect("expected an error");
        assert_eq!(err.code(), ErrorCode::UnsupportedFormat);
    }

    #[test]
    fn format_labels() {
        assert_eq!(format_label(Some("yml")), "YAML");
        assert_eq!(format_label(Some("plist")), "plist (binary or XML)");
        assert_eq!(format_label(Some("csv")), "CSV/TSV");
        assert_eq!(format_label(Some("env")), ".env (shell environment)");
        assert_eq!(format_label(Some("bz2")), "the `.bz2` format");
        assert_eq!(format_label(None), "an extension-less file");
    }
}
