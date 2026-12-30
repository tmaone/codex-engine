//! The reusable [`SecretScrubber`]: key-name, value-shape and denylist-path classification,
//! text scrubbing and `@secret` preview masking.

use std::path::Path;

use crate::patterns::{REDACTED, ValuePattern, value_patterns};

/// The fixed six-bullet preview for a `@secret` cell (§19.5: `sk-…` → `••••••`).
pub const MASK: &str = "••••••";

/// Result of [`SecretScrubber::scrub`]: the scrubbed text and whether anything matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrubOutcome {
    /// The text with every accepted match replaced by `<REDACTED:secret>`.
    pub text: String,
    /// Whether at least one secret shape matched.
    pub found: bool,
}

/// The single secret scrubber (§19.5, C87-5/C87-4, P8/P14).
///
/// Construct once (`new()`), share it (`Send + Sync`, no interior mutability), and pass every
/// index chunk, journal record, snapshot and audit line through it.
#[derive(Debug)]
pub struct SecretScrubber {
    patterns: Vec<ValuePattern>,
}

impl SecretScrubber {
    /// Build the scrubber: compile the value-shape pattern table once.
    pub fn new() -> Self {
        Self {
            patterns: value_patterns(),
        }
    }

    /// Replace every accepted secret-shape match in `text` with `<REDACTED:secret>`.
    ///
    /// Multiple matches (of one or several shapes) are all replaced; text with no match is
    /// returned unchanged with `found = false`; scrubbing is idempotent. Replacement is
    /// unicode-safe (matches come from the regex engine on UTF-8 boundaries).
    pub fn scrub(&self, text: &str) -> ScrubOutcome {
        let mut current: Option<String> = None;
        let mut found = false;
        for pattern in &self.patterns {
            let source = match current.as_deref() {
                Some(current) => current,
                None => text,
            };
            if let Some(next) = replace_matches(pattern, source) {
                found = true;
                current = Some(next);
            }
        }
        match current {
            Some(text) => ScrubOutcome { text, found },
            None => ScrubOutcome {
                text: text.to_string(),
                found: false,
            },
        }
    }

    /// Whether `text` contains any accepted secret shape (agrees with `scrub(text).found`).
    pub fn contains_secret(&self, text: &str) -> bool {
        self.patterns.iter().any(|pattern| {
            pattern
                .regex
                .find_iter(text)
                .any(|matched| pattern.accepts(matched.as_str()))
        })
    }

    /// Whether `value` itself (not a surrounding document) looks like a secret value shape.
    pub fn looks_like_secret_value(&self, value: &str) -> bool {
        self.contains_secret(value)
    }

    /// Classify a key name as secret-sensitive, case-insensitively, by camelCase/separator
    /// token: any token equal to `KEY`, `TOKEN`, `SECRET`, `CREDENTIALS`, `PASSWORD`, `PASSWD`
    /// or `AUTH`. This covers `*_KEY`, `*_TOKEN`, `*_SECRET`, `API_KEY`, `ACCESS_KEY`,
    /// `SECRET_KEY`, `PRIVATE_KEY`, `*_CREDENTIALS`, `PASSWORD`, `PASSWD`, `AUTH` and their
    /// camelCase forms (`apiKey`, `clientSecret`, `authToken`).
    pub fn is_secret_key(&self, key: &str) -> bool {
        key_tokens(key)
            .iter()
            .any(|token| is_secret_word(token.as_str()))
    }

    /// Mask the preview of a `@secret` cell: always exactly six bullets (`••••••`), never a
    /// prefix of the value — the preview is a card, not a reveal channel (§19.5).
    pub fn mask_preview(&self, value: &str) -> String {
        let _ = value;
        MASK.to_string()
    }

    /// Return the §19.5 denylist reason when `path` is a denylisted file, else `None`.
    ///
    /// The denylist covers `.netrc`, `.pgpass`, `*.pem`, `*.key`, `id_*`, `.aws/credentials`,
    /// `.docker/config.json`, `kubeconfig` and `*.kdbx`, matched by path component/name
    /// (ASCII case-insensitive). The reason is `"denylist: <pattern>"`.
    pub fn is_secret_path(&self, path: &Path) -> Option<&'static str> {
        let parts: Vec<String> = path
            .components()
            .filter_map(|component| match component {
                std::path::Component::Normal(part) => {
                    Some(part.to_string_lossy().to_ascii_lowercase())
                }
                _ => None,
            })
            .collect();
        if parts.is_empty() {
            return None;
        }
        // Multi-component rules first, so their reason wins over a generic file name.
        if parts
            .windows(2)
            .any(|pair| pair[0] == ".aws" && pair[1] == "credentials")
        {
            return Some("denylist: .aws/credentials");
        }
        if parts
            .windows(2)
            .any(|pair| pair[0] == ".docker" && pair[1] == "config.json")
        {
            return Some("denylist: .docker/config.json");
        }
        let name = parts.last()?;
        if name == ".netrc" {
            return Some("denylist: .netrc");
        }
        if name == ".pgpass" {
            return Some("denylist: .pgpass");
        }
        if name == "kubeconfig" {
            return Some("denylist: kubeconfig");
        }
        if name.starts_with("id_") {
            return Some("denylist: id_*");
        }
        if name.ends_with(".pem") {
            return Some("denylist: *.pem");
        }
        if name.ends_with(".key") {
            return Some("denylist: *.key");
        }
        if name.ends_with(".kdbx") {
            return Some("denylist: *.kdbx");
        }
        None
    }
}

impl Default for SecretScrubber {
    fn default() -> Self {
        Self::new()
    }
}

/// Replace every accepted match of one pattern; `None` when nothing matched.
fn replace_matches(pattern: &ValuePattern, text: &str) -> Option<String> {
    let mut out = String::new();
    let mut last = 0usize;
    let mut found = false;
    for matched in pattern.regex.find_iter(text) {
        if !pattern.accepts(matched.as_str()) {
            continue;
        }
        if !found {
            out.reserve(text.len());
        }
        out.push_str(&text[last..matched.start()]);
        out.push_str(REDACTED);
        last = matched.end();
        found = true;
    }
    if !found {
        return None;
    }
    out.push_str(&text[last..]);
    Some(out)
}

fn is_secret_word(token: &str) -> bool {
    matches!(
        token,
        "KEY" | "TOKEN" | "SECRET" | "CREDENTIALS" | "PASSWORD" | "PASSWD" | "AUTH"
    )
}

/// Split a key into uppercase alphanumeric tokens on separators, camelCase and acronym
/// boundaries: `apiKey` → `["API", "KEY"]`, `AWS_CREDENTIALS` → `["AWS", "CREDENTIALS"]`,
/// `SECRET_KEY_BASE` → `["SECRET", "KEY", "BASE"]`, `monkey` → `["MONKEY"]`.
fn key_tokens(key: &str) -> Vec<String> {
    let chars: Vec<char> = key.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    for (index, &ch) in chars.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            continue;
        }
        if ch.is_uppercase() && !current.is_empty() {
            let previous = chars[index - 1];
            let next = chars.get(index + 1).copied();
            let camel_boundary = previous.is_lowercase()
                || previous.is_ascii_digit()
                || (previous.is_uppercase() && next.is_some_and(|next| next.is_lowercase()));
            if camel_boundary {
                tokens.push(std::mem::take(&mut current));
            }
        }
        current.extend(ch.to_uppercase());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}
