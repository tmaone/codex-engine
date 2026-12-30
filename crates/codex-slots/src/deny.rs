//! Deny sets as data (§14.4): `slot.deny.read` and `slot.deny.write` — never offered, and
//! every refusal says why.

use serde::{Deserialize, Serialize};

/// The effect of a slot: read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    /// A read slot (a source path).
    Read,
    /// A write slot (an install target, a delete root, a write candidate).
    Write,
}

/// A fill excluded by the deny sets, with the reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Excluded {
    /// The excluded value.
    pub value: String,
    /// Why it was excluded (names the deny set key).
    pub reason: String,
}

/// The deny sets (§14.4): `slot.deny.read` and `slot.deny.write`, stored as data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DenySet {
    /// Paths never offered for read slots.
    pub read: Vec<String>,
    /// Paths never offered for write slots (install targets, delete roots, write candidates).
    pub write: Vec<String>,
}

impl Default for DenySet {
    /// The default data: the system-owned locations of §14.4.
    fn default() -> Self {
        let system = vec![
            "/bin".to_string(),
            "/sbin".to_string(),
            "/usr/bin".to_string(),
            "/usr/sbin".to_string(),
            "/usr/lib".to_string(),
            "/etc".to_string(),
            "/System".to_string(),
            "/Library".to_string(),
        ];
        // Read additionally excludes credential-bearing locations (no value is ever offered).
        let mut read = system.clone();
        for secret in ["/etc/shadow", "/etc/sudoers", "/etc/ssh", "/private/var/db"] {
            if !read.iter().any(|entry| entry == secret) {
                read.push(secret.to_string());
            }
        }
        Self {
            read,
            write: system,
        }
    }
}

impl DenySet {
    /// The default deny set.
    pub fn default_set() -> Self {
        Self::default()
    }

    /// Normalise a path for comparison (trailing slash stripped, duplicate slashes collapsed).
    pub fn normalize(path: &str) -> String {
        let mut out = String::new();
        let mut last_slash = false;
        for ch in path.trim().chars() {
            if ch == '/' {
                if !last_slash {
                    out.push(ch);
                }
                last_slash = true;
            } else {
                out.push(ch);
                last_slash = false;
            }
        }
        if out.len() > 1 && out.ends_with('/') {
            out.pop();
        }
        out
    }

    /// Whether `path` is under (or equal to) the denied prefix `entry`.
    fn under(path: &str, entry: &str) -> bool {
        if entry == "/" {
            return true;
        }
        path == entry || path.starts_with(&format!("{entry}/"))
    }

    /// The list for an effect.
    pub fn list(&self, effect: Effect) -> &[String] {
        match effect {
            Effect::Read => &self.read,
            Effect::Write => &self.write,
        }
    }

    /// The deny-set key for an effect (`slot.deny.read` / `slot.deny.write`).
    pub fn key(effect: Effect) -> &'static str {
        match effect {
            Effect::Read => "slot.deny.read",
            Effect::Write => "slot.deny.write",
        }
    }

    /// Check a path against the deny set for `effect`: `Some(reason)` when denied.
    pub fn deny_reason(&self, path: &str, effect: Effect) -> Option<String> {
        let normalised = Self::normalize(path);
        for entry in self.list(effect) {
            if Self::under(&normalised, entry) {
                return Some(format!(
                    "`{path}` is under the deny set `{}` ({entry}): never offered as a {} fill",
                    Self::key(effect),
                    match effect {
                        Effect::Read => "read",
                        Effect::Write => "write",
                    }
                ));
            }
        }
        None
    }
}
