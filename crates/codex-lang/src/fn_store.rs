//! Graph-mounted functions (`fn.user.*`, T113; §8.13): registry loading, export to the config
//! tree, and the serialisable [`FnNode`] record.
//!
//! Decisions (recorded in ORD-113 RESULT):
//! * mount path storage is `Vec<String>` on `StmtKind::Fn::path`; a dotted definition never binds
//!   the first segment as an identifier;
//! * the doc-comment syntax is `#: <text>` on one or more lines directly above the `fn`; lines
//!   are joined with one space; an ordinary `#` comment or blank line stops the doc block;
//! * root resolution is `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`;
//!   [`fn_root`] returns `<config_home>/fn`;
//! * exported file bodies are the canonical writer form of the definition with `export`
//!   omitted (the file is the stored definition), prefixed by `#: <desc>` when a doc exists;
//! * a corrupt file is skipped with a [`FnDiagnostic`]; a duplicate mounted path is the last
//!   definition in sorted file-path order (source order within a file);
//! * the built-in roots [`RESERVED_ROOTS`] may never be mounted or written;
//! * the node id is `fn.user.<dotted path>`; `@source` is `<file>:<line>:<col>` of the `fn`
//!   keyword; the embedding text is `<name> — <desc> (params: <params>)` with each parameter
//!   `name: Type` (`Any` when unannotated) and `none` for an empty parameter list.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::ast::{Program, Stmt, StmtKind};
use crate::parse;
use crate::value::{EvalError, EvalErrorCode};
use crate::writer::write_canonical;

/// Roots of the built-in namespace that a mount may never write or overlay (§8.13). A mount
/// whose first path segment is one of these is refused with `E_VALIDATION` naming the root.
pub const RESERVED_ROOTS: &[&str] = &[
    "fs",
    "pkg",
    "config",
    "env",
    "shell",
    "proc",
    "net",
    "sys",
    "graph",
    "recall",
    "fn",
    "bin",
    "capability",
    "lang",
    "ctx",
];

/// The config-home root resolution: `CODEX_CONFIG_HOME`, else `$XDG_CONFIG_HOME/codex`, else
/// `~/.config/codex`. Returns `None` when none of the variables is set.
pub fn config_home_from_env() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("CODEX_CONFIG_HOME")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    if let Some(value) = std::env::var_os("XDG_CONFIG_HOME")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value).join("codex"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config").join("codex"))
}

/// The mounted-function tree under a config home: `<config_home>/fn`.
pub fn fn_root(config_home: &Path) -> PathBuf {
    config_home.join("fn")
}

/// The file holding one mounted path: `<config_home>/fn/<segments…>.codex`.
pub fn fn_file_path(config_home: &Path, path: &[String]) -> PathBuf {
    let mut out = fn_root(config_home);
    if path.is_empty() {
        return out.join("invalid.codex");
    }
    for segment in &path[..path.len() - 1] {
        out.push(segment);
    }
    let last = &path[path.len() - 1];
    out.push(format!("{last}.codex"));
    out
}

/// Return the reserved root matched by `path`'s first segment, if any.
pub fn reserved_root(path: &[String]) -> Option<&'static str> {
    let first = path.first()?;
    RESERVED_ROOTS
        .iter()
        .copied()
        .find(|root| *root == first.as_str())
}

fn validation(message: impl Into<String>) -> EvalError {
    EvalError::new(EvalErrorCode::Validation, message)
}

fn validate_path(path: &[String]) -> Result<(), EvalError> {
    if path.is_empty() || path.iter().any(|segment| segment.is_empty()) {
        return Err(validation("a mounted function path must not be empty"));
    }
    if path
        .iter()
        .any(|segment| segment.contains('/') || segment.contains('\\') || segment == "..")
    {
        return Err(validation(format!(
            "a mounted function path segment is not a safe file name: `{}`",
            path.join(".")
        )));
    }
    if path.first().is_some_and(|segment| segment == "fn") {
        return Err(validation(format!(
            "a function cannot be mounted inside the registry namespace: `{}`",
            path.join(".")
        )));
    }
    if let Some(root) = reserved_root(path) {
        return Err(validation(format!(
            "cannot mount under the reserved built-in root `{root}`: `{}`",
            path.join(".")
        )));
    }
    Ok(())
}

/// One typed parameter entry of `@switches`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FnSwitch {
    /// The parameter name.
    pub name: String,
    /// The type annotation, or `"Any"` when unannotated.
    #[serde(rename = "type")]
    pub ty: String,
    /// Whether the parameter has a default (default presence).
    pub default: bool,
}

/// The typed record produced by a mounted-function definition (`fn.user.*`, §8.13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FnNode {
    /// `fn.user.<dotted path>`.
    pub id: String,
    /// `@desc` from the `#:` doc comment, or `""`.
    #[serde(rename = "@desc")]
    pub desc: String,
    /// `@switches`: parameters with their type annotation (or `Any`) and default presence.
    #[serde(rename = "@switches")]
    pub switches: Vec<FnSwitch>,
    /// `@source`: `<file>:<line>:<col>` of the `fn` keyword.
    #[serde(rename = "@source")]
    pub source: String,
    /// `@kind`, always `"routine"`.
    #[serde(rename = "@kind")]
    pub kind: String,
    /// Embedding text for recall.
    pub embedding: String,
}

impl FnNode {
    /// The dotted mount name (the id without the `fn.user.` prefix).
    pub fn name(&self) -> &str {
        self.id.strip_prefix("fn.user.").unwrap_or(&self.id)
    }

    /// The `params` column text for the CLI table / embedding.
    pub fn params_text(&self) -> String {
        if self.switches.is_empty() {
            return "none".to_string();
        }
        self.switches
            .iter()
            .map(|switch| format!("{}: {}", switch.name, switch.ty))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn build_node(path: &[String], desc: &str, params: &[crate::ast::Param], source: String) -> FnNode {
    let dotted = path.join(".");
    let switches: Vec<FnSwitch> = params
        .iter()
        .map(|param| FnSwitch {
            name: param.name.clone(),
            ty: param
                .annotation
                .clone()
                .unwrap_or_else(|| "Any".to_string()),
            default: param.default.is_some(),
        })
        .collect();
    let params_text = if switches.is_empty() {
        "none".to_string()
    } else {
        switches
            .iter()
            .map(|switch| format!("{}: {}", switch.name, switch.ty))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let embedding = format!("{dotted} — {desc} (params: {params_text})");
    FnNode {
        id: format!("fn.user.{dotted}"),
        desc: desc.to_string(),
        switches,
        source,
        kind: "routine".to_string(),
        embedding,
    }
}

fn source_label(file: &Path, line: u32, col: u32) -> String {
    format!("{}:{line}:{col}", file.display())
}

fn create_dir_0700(dir: &Path) -> Result<(), EvalError> {
    if dir.as_os_str().is_empty() || dir.exists() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        create_dir_0700(parent)?;
    }
    match fs::create_dir(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => {
            return Err(validation(format!(
                "cannot create the function directory `{}`: {error}",
                dir.display()
            )));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn write_atomic_0600(target: &Path, contents: &str) -> Result<(), EvalError> {
    let Some(parent) = target.parent() else {
        return Err(validation(format!(
            "the function file `{}` has no parent directory",
            target.display()
        )));
    };
    create_dir_0700(parent)?;
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(
        ".{}.tmp.{}.{}",
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "fn".to_string()),
        std::process::id(),
        counter
    ));
    let write_result = (|| -> std::io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        }
        fs::rename(&tmp, target)?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(validation(format!(
            "cannot write the function file `{}`: {error}",
            target.display()
        )));
    }
    Ok(())
}

/// Export one `fn` definition to `<config_home>/fn/<path>.codex` with an atomic temp+rename.
/// Returns the node record; the `@source` span is the line/column of the `fn` keyword in the
/// written canonical file. The definition is validated (reserved roots, self-mounting) and
/// `export` is omitted from the stored canonical source.
pub fn export_def(config_home: &Path, stmt: &Stmt) -> Result<FnNode, EvalError> {
    let StmtKind::Fn { path, doc, .. } = &stmt.kind else {
        return Err(validation("only a `fn` definition can be exported"));
    };
    validate_path(path)?;
    let mut stored = stmt.clone();
    if let StmtKind::Fn { export, .. } = &mut stored.kind {
        *export = false;
    }
    let canonical = write_canonical(&Program {
        stmts: vec![stored],
        span: stmt.span,
    });
    let reparsed = parse(&canonical).map_err(|error| {
        validation(format!(
            "the canonical function source does not parse: {error}"
        ))
    })?;
    let Some(Stmt {
        kind:
            StmtKind::Fn {
                path: parsed_path,
                params: parsed_params,
                ..
            },
        span,
    }) = reparsed.stmts.first()
    else {
        return Err(validation(
            "the canonical function source did not contain a `fn` definition",
        ));
    };
    let file = fn_file_path(config_home, parsed_path);
    write_atomic_0600(&file, &canonical)?;
    Ok(build_node(
        parsed_path,
        doc.as_deref().unwrap_or(""),
        parsed_params,
        source_label(&file, span.line, span.col),
    ))
}

/// Export every `export fn` definition in `program` to `config_home`, in source order.
pub fn export_program(config_home: &Path, program: &Program) -> Result<Vec<FnNode>, EvalError> {
    let mut nodes = Vec::new();
    for stmt in &program.stmts {
        if let StmtKind::Fn { export: true, .. } = &stmt.kind {
            nodes.push(export_def(config_home, stmt)?);
        }
    }
    Ok(nodes)
}

/// A skipped-file diagnostic from [`FnRegistry::load`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnDiagnostic {
    /// The file that was skipped.
    pub file: PathBuf,
    /// Why it was skipped.
    pub message: String,
}

/// One loaded mounted function: its node, path and stored definition AST.
#[derive(Debug, Clone, PartialEq)]
pub struct FnEntry {
    /// The `fn.user.*` node record.
    pub node: FnNode,
    /// The mount path segments.
    pub path: Vec<String>,
    /// The parsed definition statement.
    pub stmt: Stmt,
}

/// The registry of mounted functions under a config home (`<config_home>/fn/**/*.codex`).
#[derive(Debug, Clone)]
pub struct FnRegistry {
    config_home: PathBuf,
    entries: BTreeMap<String, FnEntry>,
    diagnostics: Vec<FnDiagnostic>,
}

impl FnRegistry {
    /// An empty registry rooted at `config_home`.
    pub fn empty(config_home: &Path) -> Self {
        Self {
            config_home: config_home.to_path_buf(),
            entries: BTreeMap::new(),
            diagnostics: Vec::new(),
        }
    }

    /// Load every `*.codex` under `<config_home>/fn` in sorted file-path order. Corrupt files
    /// and reserved-root definitions are skipped with a diagnostic; duplicates keep the last
    /// definition in sorted order.
    pub fn load(config_home: &Path) -> Self {
        let mut registry = Self::empty(config_home);
        let root = fn_root(config_home);
        let mut files = Vec::new();
        collect_codex_files(&root, &mut files);
        files.sort();
        for file in files {
            let source = match fs::read_to_string(&file) {
                Ok(source) => source,
                Err(error) => {
                    registry.diagnostics.push(FnDiagnostic {
                        file,
                        message: format!("cannot read the file: {error}"),
                    });
                    continue;
                }
            };
            let program = match parse(&source) {
                Ok(program) => program,
                Err(error) => {
                    registry.diagnostics.push(FnDiagnostic {
                        file,
                        message: format!("{error}"),
                    });
                    continue;
                }
            };
            for stmt in &program.stmts {
                let StmtKind::Fn {
                    path, params, doc, ..
                } = &stmt.kind
                else {
                    continue;
                };
                if let Err(error) = validate_path(path) {
                    registry.diagnostics.push(FnDiagnostic {
                        file: file.clone(),
                        message: error.message,
                    });
                    continue;
                }
                let node = build_node(
                    path,
                    doc.as_deref().unwrap_or(""),
                    params,
                    source_label(&file, stmt.span.line, stmt.span.col),
                );
                registry.entries.insert(
                    path.join("."),
                    FnEntry {
                        node,
                        path: path.clone(),
                        stmt: stmt.clone(),
                    },
                );
            }
        }
        registry
    }

    /// The config home this registry was loaded from.
    pub fn config_home(&self) -> &Path {
        &self.config_home
    }

    /// The skipped-file diagnostics collected during load.
    pub fn diagnostics(&self) -> &[FnDiagnostic] {
        &self.diagnostics
    }

    /// Look up a mounted path.
    pub fn get(&self, path: &[String]) -> Option<&FnEntry> {
        self.entries.get(&path.join("."))
    }

    /// Iterate entries in sorted path order.
    pub fn entries(&self) -> impl Iterator<Item = &FnEntry> {
        self.entries.values()
    }

    /// The node records in sorted name order.
    pub fn nodes(&self) -> Vec<&FnNode> {
        self.entries.values().map(|entry| &entry.node).collect()
    }

    /// Number of mounted functions loaded.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn collect_codex_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_codex_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("codex") {
            out.push(path);
        }
    }
}
