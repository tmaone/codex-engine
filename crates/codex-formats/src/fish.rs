//! The fish adapter (`id = "fish"`): tree-sitter-fish parse, structural anchors, comment-preserving
//! plans, W1–W6 (§7.3 fish row, V38).
//!
//! # What the adapter edits
//!
//! One anchored region per plan; every other byte of the file is pinned by W3. The targets are
//! `root.<NAME>` (fish has no nested cells): a variable written by a `set` statement or a
//! `fish_add_path` line, a `function NAME … end` block, or an `abbr` declaration. A `List` value
//! targets a **variable**, a `String` value targets a **function or abbr block** (the new source
//! text of the block); the value's type decides which, so one name can be both.
//!
//! # Value view (the `Document`'s `DataValue`)
//!
//! A map of what the file sets, built from **global-scope** statements in source order: the
//! program's own statements and statements inside `if`/`else if`/`else`/`switch`/`case`/`while`/
//! `for`/`begin` blocks and the arms of `|`, `&&`, `||`, `and`, `or`, `not`, `!` and redirections.
//! A `set` inside a `function` body belongs to that function's text (the body is the function's
//! `String` value) and is not a file variable; a `set` inside a command substitution `( … )` is
//! not a file variable either. Statements inside a tree-sitter `ERROR` subtree are invisible.
//!
//! * `set [-flags] NAME value…` — the variable is a `List<String>` (one arg → a one-element list;
//!   no args → the empty list). Flags are parsed from the words before the name: combined short
//!   flags (`-gx`, `-Ux`, `-la`, …) and the long forms (`--global`, `--export`, `--universal`,
//!   `--local`, `--unexport`, `--function`, `--path`, `--unpath`). `-a`/`--append` appends to the
//!   list already in the map, `-p`/`--prepend` prepends, otherwise the writer replaces it. `-e`/
//!   `--erase` removes the variable from the map. `-q`/`--query` and `-n`/`--names` are not
//!   writers. Values are literal text (see below); a writer whose values contain a variable
//!   expansion, command substitution, glob or brace expansion — or a `set -e` — has an unknown
//!   value, so it removes the variable from the map.
//! * `fish_add_path …` — writes the variable named by `-P`/`--path` (default `PATH`):
//!   its literal path arguments are prepended (the fish_add_path default), or appended with
//!   `-a`/`--append`. Non-literal arguments remove the variable from the map. Other options
//!   (`-g`, `-U`, `-h`, `-m`, `-v`, `-n`, `-x`) are accepted and ignored.
//! * `function NAME … end` — the block's exact source text, header through `end`, as a `String`
//!   under `NAME`.
//! * `abbr` — the expansion (the second literal argument after the flags) as a `String` under
//!   the abbreviation name. `--erase` and non-literal forms are not definitions.
//!
//! Literal text: a bare word, an integer, a float, `~` (kept as the text `~`), a single-quoted
//! string (fish escapes `\'` and `\\`), a double-quoted string without `$` expansions or `( )`
//! substitutions (escape sequences decoded), a bare escape sequence, or a concatenation of
//! literals (`~/bin`, `a"b"c`). A glob (`*`), a brace expansion, a variable expansion and a
//! command substitution are not literal.
//!
//! # Writers, multiple writers (§24.3)
//!
//! Every writer of `NAME` in file order (a `set` statement or a `fish_add_path` line for that
//! variable) is collected; the **effective writer is the last one**. Earlier writers are
//! returned in `Warning::MultiWriter { others }` as `line L, col C` strings. A writer that is not
//! rewritable (non-literal values, or `set -e`) as the effective writer is refused with
//! `E_AMBIGUOUS` (candidate location + span); as an earlier writer it is only listed in `others`.
//! An append-style `set -a NAME $NAME …` line is non-literal and so is never silently rewritten.
//!
//! # Plans
//!
//! * **Variables, `Set` with a list**: the effective writer's argv is replaced by the rendered
//!   list — a `set` statement keeps its flags as written (`-gx` stays `-gx`, `-Ux` stays `-Ux`),
//!   a `fish_add_path` line keeps its options and has its literal path arguments replaced (the
//!   explicit `Set` rule for a literal-only `fish_add_path` line). A non-literal `fish_add_path`
//!   is `E_UNSUPPORTED` with the hint "fish_add_path is append-only; edit the set statement or
//!   use +=/-=".
//! * **Variables, `+=` / `-=` with a string word**: append/remove one word on the effective
//!   writer (a `set` argv or a `fish_add_path` argument list). A word already present on `+=` or
//!   absent on `-=` is `Warning::NoOp`, empty replacement. `-=` removes the first occurrence and
//!   keeps the original spacing between the surviving words.
//! * **Missing variable**: `Set` with a list (or `+=` with a word) appends one line
//!   `set -gx NAME <values>` at end of file — see [`creation_replacement`]: nothing before it
//!   when the file is empty or ends with a newline; otherwise the file's line ending is written
//!   first (and the line always ends with one); CRLF when the file uses CRLF. `-=` on a missing
//!   variable is a `Warning::NoOp`.
//! * **Function block, `Set` with a string**: the whole block's bytes are replaced by the string,
//!   which must parse clean and define a function of the same name, else `E_VALIDATION`.
//! * **Abbr, `Set` with a string**: the whole declaration statement's bytes are replaced by the
//!   string, which must parse clean as one `abbr` declaration of the same name, else
//!   `E_VALIDATION`. `+=`/`-=` on a function or abbr is `E_UNSUPPORTED`; creating a function or
//!   abbr that is not in the file is `E_NOT_FOUND` (M1).
//!
//! # Quoting (one function, [`render_word`])
//!
//! Bare when the text is non-empty and every character is `A-Z a-z 0-9 _ . / : @ % + , -`.
//! Otherwise single-quoted `'…'` with `\'` and `\\` escaped (fish's single-quote escapes);
//! otherwise — when the text contains a line break (in which case single quotes would be
//! ambiguous with the plan's own line structure) — double-quoted `"…"` with `\` `"` `$` escaped
//! and the line break written `\n` (or `\r`). Nothing written ever introduces `$` expansion or
//! `( )` substitution: a literal `$` is quoted (`'\$'` — single quotes keep it literal), and
//! `(`/`)`/`*` are outside the bare set so they are quoted too. An empty string is `''`.
//!
//! # Parse strictness (tolerant-outer — measured)
//!
//! Spike over the fish 4.10.0 source tree's `share/` (1391 files: 274 `functions`, 1103
//! `completions`, 14 others; the Homebrew keg on this host ships no `functions/`, so the tagged
//! source tarball is the corpus), `~/.config/fish` (5), `/opt/homebrew/etc/fish` (2) and
//! `/opt/homebrew/share/fish` (47): **1445 files, 1428 clean trees (98.8 %), 17 with
//! ERROR/MISSING (1.2 %)** — grammar 3.6.0 is older than fish 4.10 syntax (`^`, `8>&1`, `$()`
//! in places; a missing final newline is a MISSING `;`). A strict rule (any ERROR/MISSING →
//! parse error) would refuse 1 in 85 real files. So the rule is **tolerant-outer**: `parse`
//! accepts a valid UTF-8 file of at most the 4 MB cap whenever the grammar recovers at least
//! one statement (**1444 of the 1445 files above**; the one refusal is
//! `completions/hg.fish`, whose ERROR swallows every statement → `E_PARSE` with the first
//! error's `line:col` span). Statements under an `ERROR` subtree are not addressable; an edit
//! replaces only the anchored byte range (W3), and the planned/validated result must introduce
//! no ERROR/MISSING node overlapping the replacement (otherwise `E_VALIDATION` with its span,
//! W1).
//!
//! # `validate` (W1–W6)
//!
//! Shared [`crate::validate::validate_common`] (W5 BOM/UTF-8, W6 cap, W1 reparse, W3 splice
//! identity, W4 line endings with new lines allowed — fish creates lines; the ending must match
//! the file's) plus the fish W1 region rule above and the W2 type-strict read-back: a variable
//! anchor reads back as `List<String>`, a function block as its exact block text, an abbr as its
//! expansion with the block text equal to the replacement.
//!
//! # `sniff`
//!
//! Hint `.fish`/`fish` → `Weak`; content → `Weak` when a line starts with `set `, `function `,
//! `abbr `, `if `, or is `end`, or a shebang names fish; nothing from content is `Strong`
//! (a single line is never enough to claim a file). `capabilities()` is the §7.3 fish row:
//! writable, comment-preserving, block-granular, needs CST.

use std::path::PathBuf;

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, ErrorPayload, Span};
use tree_sitter::{Node as TsNode, Parser, Tree};

use crate::adapter::Adapter;
use crate::anchor::{Anchor, AnchorKind, PathStep, SelectorStep, parse_selector, path_steps};
use crate::bytes::{content_hash, has_bom, span_at, splice, validation_with_span};
use crate::caps::{Caps, Confidence};
use crate::document::{Cst, Document, IndexedMap, Node, NodeKind, validation};
use crate::op::Op;
use crate::patch::{ByteRange, Patch, Warning};
use crate::range::resolve_range;
use crate::validate::validate_common;
use crate::{Result, coded_payload, error, error_at};

thread_local! {
    /// Single-slot memo of the last fish parse, keyed by exact bytes: within one `plan_write`
    /// the old bytes are parsed by the gate and again by `validate`, the new bytes by `validate`
    /// and again by the gate; the second parse of identical bytes is a cache hit (measured:
    /// 4 → 2 tree-sitter parses per plan, ORD-109).
    static PARSE_CACHE: std::cell::RefCell<Option<(Vec<u8>, Document)>> =
        const { std::cell::RefCell::new(None) };
}

/// The fish adapter's parse cap (W6): the shared 4 MB default.
pub const FISH_PARSE_CAP: usize = crate::json::PARSE_CAP;

/// The fish adapter (§7.3 `id = "fish"`; §24.3 anchors; §24.4 W1–W6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FishAdapter {
    parse_cap: usize,
}

impl Default for FishAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl FishAdapter {
    /// The adapter with the default 4 MB parse cap ([`FISH_PARSE_CAP`]).
    pub fn new() -> Self {
        Self {
            parse_cap: FISH_PARSE_CAP,
        }
    }

    /// The adapter with a custom parse cap in bytes (W6).
    pub fn with_parse_cap(parse_cap: usize) -> Self {
        Self { parse_cap }
    }

    /// The parse cap in bytes (W6).
    pub fn parse_cap(&self) -> usize {
        self.parse_cap
    }
}

impl FishAdapter {
    /// The uncached fish parse: bytes to [`Document`] (see [`Adapter::parse`], which memoises the
    /// last parse).
    fn parse_uncached(&self, bytes: &[u8]) -> Result<Document> {
        let (text, base) = self.text_of(bytes)?;
        let analysis = std::sync::Arc::new(analyze(text)?);
        if analysis.has_error && analysis.statements == 0 {
            let tree = parse_tree(text)?;
            let node = first_error(tree.root_node()).unwrap_or(tree.root_node());
            let (line, col) = line_col_of(text, node.start_byte());
            return Err(crate::parse_error(
                format!("the file does not parse as fish (first error at line {line}, col {col})"),
                span_at(text, base, node.start_byte(), node.end_byte()),
            ));
        }
        let (index, cst) = value_view(text, &analysis)?;
        Ok(Document::indexed(
            PathBuf::new(),
            bytes.to_vec(),
            base,
            index,
            analysis,
            Cst { root: cst },
        ))
    }
}

impl Adapter for FishAdapter {
    fn id(&self) -> &str {
        "fish"
    }

    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence {
        let base = if has_bom(bytes) { 3 } else { 0 };
        let body = bytes.get(base..).unwrap_or(&[]);
        let hinted = hint.is_some_and(|h| {
            h.trim_start_matches('.').eq_ignore_ascii_case("fish")
                || h.to_ascii_lowercase().ends_with(".fish")
        });
        let looks = std::str::from_utf8(body).is_ok_and(looks_like_fish);
        if hinted || looks {
            Confidence::Weak
        } else {
            Confidence::No
        }
    }

    fn parse(&self, bytes: &[u8]) -> Result<Document> {
        // Single-slot memo of the last fish parse (see `PARSE_CACHE`): within one `plan_write`
        // the old bytes are parsed by the gate and again by `validate`, the new bytes by
        // `validate` and again by the gate; the second parse of identical bytes is a cache hit
        // instead of another tree-sitter pass (measured: 4 → 2 grammar parses per plan).
        PARSE_CACHE.with(|cache| {
            {
                let borrowed = cache.borrow();
                if let Some((cached_bytes, document)) = borrowed.as_ref()
                    && cached_bytes.as_slice() == bytes
                {
                    return Ok(document.clone());
                }
            }
            let document = self.parse_uncached(bytes)?;
            *cache.borrow_mut() = Some((bytes.to_vec(), document.clone()));
            Ok(document)
        })
    }

    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &DataValue) -> Result<Patch> {
        let steps = path_steps(target)?;
        let name = match steps.as_slice() {
            [] => {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "the document root `{target}` is not a `set` target: whole-file writes are \
                         out of scope in v1"
                    ),
                ));
            }
            [PathStep::Key(name)] => name.clone(),
            _ => {
                return Err(error(
                    ErrorCode::NotFound,
                    format!(
                        "fish has no nested cells: `{target}` (address a variable, function or \
                         abbreviation as `root.NAME`)"
                    ),
                ));
            }
        };
        let text = doc.text();
        let analysis = analysis_of(doc)?;
        let outcome = match op {
            Op::Set | Op::Rollback => plan_set(text, doc.bytes(), &analysis, &name, value)?,
            Op::SetAppend | Op::SetRemove => {
                plan_word_op(text, doc.bytes(), &analysis, &name, op, value)?
            }
        };
        let Outcome {
            anchor,
            replacement,
            warnings,
            expect,
        } = outcome;
        let range = resolve_range(doc, &anchor)?;
        let new_bytes = splice(doc.bytes(), range, &replacement)?;
        let base_hash = content_hash(doc.bytes());
        let result_hash = content_hash(&new_bytes);
        let new_doc = self.parse(&new_bytes).map_err(|e| {
            validation_with_span(
                format!(
                    "W1 reparse of the planned result failed: {}",
                    e.to_payload().message
                ),
                e.to_payload().span,
            )
        })?;
        check_no_region_error(&new_bytes, &replacement, range)?;
        check_planned(&new_doc, &expect, &anchor)?;
        Ok(Patch {
            file: doc.file.clone(),
            base_hash,
            anchor,
            replacement,
            warnings,
            result_hash,
        })
    }

    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()> {
        let parse = |bytes: &[u8]| self.parse(bytes);
        validate_common(&parse, self.parse_cap, old, new, patch, true, |_| Ok(()))?;
        // W1 region: the replacement may not introduce a parse error.
        let old_doc = self.parse(old)?;
        let range = resolve_range(&old_doc, &patch.anchor)?;
        check_no_region_error(new, &patch.replacement, range)?;
        // W2: type-strict read-back from the fish value view.
        let new_doc = self.parse(new)?;
        self.check_semantic(&new_doc, patch)
    }

    fn capabilities(&self) -> Caps {
        Caps {
            writable: true,
            comment_preserving: true,
            block_granular: true,
            needs_cst: true,
        }
    }
}

impl FishAdapter {
    /// UTF-8 text after a BOM (with the BOM length), refusing UTF-16 and bad UTF-8.
    fn text_of<'a>(&self, bytes: &'a [u8]) -> Result<(&'a str, usize)> {
        if bytes.len() > self.parse_cap {
            return Err(error(
                ErrorCode::TooLarge,
                format!(
                    "the file is {} bytes; the fish parse cap is {} bytes (W6)",
                    bytes.len(),
                    self.parse_cap
                ),
            ));
        }
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Err(error(
                ErrorCode::UnsupportedFormat,
                "a UTF-16 byte-order mark: fish files are UTF-8; the file is refused, not \
                 transcoded (E_UNSUPPORTED_FORMAT)",
            ));
        }
        let base = if has_bom(bytes) { 3 } else { 0 };
        let body = bytes.get(base..).unwrap_or(&[]);
        match std::str::from_utf8(body) {
            Ok(text) => Ok((text, base)),
            Err(err) => {
                let at = err.valid_up_to();
                let prefix = String::from_utf8_lossy(body.get(..at).unwrap_or(&[]));
                let (line, col) = codex_proto::span::line_col(&prefix, at);
                let absolute = base + at;
                let start = u32::try_from(absolute).unwrap_or(u32::MAX);
                Err(error_at(
                    ErrorCode::Encoding,
                    format!(
                        "not valid UTF-8 at byte {absolute} (W5: only UTF-8 is supported; the \
                         file is refused, not transcoded)"
                    ),
                    Span::new(start, start, line, col),
                ))
            }
        }
    }

    /// W2 in `validate`: the anchored value reads back type-strictly from the value view.
    fn check_semantic(&self, new_doc: &Document, patch: &Patch) -> Result<()> {
        let anchor = &patch.anchor;
        match anchor.kind {
            AnchorKind::FishSetValues | AnchorKind::FishPathArgs => {
                let value = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is not in the value view of the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                check_string_list(value, &anchor.selector)?;
                resolve_fish_range(new_doc, anchor).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the anchor `{}` no longer resolves: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                Ok(())
            }
            AnchorKind::FishAppendLine => {
                if patch.replacement.is_empty() {
                    return Ok(());
                }
                let value = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{}` is not in the value view of the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                check_string_list(value, &anchor.selector)
            }
            AnchorKind::FishFunctionBlock => {
                let value = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the function `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                if *value != DataValue::Str(patch.replacement.clone()) {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the function `{}` in the new document is {} \
                         but the replacement carries its new source text",
                        anchor.selector,
                        value.type_name()
                    )));
                }
                Ok(())
            }
            AnchorKind::FishAbbrBlock => {
                let value = new_doc.value_at_selector(&anchor.selector).map_err(|e| {
                    validation(format!(
                        "W2 semantic: the abbreviation `{}` is gone from the new document: {}",
                        anchor.selector,
                        e.to_payload().message
                    ))
                })?;
                let DataValue::Str(expansion) = value else {
                    return Err(validation(format!(
                        "W2 semantic: the abbreviation `{}` reads back as {}, not a string",
                        anchor.selector,
                        value.type_name()
                    )));
                };
                let analysis = analysis_of(new_doc)?;
                let def = analysis
                    .abbrs
                    .iter()
                    .rev()
                    .find(|abbr| abbr.name == anchor.selector)
                    .ok_or_else(|| {
                        validation(format!(
                            "W2 semantic: the abbreviation `{}` is gone from the new document",
                            anchor.selector
                        ))
                    })?;
                let block = new_doc.text().get(def.start..def.end).unwrap_or("");
                if block != patch.replacement {
                    return Err(validation(format!(
                        "W2 semantic: the abbreviation `{}` reads back as `{block}`, not the \
                         replacement text",
                        anchor.selector
                    )));
                }
                if def.expansion.as_deref() != Some(expansion.as_str()) {
                    return Err(validation(format!(
                        "W2 semantic: the abbreviation `{}` expansion does not match its \
                         declaration in the new document",
                        anchor.selector
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// A value view cell that must be `List<String>` (type-strict).
fn check_string_list(value: &DataValue, selector: &str) -> Result<()> {
    match value {
        DataValue::List(items) => {
            for item in items {
                if !matches!(item, DataValue::Str(_)) {
                    return Err(validation(format!(
                        "W2 type-strict: the fish variable `{selector}` holds the list item {}, \
                         not a string",
                        item.type_name()
                    )));
                }
            }
            Ok(())
        }
        other => Err(validation(format!(
            "W2 type-strict: the fish variable `{selector}` reads back as {}, not a list",
            other.type_name()
        ))),
    }
}

// ---------------------------------------------------------------------------
// Analysis: the statements of a fish file, with byte spans relative to the text
// ---------------------------------------------------------------------------

/// One literal word: its byte span and decoded text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    start: usize,
    end: usize,
    text: String,
}

/// The flags of a `set` statement that matter to the adapter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SetFlags {
    erase: bool,
    append: bool,
    prepend: bool,
    query: bool,
}

/// A `set` statement's usable view: a writer unless `query`.
#[derive(Debug, Clone)]
struct SetStmt {
    start: usize,
    name: String,
    name_end: usize,
    flags: SetFlags,
    /// `Some` when every value argument is literal; `None` otherwise.
    values: Option<Vec<Word>>,
}

/// A `fish_add_path` line: a writer of its `-P` variable (default `PATH`).
#[derive(Debug, Clone)]
struct PathStmt {
    start: usize,
    var: String,
    /// `Some` when every path argument is literal; `None` otherwise.
    args: Option<Vec<Word>>,
    /// End of the last option token (the insertion point when there are no arguments).
    head_end: usize,
    append: bool,
}

/// A `function NAME … end` block.
#[derive(Debug, Clone)]
struct FuncDef {
    start: usize,
    end: usize,
    name: String,
}

/// An `abbr` declaration statement.
#[derive(Debug, Clone)]
struct AbbrDef {
    start: usize,
    end: usize,
    name: String,
    expansion: Option<String>,
}

/// The statements of a fish file found at global scope (see the module docs).
#[derive(Debug, Default)]
pub(crate) struct Analysis {
    sets: Vec<SetStmt>,
    paths: Vec<PathStmt>,
    funcs: Vec<FuncDef>,
    abbrs: Vec<AbbrDef>,
    /// The tree contains at least one ERROR or MISSING node.
    has_error: bool,
    /// How many recognised statements were visited (any kind).
    statements: usize,
}

fn parse_tree(text: &str) -> Result<Tree> {
    let mut parser = Parser::new();
    let language = tree_sitter_fish::language();
    parser.set_language(&language).map_err(|e| {
        error(
            ErrorCode::Unavailable,
            format!("the fish grammar could not be loaded: {e}"),
        )
    })?;
    parser.parse(text, None).ok_or_else(|| {
        error(
            ErrorCode::Unavailable,
            "the fish parser did not produce a tree",
        )
    })
}

/// The statement analysis of `doc`: the one `parse` already computed (kept on the document), or
/// a fresh tree-sitter pass when the document carries none.
fn analysis_of(doc: &Document) -> Result<std::sync::Arc<Analysis>> {
    match doc.fish_analysis() {
        Some(analysis) => Ok(std::sync::Arc::clone(analysis)),
        None => Ok(std::sync::Arc::new(analyze(doc.text())?)),
    }
}

fn analyze(text: &str) -> Result<Analysis> {
    let tree = parse_tree(text)?;
    let mut analysis = Analysis {
        has_error: tree.root_node().has_error(),
        ..Analysis::default()
    };
    walk_scope(tree.root_node(), text, &mut analysis);
    Ok(analysis)
}

fn walk_scope(node: TsNode, src: &str, out: &mut Analysis) {
    match node.kind() {
        "command" => {
            out.statements += 1;
            command_stmt(node, src, out);
        }
        "function_definition" => {
            out.statements += 1;
            if let Some(name_node) = node.child_by_field_name("name")
                && let Some(name) = literal_word(name_node, src)
            {
                out.funcs.push(FuncDef {
                    start: node.start_byte(),
                    end: node.end_byte(),
                    name,
                });
            }
        }
        "program"
        | "if_statement"
        | "else_if_clause"
        | "else_clause"
        | "begin_statement"
        | "while_statement"
        | "for_statement"
        | "switch_statement"
        | "case_clause"
        | "conditional_execution"
        | "pipe"
        | "negated_statement"
        | "redirect_statement" => {
            if node.kind() != "program" {
                out.statements += 1;
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk_scope(child, src, out);
            }
        }
        _ => {}
    }
}

/// A literal word's text, or `None` when the expression expands at runtime.
fn literal_word(node: TsNode, src: &str) -> Option<String> {
    let text = src.get(node.byte_range())?;
    match node.kind() {
        "word" | "integer" | "float" | "home_dir_expansion" => Some(text.to_string()),
        "single_quote_string" => decode_single_quoted(text),
        "double_quote_string" => decode_double_quoted(node, src),
        "escape_sequence" => decode_escape(text),
        "concatenation" => {
            let mut out = String::new();
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.is_named() {
                    out.push_str(&literal_word(child, src)?);
                } else if child.kind() == "#" {
                    return None;
                }
            }
            if out.is_empty() { None } else { Some(out) }
        }
        _ => None,
    }
}

fn decode_single_quoted(text: &str) -> Option<String> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn decode_double_quoted(node: TsNode, src: &str) -> Option<String> {
    let range = node.byte_range();
    let inner_start = range.start + 1;
    let inner_end = range.end.saturating_sub(1);
    if inner_end < inner_start {
        return None;
    }
    let mut out = String::new();
    let mut pos = inner_start;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        let cs = child.start_byte();
        let ce = child.end_byte();
        if cs < inner_start || ce > inner_end {
            // The outer quote tokens are children of the string node.
            continue;
        }
        match child.kind() {
            "escape_sequence" => {
                out.push_str(src.get(pos..cs).unwrap_or(""));
                out.push_str(&decode_escape(src.get(cs..ce)?)?);
                pos = ce;
            }
            "variable_expansion" | "command_substitution" => return None,
            _ => {
                out.push_str(src.get(pos..cs).unwrap_or(""));
                out.push_str(src.get(cs..ce)?);
                pos = ce;
            }
        }
    }
    out.push_str(src.get(pos..inner_end).unwrap_or(""));
    Some(out)
}

/// Decode the fish escape sequence text (`\n`, `\t`, `\xHH`, `\uHHHH`, `\UHHHHHHHH`, `\ooo`,
/// `\cX`, the punctuation escapes).
fn decode_escape(text: &str) -> Option<String> {
    let rest = text.strip_prefix('\\')?;
    let mut chars = rest.chars();
    let first = chars.next()?;
    let simple = match first {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'a' => Some('\u{0007}'),
        'b' => Some('\u{0008}'),
        'e' => Some('\u{001B}'),
        'f' => Some('\u{000C}'),
        'v' => Some('\u{000B}'),
        's' => Some(' '),
        '\\' => Some('\\'),
        '\'' => Some('\''),
        '"' => Some('"'),
        '$' => Some('$'),
        ' ' => Some(' '),
        _ => None,
    };
    if let Some(c) = simple {
        return Some(c.to_string());
    }
    if first == 'c' {
        let c = chars.next()?;
        let byte = (c as u32) & 0x1f;
        return Some(char::from_u32(byte)?.to_string());
    }
    let (radix, max) = match first {
        'x' | 'X' => (16, 2),
        'u' => (16, 4),
        'U' => (16, 8),
        '0'..='7' => (8, 3),
        _ => return Some(rest.to_string()),
    };
    let mut digits = String::new();
    if matches!(first, '0'..='7') {
        digits.push(first);
    }
    for c in chars {
        if digits.len() >= max || !c.is_digit(radix) {
            break;
        }
        digits.push(c);
    }
    u32::from_str_radix(&digits, radix)
        .ok()
        .and_then(char::from_u32)
        .map(|c| c.to_string())
}

fn command_stmt(node: TsNode, src: &str, out: &mut Analysis) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let Some(name) = literal_word(name_node, src) else {
        return;
    };
    let mut args: Vec<TsNode> = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let kind = child.kind();
        if kind == "file_redirect" || kind == "stream_redirect" || child.id() == name_node.id() {
            continue;
        }
        args.push(child);
    }
    match name.as_str() {
        "set" => {
            if let Some(stmt) = parse_set(node, &args, src) {
                out.sets.push(stmt);
            }
        }
        "fish_add_path" => {
            out.paths
                .push(parse_fish_add_path(node, name_node, &args, src));
        }
        "abbr" => {
            if let Some(def) = parse_abbr(node, &args, src) {
                out.abbrs.push(def);
            }
        }
        _ => {}
    }
}

fn parse_set(node: TsNode, args: &[TsNode], src: &str) -> Option<SetStmt> {
    let mut flags = SetFlags::default();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index];
        let text = src.get(arg.byte_range())?;
        if arg.kind() == "word" && text.starts_with('-') && text.len() > 1 {
            if text == "--" {
                index += 1;
                break;
            }
            if let Some(long) = text.strip_prefix("--") {
                match long {
                    "erase" => flags.erase = true,
                    "append" => flags.append = true,
                    "prepend" => flags.prepend = true,
                    "query" | "names" => flags.query = true,
                    _ => {}
                }
            } else {
                for flag in text.chars().skip(1) {
                    match flag {
                        'e' => flags.erase = true,
                        'a' => flags.append = true,
                        'p' => flags.prepend = true,
                        'q' | 'n' => flags.query = true,
                        _ => {}
                    }
                }
            }
            index += 1;
            continue;
        }
        break;
    }
    if flags.query {
        return None;
    }
    let name_arg = *args.get(index)?;
    let name = literal_word(name_arg, src)?;
    let value_args = args.get(index + 1..).unwrap_or(&[]);
    let mut values = Some(Vec::with_capacity(value_args.len()));
    for arg in value_args {
        match literal_word(*arg, src) {
            Some(text) => {
                if let Some(list) = values.as_mut() {
                    list.push(Word {
                        start: arg.start_byte(),
                        end: arg.end_byte(),
                        text,
                    });
                }
            }
            None => values = None,
        }
    }
    Some(SetStmt {
        start: node.start_byte(),
        name,
        name_end: name_arg.end_byte(),
        flags,
        values,
    })
}

fn parse_fish_add_path(node: TsNode, name_node: TsNode, args: &[TsNode], src: &str) -> PathStmt {
    let mut var = "PATH".to_string();
    let mut append = false;
    let mut head_end = name_node.end_byte();
    let mut words: Vec<Word> = Vec::new();
    let mut non_literal = false;
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index];
        let text = src.get(arg.byte_range()).unwrap_or("");
        if arg.kind() == "word" && text.starts_with('-') && text.len() > 1 {
            if text == "--" {
                head_end = arg.end_byte();
                index += 1;
                continue;
            }
            if let Some(long) = text.strip_prefix("--") {
                match long {
                    "append" => append = true,
                    "prepend" => append = false,
                    "path" => {
                        if let Some(value) = args.get(index + 1)
                            && let Some(name) = literal_word(*value, src)
                        {
                            var = name;
                            head_end = value.end_byte();
                            index += 2;
                            continue;
                        }
                        non_literal = true;
                    }
                    _ => {}
                }
            } else {
                let chars: Vec<char> = text.chars().skip(1).collect();
                let mut consumed_path = false;
                for (pos, flag) in chars.iter().enumerate() {
                    match flag {
                        'a' => append = true,
                        'p' => append = false,
                        'P' => {
                            let attached: String = chars.iter().skip(pos + 1).collect();
                            if !attached.is_empty() {
                                var = attached;
                                consumed_path = true;
                            } else if let Some(value) = args.get(index + 1)
                                && let Some(name) = literal_word(*value, src)
                            {
                                var = name;
                                head_end = value.end_byte();
                                index += 2;
                                consumed_path = true;
                            } else {
                                non_literal = true;
                            }
                            break;
                        }
                        _ => {}
                    }
                }
                if consumed_path {
                    continue;
                }
            }
            head_end = arg.end_byte();
            index += 1;
            continue;
        }
        match literal_word(arg, src) {
            Some(text) => words.push(Word {
                start: arg.start_byte(),
                end: arg.end_byte(),
                text,
            }),
            None => non_literal = true,
        }
        index += 1;
    }
    PathStmt {
        start: node.start_byte(),
        var,
        args: if non_literal { None } else { Some(words) },
        head_end,
        append,
    }
}

fn parse_abbr(node: TsNode, args: &[TsNode], src: &str) -> Option<AbbrDef> {
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index];
        let text = src.get(arg.byte_range())?;
        if arg.kind() == "word" && text.starts_with('-') && text.len() > 1 {
            if text == "--" {
                index += 1;
                break;
            }
            match text {
                "--erase" | "-e" | "--query" | "-q" => return None,
                "--position" => {
                    index += 2;
                    continue;
                }
                _ => {
                    if !text.starts_with("--position=") && !text.starts_with("--set-cursor=") {
                        // --add/-a, --global/-g, --universal/-U, --function, --regex/-r,
                        // --set-cursor (alone): flags with no separate argument
                    }
                    index += 1;
                    continue;
                }
            }
        }
        break;
    }
    let name_arg = *args.get(index)?;
    let name = literal_word(name_arg, src)?;
    let expansion = args.get(index + 1).and_then(|arg| literal_word(*arg, src));
    Some(AbbrDef {
        start: node.start_byte(),
        end: node.end_byte(),
        name,
        expansion,
    })
}

fn line_col_of(src: &str, offset: usize) -> (usize, usize) {
    let (line, col) = codex_proto::span::line_col(src, offset.min(src.len()));
    (line as usize, col as usize)
}

fn location(src: &str, offset: usize) -> String {
    let (line, col) = line_col_of(src, offset);
    format!("line {line}, col {col}")
}

// ---------------------------------------------------------------------------
// Value view and CST-lite
// ---------------------------------------------------------------------------

/// Which statement last wrote a value-view key (for the CST-lite member spans).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellKind {
    Variable,
    Function,
    Abbr,
}

fn value_view(text: &str, analysis: &Analysis) -> Result<(IndexedMap, Node)> {
    #[derive(Clone, Copy)]
    enum Entry {
        Set(usize),
        Path(usize),
        Func(usize),
        Abbr(usize),
    }
    // Hash lookups while the view is built: the previous code updated a `codex_proto::Map`
    // (a Vec, linear `get`/`insert`) and scanned `cells` for every statement — quadratic in
    // the number of statements on large fish files (measured: 89 KB ≈ 1.9 s per plan, ORD-109).
    let mut entries: Vec<(usize, Entry)> = Vec::new();
    let mut last_set: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut last_path: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut func_span: std::collections::HashMap<&str, (usize, usize)> =
        std::collections::HashMap::new();
    let mut abbr_span: std::collections::HashMap<&str, (usize, usize)> =
        std::collections::HashMap::new();
    for (i, stmt) in analysis.sets.iter().enumerate() {
        entries.push((stmt.start, Entry::Set(i)));
        last_set.insert(stmt.name.as_str(), i);
    }
    for (i, stmt) in analysis.paths.iter().enumerate() {
        entries.push((stmt.start, Entry::Path(i)));
        last_path.insert(stmt.var.as_str(), i);
    }
    for (i, def) in analysis.funcs.iter().enumerate() {
        entries.push((def.start, Entry::Func(i)));
        func_span.insert(def.name.as_str(), (def.start, def.end));
    }
    for (i, def) in analysis.abbrs.iter().enumerate() {
        entries.push((def.start, Entry::Abbr(i)));
        abbr_span.insert(def.name.as_str(), (def.start, def.end));
    }
    entries.sort_by_key(|(start, _)| *start);

    let mut values: std::collections::HashMap<String, DataValue> = std::collections::HashMap::new();
    let mut cells: Vec<(String, CellKind)> = Vec::new();
    let mut cell_index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let note_cell = |cells: &mut Vec<(String, CellKind)>,
                     cell_index: &mut std::collections::HashMap<String, usize>,
                     name: &str,
                     kind: CellKind| {
        if let Some(&index) = cell_index.get(name) {
            cells[index].1 = kind;
        } else {
            cell_index.insert(name.to_string(), cells.len());
            cells.push((name.to_string(), kind));
        }
    };

    for (_, entry) in entries {
        match entry {
            Entry::Set(index) => {
                let stmt = &analysis.sets[index];
                if stmt.flags.erase {
                    values.remove(&stmt.name);
                    continue;
                }
                let Some(words) = stmt.values.as_ref() else {
                    values.remove(&stmt.name);
                    continue;
                };
                let mut list = list_of(&values, &stmt.name);
                let added: Vec<DataValue> = words
                    .iter()
                    .map(|word| DataValue::Str(word.text.clone()))
                    .collect();
                if stmt.flags.append {
                    list.extend(added);
                } else if stmt.flags.prepend {
                    let mut prepended = added;
                    prepended.extend(list);
                    list = prepended;
                } else {
                    list = added;
                }
                values.insert(stmt.name.clone(), DataValue::List(list));
                note_cell(&mut cells, &mut cell_index, &stmt.name, CellKind::Variable);
            }
            Entry::Path(index) => {
                let stmt = &analysis.paths[index];
                let Some(args) = stmt.args.as_ref() else {
                    values.remove(&stmt.var);
                    continue;
                };
                let mut list = list_of(&values, &stmt.var);
                let added: Vec<DataValue> = args
                    .iter()
                    .map(|word| DataValue::Str(word.text.clone()))
                    .collect();
                if stmt.append {
                    list.extend(added);
                } else {
                    let mut prepended = added;
                    prepended.extend(list);
                    list = prepended;
                }
                values.insert(stmt.var.clone(), DataValue::List(list));
                note_cell(&mut cells, &mut cell_index, &stmt.var, CellKind::Variable);
            }
            Entry::Func(index) => {
                let def = &analysis.funcs[index];
                let body = text.get(def.start..def.end).unwrap_or("").to_string();
                values.insert(def.name.clone(), DataValue::Str(body));
                note_cell(&mut cells, &mut cell_index, &def.name, CellKind::Function);
            }
            Entry::Abbr(index) => {
                let def = &analysis.abbrs[index];
                if let Some(expansion) = def.expansion.clone() {
                    values.insert(def.name.clone(), DataValue::Str(expansion));
                    note_cell(&mut cells, &mut cell_index, &def.name, CellKind::Abbr);
                }
            }
        }
    }

    // The value view is held as an indexed map (`IndexedMap`): the ordered `DataValue::Map`
    // (a Vec in `codex-proto`, linear `insert`) is only materialised if `Document::value()` is
    // called — never on the plan/validate path, which reads cells by selector.
    let mut map: std::collections::HashMap<String, DataValue> =
        std::collections::HashMap::with_capacity(cells.len());
    let mut order: Vec<String> = Vec::with_capacity(cells.len());
    // CST-lite: the root object spans the file; one member per value-view cell, the member's
    // span the statement/block that produced it, the value node its shape (list of strings or
    // string).
    let mut children = Vec::new();
    for (name, kind) in &cells {
        let Some(value) = values.get(name.as_str()) else {
            continue;
        };
        map.insert(name.clone(), value.clone());
        order.push(name.clone());
        let span = cell_span(
            analysis,
            *kind,
            last_set.get(name.as_str()).copied(),
            last_path.get(name.as_str()).copied(),
            func_span.get(name.as_str()).copied(),
            abbr_span.get(name.as_str()).copied(),
        );
        let value_node = match value {
            DataValue::List(items) => {
                let children = items
                    .iter()
                    .map(|_item| Node::new(NodeKind::String, span))
                    .collect();
                Node {
                    kind: NodeKind::Array,
                    span,
                    key: None,
                    name: None,
                    children,
                }
            }
            _ => Node::new(NodeKind::String, span),
        };
        children.push(Node {
            kind: NodeKind::Member,
            span,
            key: Some(span),
            name: Some(name.clone()),
            children: vec![value_node],
        });
    }
    let root = Node {
        kind: NodeKind::Object,
        span: ByteRange::new(0, text.len()),
        key: None,
        name: None,
        children,
    };
    Ok((IndexedMap { map, order }, root))
}

fn list_of(map: &std::collections::HashMap<String, DataValue>, name: &str) -> Vec<DataValue> {
    match map.get(name) {
        Some(DataValue::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn cell_span(
    analysis: &Analysis,
    kind: CellKind,
    last_set: Option<usize>,
    last_path: Option<usize>,
    func_span: Option<(usize, usize)>,
    abbr_span: Option<(usize, usize)>,
) -> ByteRange {
    match kind {
        CellKind::Function => {
            if let Some((start, end)) = func_span {
                return ByteRange::new(start, end);
            }
        }
        CellKind::Abbr => {
            if let Some((start, end)) = abbr_span {
                return ByteRange::new(start, end);
            }
        }
        CellKind::Variable => {
            let set = last_set.map(|index| &analysis.sets[index]).map(Writer::Set);
            let path = last_path
                .map(|index| &analysis.paths[index])
                .map(Writer::Path);
            let writer = match (set, path) {
                (Some(a), Some(b)) => Some(if a.start() >= b.start() { a } else { b }),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            if let Some(stmt) = writer {
                return match stmt {
                    Writer::Set(set) => {
                        let end = set
                            .values
                            .as_ref()
                            .and_then(|values| values.last())
                            .map(|word| word.end)
                            .unwrap_or(set.name_end);
                        ByteRange::new(set.start, end)
                    }
                    Writer::Path(path) => {
                        let end = path
                            .args
                            .as_ref()
                            .and_then(|args| args.last())
                            .map(|word| word.end)
                            .unwrap_or(path.head_end);
                        ByteRange::new(path.start, end)
                    }
                };
            }
        }
    }
    ByteRange::new(0, 0)
}

// ---------------------------------------------------------------------------
// Writers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Writer<'a> {
    Set(&'a SetStmt),
    Path(&'a PathStmt),
}

impl Writer<'_> {
    fn start(self) -> usize {
        match self {
            Writer::Set(stmt) => stmt.start,
            Writer::Path(stmt) => stmt.start,
        }
    }

    fn literal(self) -> bool {
        match self {
            Writer::Set(stmt) => stmt.values.is_some() && !stmt.flags.erase,
            Writer::Path(stmt) => stmt.args.is_some(),
        }
    }
}

/// The effective writer of `name`: the last writer in file order.
fn effective_writer<'a>(analysis: &'a Analysis, name: &str) -> Option<Writer<'a>> {
    let set = analysis
        .sets
        .iter()
        .rfind(|stmt| stmt.name == name)
        .map(Writer::Set);
    let path = analysis
        .paths
        .iter()
        .rfind(|stmt| stmt.var == name)
        .map(Writer::Path);
    match (set, path) {
        (Some(a), Some(b)) => Some(if a.start() >= b.start() { a } else { b }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Every writer of `name` in file order.
fn all_writers<'a>(analysis: &'a Analysis, name: &str) -> Vec<Writer<'a>> {
    let mut writers: Vec<(usize, Writer<'a>)> = Vec::new();
    for stmt in &analysis.sets {
        if stmt.name == name {
            writers.push((stmt.start, Writer::Set(stmt)));
        }
    }
    for stmt in &analysis.paths {
        if stmt.var == name {
            writers.push((stmt.start, Writer::Path(stmt)));
        }
    }
    writers.sort_by_key(|(start, _)| *start);
    writers.into_iter().map(|(_, writer)| writer).collect()
}

fn writer_location(text: &str, writer: Writer<'_>) -> String {
    match writer {
        Writer::Set(stmt) => location(text, stmt.start),
        Writer::Path(stmt) => location(text, stmt.start),
    }
}

fn multi_writer_warning(text: &str, analysis: &Analysis, name: &str) -> Option<Warning> {
    let writers = all_writers(analysis, name);
    if writers.len() < 2 {
        return None;
    }
    let others: Vec<String> = writers
        .iter()
        .take(writers.len() - 1)
        .map(|writer| writer_location(text, *writer))
        .collect();
    Some(Warning::MultiWriter { others })
}

/// The ambiguous-writer error for a writer that cannot be rewritten.
fn ambiguous_writer(text: &str, writer: Writer<'_>) -> CodexError {
    let (offset, candidates) = match writer {
        Writer::Set(stmt) => (
            stmt.start,
            vec![format!(
                "set `{}` at {}",
                stmt.name,
                location(text, stmt.start)
            )],
        ),
        Writer::Path(stmt) => (
            stmt.start,
            vec![format!(
                "fish_add_path `{}` at {}",
                stmt.var,
                location(text, stmt.start)
            )],
        ),
    };
    let span = span_at(text, 0, offset, offset);
    let message = match writer {
        Writer::Set(stmt) if stmt.flags.erase => format!(
            "`{}` cannot be rewritten: its effective writer is `set -e` at {} (E_AMBIGUOUS)",
            stmt.name,
            location(text, stmt.start)
        ),
        Writer::Set(stmt) => format!(
            "`{}` cannot be rewritten: its effective writer at {} has a non-literal value \
             (variable expansion, command substitution, glob or brace expansion)",
            stmt.name,
            location(text, stmt.start)
        ),
        Writer::Path(stmt) => format!(
            "`{}` cannot be rewritten: its effective writer is a `fish_add_path` line at {} with \
             non-literal arguments",
            stmt.var,
            location(text, stmt.start)
        ),
    };
    coded_payload(
        ErrorPayload::new(ErrorCode::Ambiguous, message)
            .with_span(span)
            .with_candidates(candidates),
    )
}

// ---------------------------------------------------------------------------
// Quoting and creation
// ---------------------------------------------------------------------------

/// The fish word rule (see the module docs): bare when safe, else single-quoted with `\'` and
/// `\\` escaped, else double-quoted (with `\n`) when the text contains a line break.
pub(crate) fn render_word(text: &str) -> String {
    let bare_safe = |c: char| {
        c.is_ascii_alphanumeric()
            || matches!(c, '_' | '.' | '/' | ':' | '@' | '%' | '+' | ',' | '-')
    };
    if !text.is_empty() && text.chars().all(bare_safe) {
        return text.to_string();
    }
    if text.contains('\n') || text.contains('\r') {
        let mut out = String::from("\"");
        for c in text.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '$' => out.push_str("\\$"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c => out.push(c),
            }
        }
        out.push('"');
        return out;
    }
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// The exact bytes of the created variable line appended at end of file (see the module docs).
fn creation_replacement(bytes: &[u8], name: &str, rendered_words: &[String]) -> String {
    let ending = if bytes.windows(2).any(|pair| pair == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::new();
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        out.push_str(ending);
    }
    out.push_str("set -gx ");
    out.push_str(&render_word(name));
    for word in rendered_words {
        out.push(' ');
        out.push_str(word);
    }
    out.push_str(ending);
    out
}

// ---------------------------------------------------------------------------
// Plans
// ---------------------------------------------------------------------------

/// What the planned result must read back as (the plan-time W2 check).
enum Expect {
    /// The variable's effective writer holds exactly these words (``path``: the writer is a
    /// `fish_add_path` line and the words are its arguments; else the set writer's values and the
    /// value view at the selector).
    Var {
        name: String,
        values: Vec<String>,
        path: bool,
    },
    /// The function block's source text.
    Func { name: String, text: String },
    /// The abbr statement's source text.
    Abbr { name: String, text: String },
    /// The created line's values (the variable's value view is exactly this list).
    Line { name: String, values: Vec<String> },
    /// A no-op: nothing to read back.
    Nothing,
}

struct Outcome {
    anchor: Anchor,
    replacement: String,
    warnings: Vec<Warning>,
    expect: Expect,
}

fn noop(anchor: Anchor, warnings: Vec<Warning>, reason: String) -> Outcome {
    let mut all = vec![Warning::NoOp { reason }];
    all.extend(warnings);
    Outcome {
        anchor,
        replacement: String::new(),
        warnings: all,
        expect: Expect::Nothing,
    }
}

fn type_error(name: &str, value: &DataValue) -> CodexError {
    error(
        ErrorCode::Type,
        format!(
            "a fish variable `{name}` is a list of strings; a {} value is refused here (pass a \
             JSON array for a variable, or a string for a function/abbr block)",
            value.type_name()
        ),
    )
}

fn plan_set(
    text: &str,
    bytes: &[u8],
    analysis: &Analysis,
    name: &str,
    value: &DataValue,
) -> Result<Outcome> {
    match value {
        DataValue::List(items) => {
            let mut raw: Vec<String> = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    DataValue::Str(word) => raw.push(word.clone()),
                    other => {
                        return Err(error(
                            ErrorCode::Type,
                            format!(
                                "a fish variable holds a list of strings; the item {} of `{name}` \
                                 is refused (type-strict)",
                                other.type_name()
                            ),
                        ));
                    }
                }
            }
            let rendered: Vec<String> = raw.iter().map(|word| render_word(word)).collect();
            let multi = multi_writer_warning(text, analysis, name);
            match effective_writer(analysis, name) {
                Some(writer @ Writer::Set(_stmt)) => {
                    if !writer.literal() {
                        return Err(ambiguous_writer(text, writer));
                    }
                    let replacement = if rendered.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", rendered.join(" "))
                    };
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishSetValues, name.to_string()),
                        replacement,
                        warnings: multi.into_iter().collect(),
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: raw,
                            path: false,
                        },
                    })
                }
                Some(writer @ Writer::Path(stmt)) => {
                    if !writer.literal() {
                        return Err(crate::resolve::unsupported_with_hint(
                            format!(
                                "`set` refused on `{name}`: its effective writer is a \
                                 `fish_add_path` line at {} with non-literal arguments",
                                location(text, stmt.start)
                            ),
                            "fish_add_path is append-only; edit the set statement or use +=/-=",
                        ));
                    }
                    let replacement = if rendered.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", rendered.join(" "))
                    };
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishPathArgs, name.to_string()),
                        replacement,
                        warnings: multi.into_iter().collect(),
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: raw,
                            path: true,
                        },
                    })
                }
                None => {
                    if analysis.funcs.iter().any(|def| def.name == name)
                        || analysis.abbrs.iter().any(|def| def.name == name)
                    {
                        return Err(error(
                            ErrorCode::Type,
                            format!(
                                "`{name}` is a function or abbreviation block (a string cell \
                                 holding its source text); a list value is refused here"
                            ),
                        ));
                    }
                    let replacement = creation_replacement(bytes, name, &rendered);
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                        replacement,
                        warnings: Vec::new(),
                        expect: Expect::Line {
                            name: name.to_string(),
                            values: raw,
                        },
                    })
                }
            }
        }
        DataValue::Str(new_text) => {
            if analysis.funcs.iter().any(|def| def.name == name) {
                check_function_snippet(new_text, name)?;
                return Ok(Outcome {
                    anchor: Anchor::new(AnchorKind::FishFunctionBlock, name.to_string()),
                    replacement: new_text.clone(),
                    warnings: Vec::new(),
                    expect: Expect::Func {
                        name: name.to_string(),
                        text: new_text.clone(),
                    },
                });
            }
            if analysis.abbrs.iter().any(|def| def.name == name) {
                check_abbr_snippet(new_text, name)?;
                return Ok(Outcome {
                    anchor: Anchor::new(AnchorKind::FishAbbrBlock, name.to_string()),
                    replacement: new_text.clone(),
                    warnings: Vec::new(),
                    expect: Expect::Abbr {
                        name: name.to_string(),
                        text: new_text.clone(),
                    },
                });
            }
            if effective_writer(analysis, name).is_some() {
                return Err(type_error(name, value));
            }
            Err(error(
                ErrorCode::NotFound,
                format!(
                    "no function or abbreviation `{name}` in this file: creation is not supported \
                     in M1 (E_NOT_FOUND)"
                ),
            ))
        }
        other => Err(type_error(name, other)),
    }
}

/// Analyze a snippet as its own file (a trailing newline is added when absent, so the snippet
/// does not end with a MISSING `;`).
fn analyze_snippet(text: &str) -> Result<Analysis> {
    if text.ends_with('\n') {
        analyze(text)
    } else {
        analyze(&format!("{text}\n"))
    }
}

/// The new source text of a function block must parse clean and define a function of the same
/// name (and nothing else).
fn check_function_snippet(new_text: &str, name: &str) -> Result<()> {
    let snippet = analyze_snippet(new_text)?;
    let ok = snippet.clean()
        && snippet.funcs.len() == 1
        && snippet.funcs[0].name == name
        && snippet.sets.is_empty()
        && snippet.paths.is_empty()
        && snippet.abbrs.is_empty();
    if ok {
        Ok(())
    } else {
        Err(error_with_snippet_span(
            new_text,
            format!(
                "the new source text for the function `{name}` must be one `function {name} … \
                 end` block that parses clean"
            ),
        ))
    }
}

/// The new source text of an abbr declaration must parse clean as one `abbr` declaration of the
/// same name with a literal expansion.
fn check_abbr_snippet(new_text: &str, name: &str) -> Result<()> {
    let snippet = analyze_snippet(new_text)?;
    let ok = snippet.clean()
        && snippet.abbrs.len() == 1
        && snippet.abbrs[0].name == name
        && snippet.abbrs[0].expansion.is_some()
        && snippet.sets.is_empty()
        && snippet.paths.is_empty()
        && snippet.funcs.is_empty();
    if ok {
        Ok(())
    } else {
        Err(error_with_snippet_span(
            new_text,
            format!(
                "the new source text for the abbreviation `{name}` must be one `abbr` \
                 declaration of `{name}` with a literal expansion that parses clean"
            ),
        ))
    }
}

fn error_with_snippet_span(text: &str, message: String) -> CodexError {
    let offset = text.find('\n').unwrap_or(0);
    error_at(
        ErrorCode::Validation,
        message,
        span_at(text, 0, offset, offset),
    )
}

impl Analysis {
    /// No ERROR/MISSING node anywhere in the tree.
    fn clean(&self) -> bool {
        !self.has_error
    }
}

fn plan_word_op(
    text: &str,
    bytes: &[u8],
    analysis: &Analysis,
    name: &str,
    op: Op,
    value: &DataValue,
) -> Result<Outcome> {
    let DataValue::Str(word) = value else {
        return Err(error(
            ErrorCode::Type,
            format!(
                "`+=`/`-=` on `{name}` takes one string word, not a {} value",
                value.type_name()
            ),
        ));
    };
    let rendered = render_word(word);
    let multi = multi_writer_warning(text, analysis, name);
    let multi_warning: Vec<Warning> = multi.into_iter().collect();
    match effective_writer(analysis, name) {
        Some(writer @ Writer::Set(stmt)) => {
            if !writer.literal() {
                return Err(ambiguous_writer(text, writer));
            }
            let current = stmt.values.clone().unwrap_or_default();
            let words: Vec<&str> = current.iter().map(|w| w.text.as_str()).collect();
            match op {
                Op::SetAppend => {
                    if words.contains(&word.as_str()) {
                        return Ok(noop(
                            Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                            Vec::new(),
                            "the word is already present in the list (§24.1: duplicate element, \
                             warning, no write)"
                                .to_string(),
                        ));
                    }
                    let replacement = if current.is_empty() {
                        format!(" {rendered}")
                    } else {
                        let argv = text
                            .get(stmt.name_end..current[current.len() - 1].end)
                            .unwrap_or("");
                        format!("{argv} {rendered}")
                    };
                    let mut expected: Vec<String> =
                        current.iter().map(|w| w.text.clone()).collect();
                    expected.push(word.clone());
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishSetValues, name.to_string()),
                        replacement,
                        warnings: multi_warning,
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: expected,
                            path: false,
                        },
                    })
                }
                Op::SetRemove => {
                    let Some(index) = current.iter().position(|w| w.text == *word) else {
                        return Ok(noop(
                            Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                            Vec::new(),
                            "the word is not present in the list (§24.1: element absent, warning, \
                             no write)"
                                .to_string(),
                        ));
                    };
                    let replacement = rebuild_argv(text, &current, index);
                    let expected: Vec<String> = current
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != index)
                        .map(|(_, w)| w.text.clone())
                        .collect();
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishSetValues, name.to_string()),
                        replacement,
                        warnings: multi_warning,
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: expected,
                            path: false,
                        },
                    })
                }
                _ => unreachable!("plan_word_op only handles += and -="),
            }
        }
        Some(writer @ Writer::Path(stmt)) => {
            if !writer.literal() {
                return Err(ambiguous_writer(text, writer));
            }
            let current = stmt.args.clone().unwrap_or_default();
            let words: Vec<&str> = current.iter().map(|w| w.text.as_str()).collect();
            let end = current.last().map(|last| last.end).unwrap_or(stmt.head_end);
            match op {
                Op::SetAppend => {
                    if words.contains(&word.as_str()) {
                        return Ok(noop(
                            Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                            Vec::new(),
                            "the path is already present in the list (§24.1: duplicate element, \
                             warning, no write)"
                                .to_string(),
                        ));
                    }
                    let replacement = if current.is_empty() {
                        format!(" {rendered}")
                    } else {
                        let argv = text.get(stmt.head_end..end).unwrap_or("");
                        format!("{argv} {rendered}")
                    };
                    let mut expected: Vec<String> =
                        current.iter().map(|w| w.text.clone()).collect();
                    expected.push(word.clone());
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishPathArgs, name.to_string()),
                        replacement,
                        warnings: multi_warning,
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: expected,
                            path: true,
                        },
                    })
                }
                Op::SetRemove => {
                    let Some(index) = current.iter().position(|w| w.text == *word) else {
                        return Ok(noop(
                            Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                            Vec::new(),
                            "the path is not present in the list (§24.1: element absent, warning, \
                             no write)"
                                .to_string(),
                        ));
                    };
                    let replacement = if current.len() == 1 {
                        String::new()
                    } else {
                        rebuild_args(text, &current, index)
                    };
                    let expected: Vec<String> = current
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != index)
                        .map(|(_, w)| w.text.clone())
                        .collect();
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishPathArgs, name.to_string()),
                        replacement,
                        warnings: multi_warning,
                        expect: Expect::Var {
                            name: name.to_string(),
                            values: expected,
                            path: true,
                        },
                    })
                }
                _ => unreachable!("plan_word_op only handles += and -="),
            }
        }
        None => {
            if analysis.funcs.iter().any(|def| def.name == name)
                || analysis.abbrs.iter().any(|def| def.name == name)
            {
                return Err(error(
                    ErrorCode::Unsupported,
                    format!(
                        "`{}` on `{name}` is not supported: it is a function or abbreviation \
                         block (use `=` with the block's new source text)",
                        op_name(op)
                    ),
                ));
            }
            match op {
                Op::SetAppend => {
                    let replacement = creation_replacement(bytes, name, &[rendered]);
                    Ok(Outcome {
                        anchor: Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                        replacement,
                        warnings: Vec::new(),
                        expect: Expect::Line {
                            name: name.to_string(),
                            values: vec![word.clone()],
                        },
                    })
                }
                Op::SetRemove => Ok(noop(
                    Anchor::new(AnchorKind::FishAppendLine, name.to_string()),
                    Vec::new(),
                    format!(
                        "the variable `{name}` is not set in this file (§24.1: absent, \
                             warning, no write)"
                    ),
                )),
                _ => unreachable!("plan_word_op only handles += and -="),
            }
        }
    }
}

fn op_name(op: Op) -> &'static str {
    match op {
        Op::Set => "set",
        Op::SetAppend => "+=",
        Op::SetRemove => "-=",
        Op::Rollback => "rollback",
    }
}

/// The argument list (a `set` value argv or a `fish_add_path` argument list) with word `index`
/// removed: one space before the first surviving word, the original bytes in the gaps between
/// surviving words that were adjacent in the source, one space across a removed word.
fn rebuild_argv(text: &str, words: &[Word], index: usize) -> String {
    let kept: Vec<(usize, &Word)> = words
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    let mut out = String::from(" ");
    out.push_str(text.get(kept[0].1.start..kept[0].1.end).unwrap_or(""));
    for pair in kept.windows(2) {
        let gap = if pair[1].0 == pair[0].0 + 1 {
            text.get(pair[0].1.end..pair[1].1.start).unwrap_or(" ")
        } else {
            " "
        };
        out.push_str(gap);
        out.push_str(text.get(pair[1].1.start..pair[1].1.end).unwrap_or(""));
    }
    out
}

/// The `fish_add_path` argument list with word `index` removed (the same rule as
/// [`rebuild_argv`]).
fn rebuild_args(text: &str, words: &[Word], index: usize) -> String {
    rebuild_argv(text, words, index)
}

// ---------------------------------------------------------------------------
// Plan-time and validate checks
// ---------------------------------------------------------------------------

/// W1 region: no ERROR or MISSING node of the new tree may overlap the replacement.
fn check_no_region_error(new_bytes: &[u8], replacement: &str, range: ByteRange) -> Result<()> {
    let base = if has_bom(new_bytes) { 3 } else { 0 };
    let text = std::str::from_utf8(new_bytes.get(base..).unwrap_or(&[]))
        .map_err(|_| validation("W1 reparse: the new bytes are not UTF-8"))?;
    let tree = parse_tree(text)?;
    let window = ByteRange::new(range.start, range.start + replacement.len());
    if let Some(node) = error_in_window(tree.root_node(), base, window) {
        let (line, col) = line_col_of(text, node.start_byte());
        let message = format!(
            "W1 reparse: the replacement introduces a parse error at line {line}, col {col} \
             ({} node)",
            if node.is_missing() {
                "MISSING"
            } else {
                "ERROR"
            }
        );
        return Err(error_at(
            ErrorCode::Validation,
            message,
            span_at(text, base, node.start_byte(), node.end_byte()),
        ));
    }
    Ok(())
}

fn first_error(node: TsNode) -> Option<TsNode> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = first_error(child) {
            return Some(found);
        }
    }
    None
}

fn error_in_window(node: TsNode, base: usize, window: ByteRange) -> Option<TsNode> {
    if node.is_error() || node.is_missing() {
        let start = base + node.start_byte();
        let end = base + node.end_byte();
        if start <= window.end && end >= window.start {
            return Some(node);
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = error_in_window(child, base, window) {
            return Some(found);
        }
    }
    None
}

/// The plan-time W2: the planned result reads back exactly.
fn check_planned(new_doc: &Document, expect: &Expect, _anchor: &Anchor) -> Result<()> {
    let analysis = analysis_of(new_doc)?;
    match expect {
        Expect::Nothing => Ok(()),
        Expect::Var { name, values, path } => {
            if *path {
                let writer = effective_writer(&analysis, name).ok_or_else(|| {
                    validation(format!(
                        "W2 semantic: the planned result has no writer of `{name}`"
                    ))
                })?;
                let actual: Vec<String> = match writer {
                    Writer::Path(stmt) => stmt
                        .args
                        .clone()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|w| w.text)
                        .collect(),
                    Writer::Set(_) => {
                        return Err(validation(format!(
                            "W2 semantic: the effective writer of `{name}` is a `set` statement \
                             after the plan, not the `fish_add_path` line"
                        )));
                    }
                };
                if actual != *values {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): the `fish_add_path` arguments of `{name}` read \
                         back as {actual:?}, expected {values:?}"
                    )));
                }
                let value = new_doc.value_at_selector(name).map_err(|e| {
                    validation(format!(
                        "W2 semantic: `{name}` is not in the value view: {}",
                        e.to_payload().message
                    ))
                })?;
                check_string_list(value, name)
            } else {
                let actual: Vec<String> = match new_doc.value_at_selector(name) {
                    Ok(DataValue::List(items)) => items
                        .iter()
                        .map(|item| match item {
                            DataValue::Str(text) => text.clone(),
                            other => other.type_name().to_string(),
                        })
                        .collect(),
                    Ok(other) => {
                        return Err(validation(format!(
                            "W2 semantic (type-strict): `{name}` reads back as {}, not a list",
                            other.type_name()
                        )));
                    }
                    Err(e) => {
                        return Err(validation(format!(
                            "W2 semantic: `{name}` is not in the value view: {}",
                            e.to_payload().message
                        )));
                    }
                };
                if actual != *values {
                    return Err(validation(format!(
                        "W2 semantic (type-strict): `{name}` reads back as {actual:?}, expected \
                         {values:?}"
                    )));
                }
                Ok(())
            }
        }
        Expect::Line { name, values } => {
            let value = new_doc.value_at_selector(name).map_err(|e| {
                validation(format!(
                    "W2 semantic: `{name}` is not in the value view after creation: {}",
                    e.to_payload().message
                ))
            })?;
            check_string_list(value, name)?;
            let actual: Vec<String> = match value {
                DataValue::List(items) => items
                    .iter()
                    .map(|item| match item {
                        DataValue::Str(text) => text.clone(),
                        other => other.type_name().to_string(),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            if actual != *values {
                return Err(validation(format!(
                    "W2 semantic (type-strict): the created variable `{name}` reads back as \
                     {actual:?}, expected {values:?}"
                )));
            }
            Ok(())
        }
        Expect::Func { name, text } => {
            let def = analysis
                .funcs
                .iter()
                .rev()
                .find(|def| def.name == *name)
                .ok_or_else(|| {
                    validation(format!(
                        "W2 semantic: the planned result has no function `{name}`"
                    ))
                })?;
            let block = new_doc.text().get(def.start..def.end).unwrap_or("");
            if block != text {
                return Err(validation(format!(
                    "W2 semantic: the function `{name}` reads back as `{block}`, not the new \
                     source text"
                )));
            }
            let value = new_doc.value_at_selector(name).map_err(|e| {
                validation(format!(
                    "W2 semantic: `{name}` is not in the value view: {}",
                    e.to_payload().message
                ))
            })?;
            if *value != DataValue::Str(text.clone()) {
                return Err(validation(format!(
                    "W2 semantic (type-strict): the function `{name}` value view does not carry \
                     its new source text"
                )));
            }
            Ok(())
        }
        Expect::Abbr { name, text } => {
            let def = analysis
                .abbrs
                .iter()
                .rev()
                .find(|def| def.name == *name)
                .ok_or_else(|| {
                    validation(format!(
                        "W2 semantic: the planned result has no abbreviation `{name}`"
                    ))
                })?;
            let block = new_doc.text().get(def.start..def.end).unwrap_or("");
            if block != text {
                return Err(validation(format!(
                    "W2 semantic: the abbreviation `{name}` reads back as `{block}`, not the new \
                     source text"
                )));
            }
            let value = new_doc.value_at_selector(name).map_err(|e| {
                validation(format!(
                    "W2 semantic: `{name}` is not in the value view: {}",
                    e.to_payload().message
                ))
            })?;
            let snippet = analyze_snippet(text)?;
            let expansion = snippet.abbrs.first().and_then(|def| def.expansion.clone());
            if *value != DataValue::Str(expansion.unwrap_or_default()) {
                return Err(validation(format!(
                    "W2 semantic (type-strict): the abbreviation `{name}` value view does not \
                     carry the declared expansion"
                )));
            }
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Anchor range resolution (recomputed from a fresh parse)
// ---------------------------------------------------------------------------

/// `resolve_range` for the fish anchor kinds: the target is re-read structurally from `doc`'s
/// bytes (a fresh tree-sitter parse) and the byte range returned (absolute, BOM included).
pub(crate) fn resolve_fish_range(doc: &Document, anchor: &Anchor) -> Result<ByteRange> {
    let bytes = doc.bytes();
    let base = if has_bom(bytes) { 3 } else { 0 };
    let _text = doc.text();
    let name = single_name(&anchor.selector)?;
    if anchor.kind == AnchorKind::FishAppendLine {
        let len = bytes.len();
        return Ok(ByteRange::new(len, len));
    }
    let analysis = analysis_of(doc)?;
    let range = match anchor.kind {
        AnchorKind::FishSetValues => {
            let Some(Writer::Set(stmt)) = effective_writer(&analysis, &name) else {
                return Err(anchor_gone_fish(anchor));
            };
            if stmt.values.is_none() || stmt.flags.erase {
                return Err(anchor_gone_fish(anchor));
            }
            let end = stmt
                .values
                .as_ref()
                .and_then(|values| values.last())
                .map(|word| word.end)
                .unwrap_or(stmt.name_end);
            ByteRange::new(base + stmt.name_end, base + end)
        }
        AnchorKind::FishPathArgs => {
            let Some(Writer::Path(stmt)) = effective_writer(&analysis, &name) else {
                return Err(anchor_gone_fish(anchor));
            };
            let Some(args) = stmt.args.as_ref() else {
                return Err(anchor_gone_fish(anchor));
            };
            let end = args.last().map(|last| last.end).unwrap_or(stmt.head_end);
            ByteRange::new(base + stmt.head_end, base + end)
        }
        AnchorKind::FishFunctionBlock => {
            let Some(def) = analysis.funcs.iter().rev().find(|def| def.name == name) else {
                return Err(anchor_gone_fish(anchor));
            };
            ByteRange::new(base + def.start, base + def.end)
        }
        AnchorKind::FishAbbrBlock => {
            let Some(def) = analysis.abbrs.iter().rev().find(|def| def.name == name) else {
                return Err(anchor_gone_fish(anchor));
            };
            ByteRange::new(base + def.start, base + def.end)
        }
        _ => return Err(anchor_gone_fish(anchor)),
    };
    Ok(range)
}

fn single_name(selector: &str) -> Result<String> {
    let steps = parse_selector(selector)?;
    match steps.as_slice() {
        [SelectorStep::Key(name)] => Ok(name.clone()),
        _ => Err(error(
            ErrorCode::AnchorGone,
            format!("the fish selector `{selector}` must be one name"),
        )),
    }
}

fn anchor_gone_fish(anchor: &Anchor) -> CodexError {
    error(
        ErrorCode::AnchorGone,
        format!(
            "anchor {} `{}` no longer resolves in this document (E_ANCHOR_GONE: re-plan against \
             the current file)",
            anchor.kind.as_str(),
            anchor.selector
        ),
    )
}

// ---------------------------------------------------------------------------
// Sniff heuristic
// ---------------------------------------------------------------------------

/// A fish-looking line: `set `, `function `, `abbr `, `if `, a bare `end`, or a shebang naming
/// fish.
fn looks_like_fish(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#!") && trimmed.to_ascii_lowercase().contains("fish") {
            return true;
        }
        trimmed.starts_with("set ")
            || trimmed.starts_with("function ")
            || trimmed.starts_with("abbr ")
            || trimmed.starts_with("if ")
            || trimmed == "end"
    })
}
