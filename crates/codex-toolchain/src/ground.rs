//! The grounding layer (§11.4, §11.5): probe → extract → assert, deterministic first; a
//! `tool.<bin>` card whose every field carries provenance, confidence and the source span the
//! value was sliced from. A model may propose a *range*; the text is sliced from the document and
//! never composed.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::model::on_path;

/// The provenance/confidence of one field (§11.4): `documented`, `verified`, `observed`, `inferred`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Read from a document (man page, curated seed).
    Documented,
    /// Confirmed by a probe test (a version run, a disposable-directory trial).
    Verified,
    /// Observed from a probe (`--help` output).
    Observed,
    /// Proposed (a model range, a guess) — never the sole basis for a destructive argv.
    Inferred,
}

impl Confidence {
    /// The name as written in JSON.
    pub fn name(self) -> &'static str {
        match self {
            Confidence::Documented => "documented",
            Confidence::Verified => "verified",
            Confidence::Observed => "observed",
            Confidence::Inferred => "inferred",
        }
    }

    /// Whether the field rests on a document or a probe test (not a proposal or observation only).
    pub fn is_grounded(self) -> bool {
        matches!(self, Confidence::Documented | Confidence::Verified)
    }
}

/// Where a field's value came from: the document and the byte span within it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    /// `man mlr`, `help mlr`, …
    pub document: String,
    /// Byte offset of the start of the slice.
    pub start: usize,
    /// Byte offset of the end of the slice.
    pub end: usize,
}

/// One card field: value, confidence and source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    /// The value.
    pub value: JsonValue,
    /// The confidence.
    pub confidence: Confidence,
    /// The source span when there is one.
    #[serde(default)]
    pub source: Option<SourceRef>,
}

impl Field {
    /// A documented field from `text[start..end]`.
    pub fn documented(value: JsonValue, source: Option<SourceRef>) -> Self {
        Self {
            value,
            confidence: Confidence::Documented,
            source,
        }
    }

    /// A field with an explicit confidence.
    pub fn new(value: JsonValue, confidence: Confidence, source: Option<SourceRef>) -> Self {
        Self {
            value,
            confidence,
            source,
        }
    }
}

/// One option/switch of a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionField {
    /// The canonical switch name (`--csv`).
    pub name: String,
    /// The short form (`-c`).
    #[serde(default)]
    pub short: Option<String>,
    /// The argument placeholder when the option takes a value (`ARG`, `N`).
    #[serde(default)]
    pub arg: Option<String>,
    /// The description text.
    pub description: String,
    /// The confidence (`documented` from the man page, `observed` from `--help`).
    pub confidence: Confidence,
    /// The source span.
    #[serde(default)]
    pub source: Option<SourceRef>,
}

/// A grounded `tool.<bin>` card (§11.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCard {
    /// The binary name.
    pub bin: String,
    /// The binary path.
    pub path: String,
    /// The version (verified by running `--version`).
    #[serde(default)]
    pub version: Option<Field>,
    /// The one-line summary (man NAME section).
    pub summary: Field,
    /// The synopsis line.
    #[serde(default)]
    pub synopsis: Option<Field>,
    /// The options/switches.
    #[serde(default)]
    pub options: Vec<OptionField>,
    /// The arguments (from the SYNOPSIS placeholders).
    #[serde(default)]
    pub args: Vec<Field>,
    /// The environment variables.
    #[serde(default)]
    pub env: Vec<Field>,
    /// The files the tool reads or writes.
    #[serde(default)]
    pub files: Vec<Field>,
    /// The exit codes.
    #[serde(default)]
    pub exit_codes: Vec<Field>,
    /// The examples.
    #[serde(default)]
    pub examples: Vec<Field>,
    /// The dry-run flag, when documented (observed `--help` flags are unverified).
    #[serde(default)]
    pub dry_run: Option<Field>,
    /// Whether a JSON output flag exists.
    #[serde(default)]
    pub supports_json: Option<Field>,
    /// The baseline the card was measured on (`bsd`, `gnu`, `busybox`).
    pub baseline: String,
    /// The content hash (cache key: path + mtime + version + help + man).
    pub content_hash: String,
    /// The binary's mtime at probe time.
    pub mtime: u64,
    /// The man page's mtime at probe time.
    #[serde(default)]
    pub man_mtime: Option<u64>,
}

impl ToolCard {
    /// Confidence of every field as a flat map (the per-field confidence view).
    pub fn confidence_map(&self) -> Vec<(String, &'static str)> {
        let mut out = Vec::new();
        out.push(("summary".to_string(), self.summary.confidence.name()));
        if let Some(version) = &self.version {
            out.push(("version".to_string(), version.confidence.name()));
        }
        if let Some(synopsis) = &self.synopsis {
            out.push(("synopsis".to_string(), synopsis.confidence.name()));
        }
        for option in &self.options {
            out.push((format!("options{}", option.name), option.confidence.name()));
        }
        if let Some(dry_run) = &self.dry_run {
            out.push(("dry_run".to_string(), dry_run.confidence.name()));
        }
        if let Some(json) = &self.supports_json {
            out.push(("supports_json".to_string(), json.confidence.name()));
        }
        out
    }

    /// Whether the dry-run flag is documented or verified (an observed help flag is `unverified`).
    pub fn dry_run_verified(&self) -> bool {
        self.dry_run
            .as_ref()
            .is_some_and(|field| field.confidence.is_grounded())
    }
}

/// What a probe collected from a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Probe {
    /// The binary name.
    pub bin: String,
    /// The binary path.
    pub path: String,
    /// `--version` output's first line.
    #[serde(default)]
    pub version: Option<String>,
    /// `--help` output.
    #[serde(default)]
    pub help: String,
    /// The man page text.
    #[serde(default)]
    pub man: Option<String>,
    /// The shell completions text, when present.
    #[serde(default)]
    pub completions: Option<String>,
    /// The tldr page, when present.
    #[serde(default)]
    pub tldr: Option<String>,
    /// The binary's mtime.
    pub mtime: u64,
    /// The man page's mtime.
    #[serde(default)]
    pub man_mtime: Option<u64>,
}

/// Resolve a tool on an explicit `PATH` (executable file check, no shell).
pub fn probe_on_path(tool: &str, path_var: &str) -> Option<PathBuf> {
    if tool.contains('/') {
        let candidate = PathBuf::from(tool);
        return is_executable(&candidate).then_some(candidate);
    }
    for dir in path_var.split(':').filter(|d| !d.is_empty()) {
        let candidate = Path::new(dir).join(tool);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Probe a fixture directory: `<bin>.version`, `<bin>.help`, `<bin>.man`, `<bin>.completions`,
/// `<bin>.tldr` — the deterministic probe without executing anything.
pub fn probe_from_dir(dir: &Path, bin: &str, path: &str) -> Probe {
    let read = |suffix: &str| -> Option<String> {
        std::fs::read_to_string(dir.join(format!("{bin}.{suffix}"))).ok()
    };
    let mtime = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let man_mtime = std::fs::metadata(dir.join(format!("{bin}.man")))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    Probe {
        bin: bin.to_string(),
        path: path.to_string(),
        version: read("version").map(|text| text.trim().to_string()),
        help: read("help").unwrap_or_default(),
        man: read("man"),
        completions: read("completions"),
        tldr: read("tldr"),
        mtime,
        man_mtime,
    }
}

/// Probe a live binary: `--version`, `--help`, and the man page through `man -P cat` (bounded,
/// never fatal; a missing man page is normal).
pub fn probe_live(bin: &str, path: &str) -> Probe {
    let mtime = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let version = run_text(path, &["--version"])
        .map(|text| text.lines().next().unwrap_or("").trim().to_string());
    let help = run_text(path, &["--help"])
        .or_else(|| run_text(path, &["-h"]))
        .unwrap_or_default();
    let man = run_text("man", &["-P", "cat", bin]);
    Probe {
        bin: bin.to_string(),
        path: path.to_string(),
        version,
        help,
        man,
        completions: None,
        tldr: None,
        mtime,
        man_mtime: None,
    }
}

fn run_text(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() && output.stdout.is_empty() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if stdout.trim().is_empty() {
        None
    } else {
        Some(stdout)
    }
}

/// One man-page section: its upper-case name, the plain body, and the body's byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The section name (`NAME`, `SYNOPSIS`, `OPTIONS`, …).
    pub name: String,
    /// The body (roff escapes cleaned).
    pub body: String,
    /// The byte offset of the body within the cleaned document.
    pub offset: usize,
}

/// Clean roff escapes into plain text (the cleaned text keeps a stable byte mapping).
fn clean_roff(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.peek() {
                Some('-') => {
                    chars.next();
                    out.push('-');
                }
                Some('f') => {
                    chars.next();
                    chars.next();
                }
                Some('(') => {
                    chars.next();
                    chars.next();
                    chars.next();
                }
                Some('&') => {
                    chars.next();
                }
                Some(' ') => {
                    chars.next();
                    out.push(' ');
                }
                _ => out.push(ch),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Split a man page into sections (roff `.SH` headings or markdown `#`/`##` headings).
pub fn sections(man: &str) -> Vec<Section> {
    let cleaned = clean_roff(man);
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<(String, usize, usize)> = None; // name, body_start, heading_start
    let mut offset = 0usize;
    for line in cleaned.split_inclusive('\n') {
        let trimmed = line.trim();
        let heading = if let Some(rest) = trimmed.strip_prefix(".SH") {
            Some(rest.trim().trim_matches('"').to_uppercase())
        } else if trimmed.starts_with('#') {
            Some(trimmed.trim_start_matches('#').trim().to_uppercase())
        } else {
            None
        };
        if let Some(name) = heading {
            if let Some((prev_name, start, _)) = current.take() {
                sections.push(Section {
                    name: prev_name,
                    body: cleaned[start..offset].trim().to_string(),
                    offset: start,
                });
            }
            let body_start = offset + line.len();
            current = Some((name, body_start, offset));
            offset += line.len();
            continue;
        }
        offset += line.len();
    }
    if let Some((name, start, _)) = current {
        sections.push(Section {
            name,
            body: cleaned[start..].trim().to_string(),
            offset: start,
        });
    }
    sections
}

fn find_section<'a>(sections: &'a [Section], names: &[&str]) -> Option<&'a Section> {
    sections.iter().find(|section| {
        names
            .iter()
            .any(|name| section.name == *name || section.name.starts_with(&format!("{name} ")))
    })
}

/// The byte span of `needle` inside `body` shifted by `offset`.
fn span(body: &str, body_offset: usize, needle: &str) -> Option<SourceRef> {
    let start = body.find(needle)?;
    Some(SourceRef {
        document: String::new(),
        start: body_offset + start,
        end: body_offset + start + needle.len(),
    })
}

fn with_document(mut source: Option<SourceRef>, document: &str) -> Option<SourceRef> {
    if let Some(reference) = source.as_mut() {
        reference.document = document.to_string();
    }
    source
}

/// One parsed option line: long name, short form, argument placeholder, description.
type ParsedOption = (Option<String>, Option<String>, Option<String>, String);

/// Parse one option line (`-c, --csv   description`, `  -n, --lines N  description`).
/// Strip a leading roff font/size macro (`.B`, `.BR`, `.BI`, `.RB`, `.RI`, `.I`, `.IR`, `.SM`,
/// `.SB`) and the quotes a tag line may carry.
fn strip_fonts(line: &str) -> String {
    let mut text = line.trim_start();
    for macro_name in [".BR", ".BI", ".RB", ".RI", ".IR", ".B", ".I", ".SM", ".SB"] {
        if let Some(rest) = text.strip_prefix(macro_name)
            && rest.starts_with([' ', '\t'])
        {
            text = rest.trim_start();
            break;
        }
    }
    text.trim().trim_matches('"').to_string()
}

/// One option display parsed from a man `.TP`/`.IP` paragraph: `(name, short, arg, description,
/// tag_offset_in_body)`.
type ManOption = (
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    usize,
);

/// Parse option displays out of man `OPTIONS` `.TP` / `.IP` paragraphs: the tag line (after its
/// font macro) is an option, the following lines the description, up to the next macro paragraph.
/// Returns `(name, short, arg, description, tag_offset_in_body)` per item.
fn parse_man_options(body: &str) -> Vec<ManOption> {
    let mut out = Vec::new();
    let lines: Vec<&str> = body.lines().collect();
    let mut i = 0usize;
    let mut offset = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        let macro_line = trimmed.starts_with(".TP") || trimmed.starts_with(".IP");
        if !macro_line {
            offset += line.len() + 1;
            i += 1;
            continue;
        }
        let is_ip = trimmed.starts_with(".IP");
        let rest_of_line = trimmed[3..].trim().to_string();
        offset += line.len() + 1;
        i += 1;
        let mut tag_parts: Vec<String> = Vec::new();
        let mut tag_offset = offset;
        if is_ip && !rest_of_line.is_empty() {
            // `.IP "\-\-foo" 4` — the tag is on the macro line itself
            tag_parts.push(strip_fonts(&rest_of_line));
            tag_offset = offset.saturating_sub(line.len() + 1);
        } else if i < lines.len() {
            let tag_line = lines[i];
            let cleaned = strip_fonts(tag_line);
            if !cleaned.is_empty() {
                tag_parts.push(cleaned);
            }
            tag_offset = offset;
            offset += tag_line.len() + 1;
            i += 1;
        }
        let mut description: Vec<String> = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim_start();
            if t.starts_with(".TP")
                || t.starts_with(".IP")
                || t.starts_with(".SH")
                || t.starts_with(".SS")
            {
                break;
            }
            let cleaned = strip_fonts(t);
            if !cleaned.trim().is_empty() {
                description.push(cleaned.trim().to_string());
            }
            offset += lines[i].len() + 1;
            i += 1;
        }
        let tag = tag_parts.join(" ");
        if let Some((name, short, arg, inline)) = parse_option_line(&tag) {
            let body_text = description.join(" ");
            let description = if inline.is_empty() {
                body_text
            } else if body_text.is_empty() {
                inline
            } else {
                format!("{inline} {body_text}")
            };
            out.push((name, short, arg, description, tag_offset));
        }
    }
    out
}

fn parse_option_line(line: &str) -> Option<ParsedOption> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('-') {
        return None;
    }
    // The flag part is the leading tokens; the description starts after two or more spaces.
    let split = trimmed
        .find("  ")
        .map(|index| (&trimmed[..index], trimmed[index..].trim()))
        .unwrap_or((trimmed, ""));
    let (flags, description) = split;
    let mut name: Option<String> = None;
    let mut short: Option<String> = None;
    let mut arg: Option<String> = None;
    for token in flags.split_whitespace() {
        let token = token.trim_end_matches(',');
        if let Some(long) = token.strip_prefix("--") {
            if let Some((flag, value)) = long.split_once('=') {
                name = Some(format!("--{flag}"));
                arg = Some(value.to_string());
            } else if name.is_none() {
                name = Some(format!("--{long}"));
            }
        } else if token.starts_with('-') && token.len() > 1 && short.is_none() {
            short = Some(token.to_string());
        } else if token
            .chars()
            .all(|c| c.is_ascii_uppercase() || c == '_' || c == '.')
        {
            arg = Some(token.to_string());
        }
    }
    if name.is_none() && short.is_none() {
        return None;
    }
    Some((name, short, arg, description.to_string()))
}

/// Extract the card from a probe (deterministic; no model). `baseline` is `bsd`, `gnu` or
/// `busybox` — the card records what it was measured on.
pub fn extract(probe: &Probe, baseline: &str) -> ToolCard {
    let man_doc = format!("man {}", probe.bin);
    let help_doc = format!("help {}", probe.bin);
    let man = probe.man.as_deref().unwrap_or("");
    let sections = sections(man);

    // summary from NAME; synopsis from SYNOPSIS
    let mut summary = Field::new(json!(""), Confidence::Inferred, None);
    if let Some(name_section) = find_section(&sections, &["NAME"]) {
        let body = &name_section.body;
        let (text, source) = match body.find(" - ") {
            Some(index) => {
                let value = body[index + 3..].trim().to_string();
                let source = span(body, name_section.offset, &body[index + 3..]).map(|mut s| {
                    s.start += body[index + 3..]
                        .find(|c: char| !c.is_whitespace())
                        .unwrap_or(0);
                    s
                });
                (value, source)
            }
            None => (body.lines().next().unwrap_or("").trim().to_string(), None),
        };
        if !text.is_empty() {
            summary = Field::documented(json!(text), with_document(source, &man_doc));
        }
    }

    let synopsis = find_section(&sections, &["SYNOPSIS"]).and_then(|section| {
        let line = section
            .body
            .lines()
            .find(|l| !l.trim().is_empty())?
            .trim()
            .to_string();
        let source = span(&section.body, section.offset, &line)
            .and_then(|s| with_document(Some(s), &man_doc));
        Some(Field::documented(json!(line), source))
    });

    // args from the synopsis placeholders (`mlr [options] [command] [files]`)
    let mut args: Vec<Field> = Vec::new();
    if let Some(synopsis) = find_section(&sections, &["SYNOPSIS"]) {
        for token in synopsis.body.split_whitespace() {
            let placeholder = token.trim_matches(|c| c == '[' || c == ']' || c == '.');
            if !placeholder.is_empty()
                && placeholder
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == '_' || c == '-' || c == '.')
                && placeholder.chars().any(|c| c.is_ascii_uppercase())
            {
                let source = span(&synopsis.body, synopsis.offset, token)
                    .and_then(|s| with_document(Some(s), &man_doc));
                args.push(Field::documented(
                    json!(placeholder.to_ascii_lowercase()),
                    source,
                ));
            }
        }
    }

    // options: man OPTIONS first (documented), then --help observations not already present
    let mut options: Vec<OptionField> = Vec::new();
    if let Some(section) = find_section(&sections, &["OPTIONS"]) {
        let mut line_offset = section.offset;
        for line in section.body.lines() {
            let len = line.len() + 1;
            if let Some((name, short, arg, description)) = parse_option_line(line) {
                let source = span(&section.body, section.offset, line.trim_start()).map(|mut s| {
                    s.start += len - line.trim_start().len() - 1;
                    s
                });
                let source = with_document(source, &man_doc);
                options.push(OptionField {
                    name: name.or_else(|| short.clone()).unwrap_or_default(),
                    short,
                    arg,
                    description,
                    confidence: Confidence::Documented,
                    source,
                });
            }
            line_offset += len;
        }
        let _ = line_offset;
    }
    // man `.TP`/`.IP` paragraphs: the item tag line names the option, the following lines the
    // description (T171: the common man macros, not only bare option lines)
    if let Some(section) = find_section(&sections, &["OPTIONS"]) {
        for (name, short, arg, description, tag_offset) in parse_man_options(&section.body) {
            let canonical = name.clone().or_else(|| short.clone()).unwrap_or_default();
            if canonical.is_empty() || options.iter().any(|o| o.name == canonical) {
                continue;
            }
            let source = Some(SourceRef {
                document: String::new(),
                start: section.offset + tag_offset,
                end: section.offset + tag_offset + canonical.len(),
            });
            let source = with_document(source, &man_doc);
            options.push(OptionField {
                name: canonical,
                short,
                arg,
                description,
                confidence: Confidence::Documented,
                source,
            });
        }
    }
    if !probe.help.is_empty() {
        for line in probe.help.lines() {
            if let Some((name, short, arg, description)) = parse_option_line(line) {
                let canonical = name.or_else(|| short.clone()).unwrap_or_default();
                if options.iter().any(|o| o.name == canonical) {
                    continue;
                }
                let source = span(&probe.help, 0, line.trim())
                    .and_then(|s| with_document(Some(s), &help_doc));
                options.push(OptionField {
                    name: canonical,
                    short,
                    arg,
                    description,
                    confidence: Confidence::Observed,
                    source,
                });
            }
        }
    }

    let mut env: Vec<Field> = Vec::new();
    if let Some(section) = find_section(&sections, &["ENVIRONMENT"]) {
        for line in section.body.lines().filter(|l| !l.trim().is_empty()) {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            let var = parts.next().unwrap_or("").trim();
            let description = parts.next().unwrap_or("").trim();
            let source = span(&section.body, section.offset, line.trim())
                .and_then(|s| with_document(Some(s), &man_doc));
            env.push(Field::documented(
                json!({"var": var, "description": description}),
                source,
            ));
        }
    }
    let mut files: Vec<Field> = Vec::new();
    if let Some(section) = find_section(&sections, &["FILES"]) {
        for line in section.body.lines().filter(|l| !l.trim().is_empty()) {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            let path = parts.next().unwrap_or("").trim();
            let description = parts.next().unwrap_or("").trim();
            let source = span(&section.body, section.offset, line.trim())
                .and_then(|s| with_document(Some(s), &man_doc));
            files.push(Field::documented(
                json!({"path": path, "description": description}),
                source,
            ));
        }
    }
    let mut exit_codes: Vec<Field> = Vec::new();
    if let Some(section) = find_section(&sections, &["EXIT STATUS", "RETURN VALUE"]) {
        for line in section.body.lines().filter(|l| !l.trim().is_empty()) {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            let code = parts.next().unwrap_or("").trim();
            if !code.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let description = parts.next().unwrap_or("").trim();
            let source = span(&section.body, section.offset, line.trim())
                .and_then(|s| with_document(Some(s), &man_doc));
            exit_codes.push(Field::documented(
                json!({"code": code.parse::<i64>().unwrap_or(0), "description": description}),
                source,
            ));
        }
    }
    let mut examples: Vec<Field> = Vec::new();
    if let Some(section) = find_section(&sections, &["EXAMPLES", "EXAMPLE"]) {
        for line in section.body.lines().filter(|l| !l.trim().is_empty()) {
            let source = span(&section.body, section.offset, line.trim())
                .and_then(|s| with_document(Some(s), &man_doc));
            examples.push(Field::documented(json!(line.trim()), source));
        }
    }
    if examples.is_empty()
        && let Some(tldr) = &probe.tldr
    {
        for line in tldr
            .lines()
            .filter(|l| l.trim().starts_with('-') || l.trim().starts_with("`"))
        {
            examples.push(Field::documented(
                json!(line.trim()),
                Some(SourceRef {
                    document: format!("tldr {}", probe.bin),
                    start: 0,
                    end: line.trim().len(),
                }),
            ));
        }
    }

    // dry-run and json flags: documented when the man page names them, observed from --help.
    let dry_run = options
        .iter()
        .find(|o| o.name.contains("dry-run") || o.short.as_deref() == Some("-n"))
        .map(|o| Field::new(json!(o.name), o.confidence, o.source.clone()));
    let supports_json = options
        .iter()
        .find(|o| o.name.contains("json"))
        .map(|o| Field::new(json!(true), o.confidence, o.source.clone()));

    let version = probe
        .version
        .as_ref()
        .filter(|text| !text.trim().is_empty())
        .map(|text| Field::new(json!(text.trim()), Confidence::Verified, None));

    let content_hash = content_hash(probe);

    ToolCard {
        bin: probe.bin.clone(),
        path: probe.path.clone(),
        version,
        summary,
        synopsis,
        options,
        args,
        env,
        files,
        exit_codes,
        examples,
        dry_run,
        supports_json,
        baseline: baseline.to_string(),
        content_hash,
        mtime: probe.mtime,
        man_mtime: probe.man_mtime,
    }
}

/// The cache key: blake3 of path + mtime + version + help + man (first 16 hex chars).
pub fn content_hash(probe: &Probe) -> String {
    let text = format!(
        "{}|{}|{}|{}|{}",
        probe.path,
        probe.mtime,
        probe.version.as_deref().unwrap_or(""),
        probe.help,
        probe.man.as_deref().unwrap_or("")
    );
    blake3::hash(text.as_bytes()).to_hex()[..16].to_string()
}

/// A model proposal: a field name and a byte range in a document (the text is sliced, never
/// composed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    /// The field the proposal is for (`summary`, `version`, `dry_run`, …).
    pub field: String,
    /// The document the range points into.
    pub document: String,
    /// The start byte.
    pub start: usize,
    /// The end byte.
    pub end: usize,
}

/// Slice a proposal's range out of the document. Ranges out of bounds, empty or on non-char
/// boundaries are rejected — a model cannot invent a value that is not in the text.
pub fn slice_proposal(document: &str, proposal: &Proposal) -> Option<Field> {
    if proposal.start >= proposal.end || proposal.end > document.len() {
        return None;
    }
    if !document.is_char_boundary(proposal.start) || !document.is_char_boundary(proposal.end) {
        return None;
    }
    let text = document[proposal.start..proposal.end].trim();
    if text.is_empty() {
        return None;
    }
    Some(Field::new(
        json!(text),
        Confidence::Inferred,
        Some(SourceRef {
            document: proposal.document.clone(),
            start: proposal.start,
            end: proposal.end,
        }),
    ))
}

/// The card cache: one JSON file per binary under `<state>/toolchain/cards`.
#[derive(Debug, Clone)]
pub struct CardStore {
    dir: PathBuf,
}

impl CardStore {
    /// A cache at `dir`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file of one card.
    pub fn path_for(&self, bin: &str) -> PathBuf {
        self.dir.join(format!("{bin}.json"))
    }

    /// Save a card.
    pub fn save(&self, card: &ToolCard) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|error| format!("cannot create {}: {error}", self.dir.display()))?;
        let text = serde_json::to_string_pretty(card).map_err(|error| error.to_string())?;
        std::fs::write(self.path_for(&card.bin), text)
            .map_err(|error| format!("cannot write card {}: {error}", card.bin))
    }

    /// Load one card.
    pub fn load(&self, bin: &str) -> Option<ToolCard> {
        std::fs::read_to_string(self.path_for(bin))
            .ok()
            .and_then(|text| serde_json::from_str::<ToolCard>(&text).ok())
    }

    /// Every card.
    pub fn list(&self) -> Vec<ToolCard> {
        let mut cards = Vec::new();
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return cards;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(card) = serde_json::from_str::<ToolCard>(&text)
            {
                cards.push(card);
            }
        }
        cards.sort_by(|a, b| a.bin.cmp(&b.bin));
        cards
    }

    /// Whether a stored card is still valid by its content hash: the reloaded card's
    /// `content_hash` equals `hash` and it names the same path (`T171`: the invalidated key is
    /// `content_hash` when present — a changed help/man fixture changes the hash even when the
    /// binary's mtime is unchanged).
    pub fn is_fresh_by_hash(&self, bin: &str, path: &str, hash: &str) -> bool {
        match self.load(bin) {
            Some(card) => card.content_hash == hash && card.path == path,
            None => false,
        }
    }

    /// Whether a stored card is still valid: the binary's mtime matches the card's.
    pub fn is_fresh(&self, bin: &str, path: &Path) -> bool {
        let Some(card) = self.load(bin) else {
            return false;
        };
        let mtime = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        card.mtime == mtime && card.path == path.to_string_lossy()
    }
}

/// The baseline the host names (`bsd` on macOS/FreeBSD, `gnu` on Linux, `busybox` on musl).
pub fn host_baseline() -> &'static str {
    match crate::id::Platform::host() {
        crate::id::Platform::Darwin | crate::id::Platform::Freebsd => "bsd",
        crate::id::Platform::LinuxMusl => "busybox",
        _ => "gnu",
    }
}

/// The probe-and-extract one-liner: probe a tool (from a fixture dir when given, else live), and
/// extract its card.
pub fn ground(bin: &str, path: &str, fixture_dir: Option<&Path>, baseline: &str) -> ToolCard {
    let probe = match fixture_dir {
        Some(dir) => probe_from_dir(dir, bin, path),
        None => probe_live(bin, path),
    };
    extract(&probe, baseline)
}

/// Ground and cache: reuse a fresh card, else probe, extract and save.
///
/// With a fixture directory the freshness check is the content hash of the fixture probe (path,
/// binary mtime, version, help, man — cheap, no process spawn): a changed `help`/`man` file
/// re-grounds even when the binary's mtime is unchanged, and an unchanged one serves the cache.
/// A live probe (no fixture) keeps the mtime+path check, since hashing would need the spawn the
/// cache exists to avoid.
pub fn ground_cached(
    cards: &CardStore,
    bin: &str,
    path: &str,
    fixture_dir: Option<&Path>,
    baseline: &str,
) -> ToolCard {
    if let Some(dir) = fixture_dir {
        let probe = probe_from_dir(dir, bin, path);
        let hash = content_hash(&probe);
        if cards.is_fresh_by_hash(bin, path, &hash)
            && let Some(card) = cards.load(bin)
        {
            return card;
        }
        let card = extract(&probe, baseline);
        let _ = cards.save(&card);
        return card;
    }
    if cards.is_fresh(bin, Path::new(path))
        && let Some(card) = cards.load(bin)
    {
        return card;
    }
    let card = ground(bin, path, None, baseline);
    let _ = cards.save(&card);
    card
}

/// The tools the first-start system probe looks for (PATH only — no spawn, no elevation, cheap).
pub const SYSTEM_PROBE_TOOLS: [&str; 16] = [
    "git", "curl", "rg", "jq", "brew", "nix", "python3", "node", "cargo", "docker", "podman",
    "tmux", "fish", "zsh", "bash", "less",
];

/// The first-start system probe result (`T171`): which well-known tools are on PATH.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProbe {
    /// The PATH snapshot the probe read.
    pub path: String,
    /// The tools found (sorted).
    pub found: Vec<String>,
    /// The tools not found (sorted).
    pub missing: Vec<String>,
    /// `found.len()`.
    pub count: usize,
}

/// Probe the system with PATH only: which of [`SYSTEM_PROBE_TOOLS`] resolve (no tool is run).
pub fn probe_system(path_var: &str) -> SystemProbe {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for tool in SYSTEM_PROBE_TOOLS {
        if probe_on_path(tool, path_var).is_some() {
            found.push(tool.to_string());
        } else {
            missing.push(tool.to_string());
        }
    }
    let count = found.len();
    SystemProbe {
        path: path_var.to_string(),
        found,
        missing,
        count,
    }
}

/// Whether a tool resolves on the PATH snapshot.
pub fn available_on(tool: &str, path_var: &str) -> bool {
    on_path(tool, path_var)
}
