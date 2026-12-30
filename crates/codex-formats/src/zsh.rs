//! Zsh rc adapter (§7.3, SR-12 §1): the same parse / plan / resolve / validate contract as the
//! bash engine in [`crate::bash`], with zsh's own load order and sniff hints. The default shell
//! set is fish, zsh, bash and POSIX sh (SR-12 §1: `dash` is POSIX sh; csh/ksh/tcsh are out).

use serde_json::{Value as JsonValue, json};

pub use crate::bash::{
    LoadFile, ShellAnchor, ShellDocument, ShellSplice, bash_load_order, plan_alias, plan_remove,
    plan_set, resolve_range, validate,
};

/// The ZshAdapter facade: id `zsh`, zsh load order, zsh sniff.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZshAdapter;

impl ZshAdapter {
    /// The adapter's stable id.
    pub fn id(&self) -> &'static str {
        "zsh"
    }

    /// Whether bytes (and a path hint) look like a zsh rc file.
    pub fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> bool {
        if let Some(hint) = hint {
            let hint = hint.to_ascii_lowercase();
            if hint.ends_with(".zshrc")
                || hint.ends_with(".zshenv")
                || hint.ends_with(".zprofile")
                || hint.ends_with(".zlogin")
                || hint.ends_with(".zlogout")
            {
                return true;
            }
        }
        let text = String::from_utf8_lossy(bytes);
        text.contains("setopt ") || text.contains("autoload -Uz") || text.contains("zmodload")
    }

    /// Parse bytes into a shell document.
    pub fn parse(&self, bytes: &[u8]) -> Result<ShellDocument, String> {
        ShellDocument::parse(bytes)
    }

    /// Plan `NAME=value` (update in place or append).
    pub fn plan_set(
        &self,
        doc: &ShellDocument,
        name: &str,
        value: &str,
        export: bool,
    ) -> Result<ShellSplice, String> {
        plan_set(doc, name, value, export)
    }

    /// Plan `alias name='value'`.
    pub fn plan_alias(
        &self,
        doc: &ShellDocument,
        name: &str,
        value: &str,
    ) -> Result<ShellSplice, String> {
        plan_alias(doc, name, value)
    }

    /// Plan the removal of the statement defining `name`.
    pub fn plan_remove(&self, doc: &ShellDocument, name: &str) -> Result<ShellSplice, String> {
        plan_remove(doc, name)
    }

    /// Resolve an anchor to a byte range.
    pub fn resolve_range(
        &self,
        doc: &ShellDocument,
        anchor: &ShellAnchor,
    ) -> Option<(usize, usize)> {
        resolve_range(doc, anchor)
    }

    /// Validate a planned splice (W1 + W3 + hash).
    pub fn validate(&self, old: &[u8], new: &[u8], splice: &ShellSplice) -> Result<(), String> {
        validate(old, new, splice)
    }
}

/// The BashAdapter facade: id `bash`, bash load order, bash sniff.
#[derive(Debug, Clone, Copy, Default)]
pub struct BashAdapter;

impl BashAdapter {
    /// The adapter's stable id.
    pub fn id(&self) -> &'static str {
        "bash"
    }

    /// Whether bytes (and a path hint) look like a bash rc file.
    pub fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> bool {
        if let Some(hint) = hint {
            let hint = hint.to_ascii_lowercase();
            if hint.ends_with(".bashrc")
                || hint.ends_with(".bash_profile")
                || hint.ends_with(".bash_login")
                || hint.ends_with(".profile")
            {
                return true;
            }
        }
        if ZshAdapter.sniff(bytes, None) {
            return false;
        }
        let text = String::from_utf8_lossy(bytes);
        text.contains("shopt ") || text.contains("BASH_") || text.contains("complete -")
    }

    /// Parse bytes into a shell document.
    pub fn parse(&self, bytes: &[u8]) -> Result<ShellDocument, String> {
        ShellDocument::parse(bytes)
    }

    /// Plan `NAME=value` (update in place or append).
    pub fn plan_set(
        &self,
        doc: &ShellDocument,
        name: &str,
        value: &str,
        export: bool,
    ) -> Result<ShellSplice, String> {
        plan_set(doc, name, value, export)
    }

    /// Plan `alias name='value'`.
    pub fn plan_alias(
        &self,
        doc: &ShellDocument,
        name: &str,
        value: &str,
    ) -> Result<ShellSplice, String> {
        plan_alias(doc, name, value)
    }

    /// Plan the removal of the statement defining `name`.
    pub fn plan_remove(&self, doc: &ShellDocument, name: &str) -> Result<ShellSplice, String> {
        plan_remove(doc, name)
    }

    /// Resolve an anchor to a byte range.
    pub fn resolve_range(
        &self,
        doc: &ShellDocument,
        anchor: &ShellAnchor,
    ) -> Option<(usize, usize)> {
        resolve_range(doc, anchor)
    }

    /// Validate a planned splice (W1 + W3 + hash).
    pub fn validate(&self, old: &[u8], new: &[u8], splice: &ShellSplice) -> Result<(), String> {
        validate(old, new, splice)
    }
}

/// The zsh load order (SR-12 §1): `/etc/zsh/zshenv` → `~/.zshenv` → `/etc/zsh/zprofile` →
/// `~/.zprofile` → `/etc/zsh/zshrc` → `~/.zshrc` → `~/.zlogin` / `~/.zlogout`.
pub fn zsh_load_order(home: &str) -> Vec<LoadFile> {
    let file = |path: String, user: bool, login: bool, role: &str| LoadFile {
        path,
        user: Some(user),
        login,
        role: role.to_string(),
    };
    vec![
        file(
            "/etc/zsh/zshenv".to_string(),
            false,
            false,
            "first: system environment for every shell",
        ),
        file(
            format!("{home}/.zshenv"),
            true,
            false,
            "user environment for every shell",
        ),
        file(
            "/etc/zsh/zprofile".to_string(),
            false,
            true,
            "login: system profile",
        ),
        file(
            format!("{home}/.zprofile"),
            true,
            true,
            "login: user profile",
        ),
        file(
            "/etc/zsh/zshrc".to_string(),
            false,
            false,
            "system rc (interactive)",
        ),
        file(
            format!("{home}/.zshrc"),
            true,
            false,
            "user rc (interactive)",
        ),
        file(format!("{home}/.zlogin"), true, true, "login: user login"),
        file(format!("{home}/.zlogout"), true, true, "login: user logout"),
    ]
}

/// The default shell set (SR-12 §1): fish, zsh, bash and POSIX sh; `dash` is POSIX sh.
pub fn default_shells() -> Vec<JsonValue> {
    vec![
        json!({"name": "fish", "posix": false, "adapter": "fish", "role": "user shell (default in cod): fish"}),
        json!({"name": "zsh", "posix": true, "adapter": "zsh", "role": "macOS default login shell"}),
        json!({"name": "bash", "posix": true, "adapter": "bash", "role": "GNU default login shell"}),
        json!({"name": "sh", "posix": true, "adapter": "bash", "role": "POSIX sh (dash is POSIX sh, read-only)"}),
        json!({"name": "dash", "posix": true, "adapter": "bash", "role": "POSIX sh on Debian/Ubuntu"}),
    ]
}

/// The ENV config surfaces (SR-12 §1): read/write surfaces through the existing gateway.
pub fn env_config_surfaces(home: &str) -> Vec<JsonValue> {
    vec![
        json!({"path": "/etc/environment", "scope": "system", "format": "KEY=VALUE lines"}),
        json!({"path": "/etc/environment.d/*.conf", "scope": "system", "format": "KEY=VALUE lines"}),
        json!({"path": format!("{home}/.config/environment.d/*.conf"), "scope": "user", "format": "KEY=VALUE lines"}),
        json!({"path": "/etc/paths", "scope": "system", "format": "one path per line (macOS)"}),
        json!({"path": "/etc/paths.d/*", "scope": "system", "format": "one path per line (macOS)"}),
    ]
}

/// The bash load order, re-exported for the shell domain's config layers.
pub fn bash_files(home: &str) -> Vec<LoadFile> {
    bash_load_order(home)
}
