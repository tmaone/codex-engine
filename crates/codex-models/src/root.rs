//! The models root — one resolver for where model artefacts live (T206 / ORD-202; §30.3, D346
//! §6.3).
//!
//! Precedence: `CODEX_MODELS_DIR` > `CODEX_MODEL_DIR` (the embedder's historical alias) >
//! `[models] dir` in `config.toml` > the default. The default is `$CODEX_HOME/models`; until the
//! codex home lands (ORD-199) a set `CODEX_HOME` still wins and without it the state-dir default
//! stays (`<state root>/models`: `CODEX_STATE_DIR` → `$XDG_STATE_HOME/codex` →
//! `~/.local/state/codex`). Every reader resolves through [`resolve_root`].

use std::path::{Path, PathBuf};

/// Where the models root came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootSource {
    /// An environment variable: `CODEX_MODELS_DIR`, or `CODEX_MODEL_DIR` (the embedder alias).
    Env(&'static str),
    /// `[models] dir` in `config.toml`.
    Config,
    /// The built-in default.
    Default,
}

impl RootSource {
    /// The short label `models paths` prints: `env:CODEX_MODELS_DIR`, `config:models.dir`,
    /// `default`.
    pub fn label(&self) -> String {
        match self {
            RootSource::Env(name) => format!("env:{name}"),
            RootSource::Config => "config:models.dir".to_string(),
            RootSource::Default => "default".to_string(),
        }
    }

    /// The source kind alone (`env` | `config` | `default`).
    pub fn kind(&self) -> &'static str {
        match self {
            RootSource::Env(_) => "env",
            RootSource::Config => "config",
            RootSource::Default => "default",
        }
    }
}

/// The resolved models root with its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsRoot {
    /// The directory the models live in (or would).
    pub root: PathBuf,
    /// Where the value came from.
    pub source: RootSource,
    /// The default root (`$CODEX_HOME/models`, else `<state root>/models`).
    pub default_root: PathBuf,
    /// The `config.toml` that was consulted (whether or not it set the key).
    pub config_file: Option<PathBuf>,
    /// Whether the root directory exists.
    pub exists: bool,
}

fn env_of(lookup: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    lookup(name).filter(|value| !value.is_empty())
}

/// The state root: `CODEX_STATE_DIR` → `$XDG_STATE_HOME/codex` → `~/.local/state/codex`.
pub fn state_root(lookup: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(dir) = env_of(lookup, "CODEX_STATE_DIR") {
        return Some(PathBuf::from(dir));
    }
    if let Some(xdg) = env_of(lookup, "XDG_STATE_HOME") {
        return Some(PathBuf::from(xdg).join("codex"));
    }
    env_of(lookup, "HOME").map(|home| PathBuf::from(home).join(".local/state/codex"))
}

/// The codex home: `CODEX_HOME` → `~/.codex` (the ORD-199 direction; `None` without HOME).
pub fn codex_home(lookup: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(home) = env_of(lookup, "CODEX_HOME") {
        return Some(PathBuf::from(home));
    }
    env_of(lookup, "HOME").map(|home| PathBuf::from(home).join(".codex"))
}

/// The default models root: `$CODEX_HOME/models` when `CODEX_HOME` is set, else the state-dir
/// default `<state root>/models` (the pre-ORD-199 default stays until the codex home lands).
pub fn default_root(lookup: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    if let Some(home) = env_of(lookup, "CODEX_HOME") {
        return PathBuf::from(home).join("models");
    }
    state_root(lookup)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("models")
}

/// The config root: `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`.
pub fn config_root(lookup: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(root) = env_of(lookup, "CODEX_CONFIG_HOME") {
        return Some(PathBuf::from(root));
    }
    if let Some(xdg) = env_of(lookup, "XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("codex"));
    }
    env_of(lookup, "HOME").map(|home| PathBuf::from(home).join(".config").join("codex"))
}

/// The `config.toml` file the palette writes (`<config root>/config.toml`).
pub fn config_file(lookup: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_root(lookup).map(|root| root.join("config.toml"))
}

/// `[models] dir` from the config file, when the file sets it (an empty value is unset).
/// The palette stores the models settings in the `[models]` table of `config.toml`.
pub fn config_models_dir(lookup: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let file = config_file(lookup)?;
    config_models_dir_in(&file)
}

/// `[models] dir` from a specific config file.
pub fn config_models_dir_in(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let value: toml::Value = toml::from_str(&text).ok()?;
    let dir = value.get("models")?.get("dir")?.as_str()?.trim();
    if dir.is_empty() {
        return None;
    }
    Some(dir.to_string())
}

/// Expand a leading `~/` against the home directory (the config holds a path the user typed).
fn expand(value: &str, lookup: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    if let Some(rest) = value.strip_prefix("~/")
        && let Some(home) = env_of(lookup, "HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(value)
}

/// Resolve the models root from a name → value lookup (env + the config file on disk).
pub fn resolve_root(lookup: &dyn Fn(&str) -> Option<String>) -> ModelsRoot {
    let default_root = default_root(lookup);
    let config_file = config_file(lookup);
    let (root, source) = if let Some(dir) = env_of(lookup, "CODEX_MODELS_DIR") {
        (expand(&dir, lookup), RootSource::Env("CODEX_MODELS_DIR"))
    } else if let Some(dir) = env_of(lookup, "CODEX_MODEL_DIR") {
        (expand(&dir, lookup), RootSource::Env("CODEX_MODEL_DIR"))
    } else if let Some(dir) = config_models_dir(lookup) {
        (expand(&dir, lookup), RootSource::Config)
    } else {
        (default_root.clone(), RootSource::Default)
    };
    let exists = root.is_dir();
    ModelsRoot {
        root,
        source,
        default_root,
        config_file,
        exists,
    }
}

/// Resolve the models root from the process environment.
pub fn resolve_root_env() -> ModelsRoot {
    resolve_root(&|name| std::env::var(name).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'static {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        move |name| {
            owned
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn precedence_is_env_models_dir_then_alias_then_config_then_default() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config_root = tmp.path().join("cfg");
        std::fs::create_dir_all(&config_root).expect("mkdir");
        let config_path = config_root.join("config.toml");
        let from_config = tmp.path().join("from-config").to_string_lossy().to_string();
        std::fs::write(&config_path, format!("[models]\ndir = \"{from_config}\"\n"))
            .expect("write");
        let config_root_text = config_root.to_string_lossy().to_string();
        let state = tmp.path().join("state").to_string_lossy().to_string();
        let home = tmp.path().join("home").to_string_lossy().to_string();

        // config only
        let env = env_of(&[
            ("HOME", &home),
            ("CODEX_CONFIG_HOME", &config_root_text),
            ("CODEX_STATE_DIR", &state),
        ]);
        let root = resolve_root(&env);
        assert_eq!(root.root, PathBuf::from(&from_config));
        assert_eq!(root.source, RootSource::Config);
        assert_eq!(root.source.label(), "config:models.dir");

        // CODEX_MODEL_DIR (the alias) wins over the config
        let alias = tmp.path().join("alias").to_string_lossy().to_string();
        let env = env_of(&[
            ("HOME", &home),
            ("CODEX_CONFIG_HOME", &config_root_text),
            ("CODEX_STATE_DIR", &state),
            ("CODEX_MODEL_DIR", &alias),
        ]);
        let root = resolve_root(&env);
        assert_eq!(root.root, PathBuf::from(&alias));
        assert_eq!(root.source, RootSource::Env("CODEX_MODEL_DIR"));

        // CODEX_MODELS_DIR wins over the alias
        let canonical = tmp.path().join("canonical").to_string_lossy().to_string();
        let env = env_of(&[
            ("HOME", &home),
            ("CODEX_CONFIG_HOME", &config_root_text),
            ("CODEX_STATE_DIR", &state),
            ("CODEX_MODEL_DIR", &alias),
            ("CODEX_MODELS_DIR", &canonical),
        ]);
        let root = resolve_root(&env);
        assert_eq!(root.root, PathBuf::from(&canonical));
        assert_eq!(root.source, RootSource::Env("CODEX_MODELS_DIR"));

        // nothing set: the state-dir default stays
        let env = env_of(&[
            ("HOME", &home),
            ("CODEX_CONFIG_HOME", &config_root_text),
            ("CODEX_STATE_DIR", &state),
        ]);
        std::fs::write(&config_path, "[models]\n").expect("rewrite");
        let root = resolve_root(&env);
        assert_eq!(root.root, PathBuf::from(&state).join("models"));
        assert_eq!(root.source, RootSource::Default);

        // CODEX_HOME names the default root once set
        let codex_home = tmp.path().join("codex-home").to_string_lossy().to_string();
        let env = env_of(&[("HOME", &home), ("CODEX_HOME", &codex_home)]);
        let root = resolve_root(&env);
        assert_eq!(root.root, PathBuf::from(&codex_home).join("models"));
        assert_eq!(root.source, RootSource::Default);
    }

    #[test]
    fn a_tilde_in_the_config_expands_against_home() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config_root = tmp.path().join("cfg");
        std::fs::create_dir_all(&config_root).expect("mkdir");
        std::fs::write(
            config_root.join("config.toml"),
            "[models]\ndir = \"~/models\"\n",
        )
        .expect("write");
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).expect("home");
        let env = env_of(&[
            ("HOME", &home.to_string_lossy()),
            ("CODEX_CONFIG_HOME", &config_root.to_string_lossy()),
        ]);
        let root = resolve_root(&env);
        assert_eq!(root.root, home.join("models"));
    }

    #[test]
    fn the_root_exists_bit_follows_the_filesystem() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let present = tmp.path().join("present");
        std::fs::create_dir_all(&present).expect("mkdir");
        let env = env_of(&[
            ("CODEX_MODELS_DIR", &present.to_string_lossy()),
            ("HOME", &tmp.path().to_string_lossy()),
        ]);
        assert!(resolve_root(&env).exists);
        let missing = tmp.path().join("missing");
        let env = env_of(&[
            ("CODEX_MODELS_DIR", &missing.to_string_lossy()),
            ("HOME", &tmp.path().to_string_lossy()),
        ]);
        let root = resolve_root(&env);
        assert!(!root.exists);
        assert_eq!(root.root, missing);
    }
}
