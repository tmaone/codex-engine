//! Content-before-name recognition (§13.3; M8.0-DoR D4; ORD-142).
//!
//! Order: **magic → UTI/OS → extension → unknown**. A disagreement (an extension saying `.png`,
//! magic saying JPEG) is reported under `disagree`, never silently resolved. Host probes
//! (`file --mime-type`, `mdls -name kMDItemContentType`, and `xdg-mime`/`gio` on Linux) sit
//! behind the [`Probe`] seam so tests inject fixtures; unknown stays `application/octet-stream`
//! plus the observed magic bytes.

use std::io::Read;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::seed::Seed;
use crate::types::MagicRule;

/// A second opinion that disagrees with the winning match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disagreement {
    /// Which leg disagreed (`extension`, `uti`, `os`, …).
    pub by: String,
    /// The MIME that leg proposed.
    pub mime: String,
}

/// The `type."<path>"` recognition result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recognition {
    /// Recognized MIME type (or `application/octet-stream` when unknown).
    pub mime: String,
    /// macOS UTI when the host probe supplied one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uti: Option<String>,
    /// Language from the merged record when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Confidence of the winning answer.
    pub confidence: f64,
    /// Which leg answered: `magic`, `uti`, `os`, `filename`, `extension` or `unknown`.
    pub by: String,
    /// Observed magic signature/label (or hex prefix when unknown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic: Option<String>,
    /// Other legs that disagreed with the winning answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disagree: Vec<Disagreement>,
}

/// Host probe seam: a magic MIME (`file --mime-type`), a macOS UTI (`mdls`), and a Linux OS
/// MIME (`xdg-mime`/`gio`). Fixtures inject values in tests; real hosts use [`HostProbe`].
pub trait Probe: std::fmt::Debug + Send + Sync {
    /// `file -b --mime-type` equivalent (magic bytes), `None` when silent.
    fn magic(&self, path: &Path) -> Option<String>;
    /// macOS `mdls -name kMDItemContentType -raw` UTI, `None` when absent.
    fn uti(&self, path: &Path) -> Option<String>;
    /// Linux `xdg-mime`/`gio` MIME, `None` when absent or on macOS.
    fn os_mime(&self, path: &Path) -> Option<String>;
}

/// Test/fixture probe with injected answers.
#[derive(Debug, Clone, Default)]
pub struct FixtureProbe {
    /// The `file --mime-type` answer.
    pub magic_mime: Option<String>,
    /// The UTI answer.
    pub uti: Option<String>,
    /// The Linux OS MIME answer.
    pub os_mime: Option<String>,
}

impl FixtureProbe {
    /// An empty (all-silent) probe.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the magic (`file --mime-type`) answer.
    pub fn with_magic(mut self, mime: impl Into<String>) -> Self {
        self.magic_mime = Some(mime.into());
        self
    }

    /// Set the UTI answer.
    pub fn with_uti(mut self, uti: impl Into<String>) -> Self {
        self.uti = Some(uti.into());
        self
    }

    /// Set the Linux OS MIME answer.
    pub fn with_os_mime(mut self, mime: impl Into<String>) -> Self {
        self.os_mime = Some(mime.into());
        self
    }
}

impl Probe for FixtureProbe {
    fn magic(&self, _path: &Path) -> Option<String> {
        self.magic_mime.clone()
    }

    fn uti(&self, _path: &Path) -> Option<String> {
        self.uti.clone()
    }

    fn os_mime(&self, _path: &Path) -> Option<String> {
        self.os_mime.clone()
    }
}

/// The real host probes: `file --mime-type`, `mdls` on macOS, `xdg-mime`/`gio` on Linux.
#[derive(Debug, Clone, Copy, Default)]
pub struct HostProbe;

fn run_trimmed(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() || text == "(null)" {
        None
    } else {
        Some(text)
    }
}

impl Probe for HostProbe {
    fn magic(&self, path: &Path) -> Option<String> {
        let path = path.to_string_lossy();
        let output = run_trimmed("/usr/bin/file", &["-b", "--mime-type", "--", &path])
            .or_else(|| run_trimmed("file", &["-b", "--mime-type", "--", &path]))?;
        let mime = output
            .split(';')
            .next()
            .unwrap_or(&output)
            .trim()
            .to_string();
        // `file` prints "cannot open ..." on stdout with success for missing paths; only a
        // token of type/subtype shape is a MIME answer.
        let valid = mime.contains('/')
            && !mime.contains(char::is_whitespace)
            && mime.chars().all(|ch| {
                ch.is_ascii_alphanumeric() || ch == '/' || ch == '.' || ch == '+' || ch == '-'
            });
        if mime.is_empty() || !valid {
            None
        } else {
            Some(mime)
        }
    }

    fn uti(&self, path: &Path) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            let path = path.to_string_lossy();
            let output = run_trimmed(
                "/usr/bin/mdls",
                &["-name", "kMDItemContentType", "-raw", "--", &path],
            )
            .or_else(|| {
                run_trimmed(
                    "mdls",
                    &["-name", "kMDItemContentType", "-raw", "--", &path],
                )
            })?;
            if output.starts_with('(') || output == "null" {
                None
            } else {
                Some(output)
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = path;
            None
        }
    }

    fn os_mime(&self, path: &Path) -> Option<String> {
        #[cfg(not(target_os = "macos"))]
        {
            let path = path.to_string_lossy();
            if let Some(mime) = run_trimmed("xdg-mime", &["query", "filetype", &path])
                && mime != "application/octet-stream"
            {
                return Some(mime);
            }
            let output = run_trimmed(
                "gio",
                &["info", "-a", "standard::content-type", "--", &path],
            )?;
            for line in output.lines() {
                if let Some((_, value)) = line.split_once("standard::content-type:") {
                    let mime = value.trim().to_string();
                    if !mime.is_empty() && mime != "application/octet-stream" {
                        return Some(mime);
                    }
                }
            }
            None
        }
        #[cfg(target_os = "macos")]
        {
            let _ = path;
            None
        }
    }
}

fn read_prefix(path: &Path) -> Vec<u8> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut bytes = vec![0u8; 4096];
    let mut used = 0usize;
    while used < bytes.len() {
        match file.read(&mut bytes[used..]) {
            Ok(0) => break,
            Ok(count) => used += count,
            Err(_) => break,
        }
    }
    bytes.truncate(used);
    bytes
}

fn decode_signature(rule: &MagicRule) -> Option<Vec<u8>> {
    if rule.encoding.eq_ignore_ascii_case("ascii") {
        return Some(rule.magic.as_bytes().to_vec());
    }
    let clean: String = rule
        .magic
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    if !clean.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    let bytes = clean.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let high = (bytes[index] as char).to_digit(16)?;
        let low = (bytes[index + 1] as char).to_digit(16)?;
        out.push(((high << 4) | low) as u8);
        index += 2;
    }
    Some(out)
}

fn match_magic<'a>(seed: &'a Seed, bytes: &[u8]) -> Option<&'a MagicRule> {
    let mut best: Option<(&'a MagicRule, usize)> = None;
    for rule in seed.magic_rules() {
        let Some(signature) = decode_signature(rule) else {
            continue;
        };
        if signature.is_empty() || rule.offset.saturating_add(signature.len()) > bytes.len() {
            continue;
        }
        if &bytes[rule.offset..rule.offset + signature.len()] != signature.as_slice() {
            continue;
        }
        if best.is_none_or(|(_, length)| signature.len() > length) {
            best = Some((rule, signature.len()));
        }
    }
    best.map(|(rule, _)| rule)
}

fn extension_for(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    if let Some((_, ext)) = name.rsplit_once('.')
        && !ext.is_empty()
    {
        return Some(ext.to_ascii_lowercase());
    }
    None
}

fn observed_magic(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some("none".to_string());
    }
    let take = bytes.len().min(8);
    let mut out = String::with_capacity(take * 2);
    for byte in &bytes[..take] {
        out.push_str(&format!("{byte:02x}"));
    }
    Some(out)
}

fn language_for(seed: &Seed, mime: &str) -> Option<String> {
    seed.record(mime).and_then(|record| record.language.clone())
}

fn disagreement(seed: &Seed, path: &Path, mime: &str) -> Vec<Disagreement> {
    let mut out = Vec::new();
    if let Some(ext) = extension_for(path)
        && let Some(candidate) = seed.candidates(&ext).first()
        && candidate.mime != mime
    {
        out.push(Disagreement {
            by: "extension".to_string(),
            mime: candidate.mime.clone(),
        });
    }
    out
}

/// Generic answers that must yield to a more specific filename rule (Dockerfile) on every
/// content leg (magic, UTI, Linux OS MIME).
fn is_generic(mime: &str) -> bool {
    matches!(mime, "text/plain" | "application/octet-stream")
}

fn generic_yields_to_filename(mime: &str, has_filename_rule: bool) -> bool {
    has_filename_rule && is_generic(mime)
}

/// Recognize a file path using content before name and the supplied probe seam.
pub fn recognize(seed: &Seed, path: &Path, probe: &dyn Probe) -> Recognition {
    let bytes = read_prefix(path);
    let uti = probe.uti(path);
    let filename_rule = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| seed.filename_rule(name));
    let seed_magic = match_magic(seed, &bytes);
    if let Some(rule) = seed_magic {
        let mime = rule.mime.clone();
        return Recognition {
            uti,
            language: language_for(seed, &mime),
            confidence: 0.99,
            by: "magic".to_string(),
            magic: Some(rule.magic.clone()),
            disagree: disagreement(seed, path, &mime),
            mime,
        };
    }
    if let Some(mime) = probe.magic(path)
        && !mime.is_empty()
        && mime != "application/octet-stream"
        && !generic_yields_to_filename(&mime, filename_rule.is_some())
    {
        let disagree = disagreement(seed, path, &mime);
        return Recognition {
            uti,
            language: language_for(seed, &mime),
            confidence: 0.9,
            by: "magic".to_string(),
            magic: Some(format!("file --mime-type: {mime}")),
            disagree,
            mime,
        };
    }
    if let Some(uti_value) = uti.as_deref()
        && let Some(mime) = seed.uti_mime(uti_value)
    {
        let mime = mime.to_string();
        if !generic_yields_to_filename(&mime, filename_rule.is_some()) {
            let disagree = disagreement(seed, path, &mime);
            return Recognition {
                uti,
                language: language_for(seed, &mime),
                confidence: 0.85,
                by: "uti".to_string(),
                magic: None,
                disagree,
                mime,
            };
        }
    }
    if let Some(mime) = probe.os_mime(path)
        && !mime.is_empty()
        && mime != "application/octet-stream"
        && !generic_yields_to_filename(&mime, filename_rule.is_some())
    {
        let disagree = disagreement(seed, path, &mime);
        return Recognition {
            uti,
            language: language_for(seed, &mime),
            confidence: 0.85,
            by: "os".to_string(),
            magic: None,
            disagree,
            mime,
        };
    }
    if let Some(rule) = filename_rule {
        return Recognition {
            uti,
            language: rule.language.clone(),
            confidence: rule.confidence,
            by: "filename".to_string(),
            magic: None,
            disagree: Vec::new(),
            mime: rule.mime.clone(),
        };
    }
    if let Some(ext) = extension_for(path)
        && let Some(candidate) = seed.candidates(&ext).first()
        && candidate.mime != "application/octet-stream"
    {
        return Recognition {
            uti,
            language: candidate.language.clone(),
            confidence: candidate.confidence,
            by: "extension".to_string(),
            magic: None,
            disagree: Vec::new(),
            mime: candidate.mime.clone(),
        };
    }
    Recognition {
        uti,
        language: None,
        confidence: 0.0,
        by: "unknown".to_string(),
        magic: observed_magic(&bytes),
        disagree: Vec::new(),
        mime: "application/octet-stream".to_string(),
    }
}
