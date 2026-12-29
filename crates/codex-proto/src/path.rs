//! The §7.2 cell-path and facet surface: AST, parser and canonical writer.
//!
//! Productions implemented (the path + facet subset of §7.2, with the round-14 C87-21
//! clarifications and the §8.2 postfix forms that the path surface uses):
//!
//! ```text
//! expr      := cellpath { facet | action } [ "?" ]
//! cellpath  := root { "." segment [ "?" ] }
//! root      := ident                                  // open; resolved at bind time (§7.12)
//! segment   := ident | string | "[" index "]" | "[" "*" "]" | "[" lo ".." hi "]" | "~"
//!             | "(" args ")"                          // `.(args)` shorthand (C87-21)
//! facet     := "@" ( ident | string )                 // quoted when it contains `:` etc.
//! action    := "~" action_name [ "(" args ")" ]       // verify | on_fail | dry_run | undo
//! args      := [ arg { "," arg } ]
//! arg       := "--" ident [ "=" value ] | value
//! value     := int | float | string | "true" | "false" | "null"
//!             | "[" [ value { "," value } ] "]"
//!             | "{" [ key ":" value { "," … } ] "}"
//!             | cellpath
//! ident     := ( ALPHA | "_" ) { ALNUM | "_" | "-" }
//! ```
//!
//! Notes on choices the §7.2 text leaves open (recorded in `## RESULT` of ORD-002):
//! - A `~` right after a dot is the home segment (`fs.~`); a `~` right after a segment or facet
//!   introduces an action (`txn.x~undo`). Action names are the closed set of R285 / §S.1
//!   (`verify`, `on_fail`, `dry_run`, `undo`); anything else is an `E_PARSE`, never a comment.
//! - Comma-separated facets (`@type,@desc`) are accepted as batching alongside the `{ facet }`
//!   repetition of §7.2; `@value` is the default when no facet is named.
//! - Whitespace is skipped between tokens (never inside a quoted string).
//! - Indices and range bounds parse as `i64`; what a negative index means is a resolution
//!   question, not the parser's.
//! - Strings in the path surface do not interpolate (`{expr}` is §8 language, M1.5).
//! - `null` is accepted as an argument literal (the §8.2 literal list has it, §7.2's does not).
//! - `[lo..hi]` is half-open (§7.2 "Fan-out is ordered … `[lo..hi]` is half-open").
//!
//! Every parse error carries [`ErrorCode::Parse`] and a byte span with `line:col` (§17.3).

use std::fmt;
use std::fmt::Write as _;
use std::str::FromStr;

use serde::de::Deserializer;
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

use crate::error::{CodexError, ParseError};
use crate::facet::Facet;
use crate::span::{Span, line_col};

/// A cell path: a root domain name and the child segments addressing below it.
///
/// The root is any identifier — it is resolved against the domain registry at bind time
/// (§7.2 C87-21), so the parser does not reject an unknown domain.
#[derive(Debug, Clone, PartialEq)]
pub struct CellPath {
    /// The root name as written (`env`, `fs`, `bin`, …).
    pub root: String,
    /// The child segments, in order.
    pub segments: Vec<Segment>,
}

impl CellPath {
    /// A root alone, no segments.
    pub fn root(root: impl Into<String>) -> Self {
        Self {
            root: root.into(),
            segments: Vec::new(),
        }
    }

    /// Whether the path addresses the root itself.
    pub fn is_root(&self) -> bool {
        self.segments.is_empty()
    }
}

/// One step below the root: a key, an index, a wildcard, a range, `~`, or a `.(args)` call.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// What the segment selects.
    pub kind: SegmentKind,
    /// `?` — the segment is optional: a missing child yields null, not an error (§7.2).
    pub optional: bool,
    /// A `(args)` call slot, parsed but not evaluated (M1.5).
    pub call: Option<CallArgs>,
    /// The byte span of the segment in its source.
    pub span: Span,
}

/// The kinds of path segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SegmentKind {
    /// A child by name — an identifier or a quoted string.
    Key(String),
    /// `[N]` — a numeric index.
    Index(i64),
    /// `[*]` — fan out over every child.
    Wildcard,
    /// `[lo..hi]` — a half-open slice of the fan-out.
    Range {
        /// Inclusive lower bound.
        lo: i64,
        /// Exclusive upper bound.
        hi: i64,
    },
    /// `~` — the home directory (the `fs` and `config` segments that spell `fs.~`).
    Home,
    /// `.(args)` — the call-on-a-value shorthand (C87-21); the args are in `call`.
    Call,
}

/// One `@facet` selector as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetSel {
    /// The facet name without `@` (an identifier or the content of a quoted name).
    pub name: String,
    /// The span from the `@` through the end of the name.
    pub span: Span,
}

/// The closed set of `~` actions (R285, §S.1): an unknown name is a parse error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    /// `~verify` — a postcondition check.
    Verify,
    /// `~on_fail` — failure handling.
    OnFail,
    /// `~dry_run` — compute, do not apply.
    DryRun,
    /// `~undo` — reverse the recorded transaction.
    Undo,
}

impl ActionKind {
    /// Every action, in R285 order.
    pub const ALL: [ActionKind; 4] = [
        ActionKind::Verify,
        ActionKind::OnFail,
        ActionKind::DryRun,
        ActionKind::Undo,
    ];

    /// The name without the `~`.
    pub const fn name(self) -> &'static str {
        match self {
            ActionKind::Verify => "verify",
            ActionKind::OnFail => "on_fail",
            ActionKind::DryRun => "dry_run",
            ActionKind::Undo => "undo",
        }
    }

    /// Parse an action name.
    pub fn from_name(name: &str) -> Option<ActionKind> {
        ActionKind::ALL.iter().copied().find(|a| a.name() == name)
    }
}

impl fmt::Display for ActionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "~{}", self.name())
    }
}

/// A `~action` postfix on a cell path.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// Which action.
    pub kind: ActionKind,
    /// The `(args)` slot, parsed but not evaluated.
    pub args: Option<CallArgs>,
    /// The byte span of the action in its source.
    pub span: Span,
}

/// A literal argument value (§7.2 `value`).
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    /// `null`.
    Null,
    /// `true` / `false`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A quoted string.
    Str(String),
    /// A list literal.
    List(Vec<Literal>),
    /// A map literal; keys in written order.
    Map(Vec<(String, Literal)>),
    /// A cell path argument.
    Cell(CellPath),
}

/// A `--switch` argument: a name and an optional `=value`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlagArg {
    /// The switch name without `--`.
    pub name: String,
    /// The value after `=`, when written.
    pub value: Option<Literal>,
    /// The byte span of the switch in its source.
    pub span: Span,
}

/// The `(args)` of a call: positional values and `--switch` arguments, each in written order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CallArgs {
    /// Positional values, in written order.
    pub positional: Vec<Literal>,
    /// `--switch[=value]` arguments, in written order.
    pub flags: Vec<FlagArg>,
}

impl CallArgs {
    /// Whether there are no arguments at all.
    pub fn is_empty(&self) -> bool {
        self.positional.is_empty() && self.flags.is_empty()
    }

    /// The number of arguments (positional plus switches).
    pub fn len(&self) -> usize {
        self.positional.len() + self.flags.len()
    }
}

/// A full cell expression: path, `@facet` selectors, `~action`s and the trailing `?`.
#[derive(Debug, Clone, PartialEq)]
pub struct CellExpr {
    /// The path being addressed.
    pub path: CellPath,
    /// `@facet` selectors, in written order.
    pub facets: Vec<FacetSel>,
    /// `~action` postfixes, in written order.
    pub actions: Vec<Action>,
    /// A trailing `?` (§7.2 `expr := cellpath { facet } [ "?" ]`).
    pub optional: bool,
}

/// A parsed facet request: a cell (optional) and the facets asked of it.
#[derive(Debug, Clone, PartialEq)]
pub struct FacetRequest {
    /// The cell path, or `None` for a bare facet list (`@type,@desc`).
    pub path: Option<CellPath>,
    /// The facets requested; [`Facet::Value`] when the request named none.
    pub facets: Vec<Facet>,
}

impl FacetRequest {
    /// A request for `@value` on a path.
    pub fn value(path: CellPath) -> Self {
        Self {
            path: Some(path),
            facets: vec![Facet::Value],
        }
    }

    /// Whether the request names the value facet (so the caller needs the value, not only
    /// metadata).
    pub fn wants_value(&self) -> bool {
        self.facets.contains(&Facet::Value)
    }
}

// ─────────────────────────────── public parse entry points ───────────────────────────────

/// Parse a full cell expression (`env.PATH@type?`, `txn.x~undo`, …).
pub fn parse_expr(input: &str) -> Result<CellExpr, ParseError> {
    let mut parser = Parser::new(input);
    let path = parse_path_core(&mut parser)?;
    let tail = parse_tail(&mut parser)?;
    parser.finish()?;
    Ok(CellExpr {
        path,
        facets: tail.facets,
        actions: tail.actions,
        optional: tail.optional,
    })
}

/// Parse a bare cell path (`fs."~/.config".files[3].size`). Facets, actions and a trailing `?`
/// are rejected — use [`parse_expr`] for those.
pub fn parse_path(input: &str) -> Result<CellPath, ParseError> {
    let mut parser = Parser::new(input);
    let path = parse_path_core(&mut parser)?;
    parser.finish()?;
    Ok(path)
}

/// Parse a facet request: `env.PATH@source`, `@value`, `@type,@desc`, `env.PATH@type,@desc`.
///
/// A request with no facet named asks for `@value`. An unknown facet is [`ErrorCode::NoFacet`]
/// ([`crate::error::ErrorCode::NoFacet`]) with a hint when a facet name is close enough.
pub fn parse_facet_request(input: &str) -> Result<FacetRequest, CodexError> {
    let mut parser = Parser::new(input);
    parser.skip_ws();
    if parser.eof() {
        return Err(CodexError::Parse(ParseError::new(
            "expected a cell path or a facet request (`@value`)",
            parser.span(0, 0),
        )));
    }
    let path = if parser.peek() == Some('@') {
        None
    } else {
        Some(parse_path_core(&mut parser)?)
    };
    let tail = parse_tail(&mut parser)?;
    parser.finish()?;
    if let Some(action) = tail.actions.first() {
        return Err(CodexError::Parse(ParseError::new(
            format!(
                "an action `{}` cannot appear in a facet request",
                action.kind
            ),
            action.span,
        )));
    }
    let facets = if tail.facets.is_empty() {
        vec![Facet::Value]
    } else {
        let mut out = Vec::with_capacity(tail.facets.len());
        for sel in &tail.facets {
            match Facet::from_name(&sel.name) {
                Some(facet) => out.push(facet),
                None => {
                    let nearest = Facet::nearby_names(&sel.name);
                    let hint = if nearest.is_empty() {
                        None
                    } else {
                        let names: Vec<String> = nearest.iter().map(|n| format!("@{n}")).collect();
                        Some(format!("did you mean {}?", names.join(", ")))
                    };
                    return Err(CodexError::NoFacet {
                        facet: sel.name.clone(),
                        path: path.as_ref().map(ToString::to_string),
                        hint,
                    });
                }
            }
        }
        out
    };
    Ok(FacetRequest { path, facets })
}

impl FromStr for CellPath {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_path(s)
    }
}

impl FromStr for CellExpr {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_expr(s)
    }
}

impl Serialize for CellPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for CellPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_path(&text).map_err(serde::de::Error::custom)
    }
}

// ───────────────────────────────────── character classes ─────────────────────────────────────

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

fn is_plain_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) if is_ident_start(first) => chars.all(is_ident_continue),
        _ => false,
    }
}

// ───────────────────────────────────────── the parser ─────────────────────────────────────────

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    /// Current nesting depth of recursive productions (list/map literals, argument lists, cell
    /// paths inside values). Bounded by [`MAX_PARSE_DEPTH`] so arbitrary input cannot overflow
    /// the stack (ORD-005).
    depth: usize,
}

/// The deepest nesting of literals / argument lists the parser accepts. A deeper input is
/// `E_PARSE` ("nesting too deep"), never a stack overflow.
const MAX_PARSE_DEPTH: usize = 64;

struct ParsedTail {
    facets: Vec<FacetSel>,
    actions: Vec<Action>,
    optional: bool,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            depth: 0,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut chars = self.rest().chars();
        chars.next();
        chars.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn span(&self, start: usize, end: usize) -> Span {
        let (line, col) = line_col(self.src, start);
        Span::new(start as u32, end as u32, line, col)
    }

    fn error_at(&self, start: usize, end: usize, message: impl Into<String>) -> ParseError {
        ParseError::new(message, self.span(start, end.max(start)))
    }

    /// An error covering the character at the cursor (a zero-width span at end of input).
    fn error_here(&self, message: impl Into<String>) -> ParseError {
        let end = match self.peek() {
            Some(c) => self.pos + c.len_utf8(),
            None => self.pos,
        };
        self.error_at(self.pos, end, message)
    }

    /// Consume the rest of the input as whitespace; anything left is an error.
    fn finish(&mut self) -> Result<(), ParseError> {
        self.skip_ws();
        if self.eof() {
            Ok(())
        } else {
            let rest: String = self.rest().chars().take(16).collect();
            Err(self.error_here(format!("unexpected trailing input `{rest}`")))
        }
    }

    fn try_ident(&mut self) -> Option<(String, usize, usize)> {
        let start = self.pos;
        let first = self.peek()?;
        if !is_ident_start(first) {
            return None;
        }
        self.bump();
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                self.bump();
            } else {
                break;
            }
        }
        Some((self.src[start..self.pos].to_string(), start, self.pos))
    }

    fn parse_string(&mut self) -> Result<(String, Span), ParseError> {
        let open = self.pos;
        match self.peek() {
            Some('"') => {
                self.pos += 1;
            }
            _ => return Err(self.error_here("expected a string literal")),
        }
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.error_at(open, self.pos, "unterminated string literal"));
            };
            match c {
                '"' => {
                    self.pos += 1;
                    return Ok((out, self.span(open, self.pos)));
                }
                '\\' => {
                    let esc_start = self.pos;
                    self.pos += 1;
                    let Some(e) = self.peek() else {
                        return Err(self.error_at(open, self.pos, "unterminated string literal"));
                    };
                    match e {
                        '"' => {
                            out.push('"');
                            self.pos += 1;
                        }
                        '\\' => {
                            out.push('\\');
                            self.pos += 1;
                        }
                        'n' => {
                            out.push('\n');
                            self.pos += 1;
                        }
                        'r' => {
                            out.push('\r');
                            self.pos += 1;
                        }
                        't' => {
                            out.push('\t');
                            self.pos += 1;
                        }
                        '0' => {
                            out.push('\0');
                            self.pos += 1;
                        }
                        'u' => {
                            self.pos += 1;
                            if self.peek() != Some('{') {
                                return Err(self.error_at(
                                    esc_start,
                                    self.pos,
                                    "expected `{` after `\\u`",
                                ));
                            }
                            self.pos += 1;
                            let hex_start = self.pos;
                            while let Some(h) = self.peek() {
                                if h.is_ascii_hexdigit() {
                                    self.pos += 1;
                                } else {
                                    break;
                                }
                            }
                            let hex = &self.src[hex_start..self.pos];
                            if hex.is_empty() || hex.len() > 6 {
                                return Err(self.error_at(
                                    esc_start,
                                    self.pos,
                                    "a `\\u{…}` escape takes 1 to 6 hex digits",
                                ));
                            }
                            if self.peek() != Some('}') {
                                return Err(self.error_at(
                                    esc_start,
                                    self.pos,
                                    "expected `}` to close the `\\u{…}` escape",
                                ));
                            }
                            self.pos += 1;
                            let code = u32::from_str_radix(hex, 16).map_err(|_| {
                                self.error_at(esc_start, self.pos, "invalid hex in `\\u{…}`")
                            })?;
                            match char::from_u32(code) {
                                Some(ch) => out.push(ch),
                                None => {
                                    return Err(self.error_at(
                                        esc_start,
                                        self.pos,
                                        format!("`\\u{{{hex}}}` is not a Unicode scalar value"),
                                    ));
                                }
                            }
                        }
                        other => {
                            self.pos += other.len_utf8();
                            return Err(self.error_at(
                                esc_start,
                                self.pos,
                                format!("unknown escape `\\{other}`"),
                            ));
                        }
                    }
                }
                '\n' => {
                    return Err(self.error_at(
                        self.pos,
                        self.pos + 1,
                        "a short string cannot contain a raw newline",
                    ));
                }
                _ => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn parse_int(&mut self) -> Result<i64, ParseError> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digits_start {
            return Err(self.error_at(start, self.pos, "expected an integer"));
        }
        let text = &self.src[start..self.pos];
        text.parse::<i64>().map_err(|_| {
            self.error_at(
                start,
                self.pos,
                format!("integer `{text}` is out of range for i64"),
            )
        })
    }

    fn parse_number(&mut self) -> Result<Literal, ParseError> {
        let start = self.pos;
        if matches!(self.peek(), Some('-') | Some('+')) {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digits_start {
            return Err(self.error_at(start, self.pos, "expected a digit"));
        }
        let mut is_float = false;
        if self.peek() == Some('.') && self.peek2().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            self.pos += 1;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            let exp_start = self.pos;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            let exp_digits = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == exp_digits {
                return Err(self.error_at(
                    exp_start,
                    self.pos,
                    "expected digits after the exponent marker",
                ));
            }
            is_float = true;
        }
        let text = &self.src[start..self.pos];
        if is_float {
            // `f64::from_str` accepts an out-of-range literal as ±inf; a float literal must be
            // finite to have a canonical form (`{f:?}` writes `inf`/`NaN`, which is not a literal)
            // — ORD-005 fuzz fix.
            match text.parse::<f64>() {
                Ok(value) if value.is_finite() => Ok(Literal::Float(value)),
                Ok(_) => Err(self.error_at(
                    start,
                    self.pos,
                    format!("float `{text}` is out of range for f64"),
                )),
                Err(_) => Err(self.error_at(start, self.pos, format!("invalid float `{text}`"))),
            }
        } else {
            text.parse::<i64>().map(Literal::Int).map_err(|_| {
                self.error_at(
                    start,
                    self.pos,
                    format!("integer `{text}` is out of range for i64"),
                )
            })
        }
    }

    fn parse_args(&mut self) -> Result<CallArgs, ParseError> {
        let open = self.pos;
        if self.peek() != Some('(') {
            return Err(self.error_here("expected `(` to open an argument list"));
        }
        self.pos += 1;
        let mut args = CallArgs::default();
        loop {
            self.skip_ws();
            match self.peek() {
                Some(')') => {
                    self.pos += 1;
                    return Ok(args);
                }
                None => {
                    return Err(self.error_at(
                        open,
                        self.pos,
                        "unterminated argument list: expected `)`",
                    ));
                }
                _ => {}
            }
            if self.rest().starts_with("--") {
                let flag_start = self.pos;
                self.pos += 2;
                let Some((name, _, _)) = self.try_ident() else {
                    return Err(self.error_at(
                        flag_start,
                        self.pos,
                        "expected a switch name after `--`",
                    ));
                };
                self.skip_ws();
                let value = if self.peek() == Some('=') {
                    self.pos += 1;
                    self.skip_ws();
                    Some(self.parse_literal()?)
                } else {
                    None
                };
                args.flags.push(FlagArg {
                    name,
                    value,
                    span: self.span(flag_start, self.pos),
                });
            } else {
                let value = self.parse_literal()?;
                args.positional.push(value);
            }
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(')') => {
                    self.pos += 1;
                    return Ok(args);
                }
                None => {
                    return Err(self.error_at(
                        open,
                        self.pos,
                        "unterminated argument list: expected `)`",
                    ));
                }
                Some(_) => {
                    return Err(self.error_here("expected `,` or `)` in the argument list"));
                }
            }
        }
    }

    fn parse_literal(&mut self) -> Result<Literal, ParseError> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            let at = self.pos;
            self.depth -= 1;
            return Err(self.error_at(
                at,
                at,
                format!("nesting is deeper than {MAX_PARSE_DEPTH} levels"),
            ));
        }
        let result = self.parse_literal_inner();
        self.depth -= 1;
        result
    }

    fn parse_literal_inner(&mut self) -> Result<Literal, ParseError> {
        self.skip_ws();
        let start = self.pos;
        match self.peek() {
            None => Err(self.error_at(start, start, "expected a value")),
            Some('"') => {
                let (s, _) = self.parse_string()?;
                Ok(Literal::Str(s))
            }
            Some('[') => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Ok(Literal::List(items));
                }
                loop {
                    let item = self.parse_literal()?;
                    items.push(item);
                    self.skip_ws();
                    match self.peek() {
                        Some(',') => {
                            self.pos += 1;
                            self.skip_ws();
                            if self.peek() == Some(']') {
                                self.pos += 1;
                                break;
                            }
                        }
                        Some(']') => {
                            self.pos += 1;
                            break;
                        }
                        None => {
                            return Err(self.error_at(
                                start,
                                self.pos,
                                "unterminated list literal: expected `]`",
                            ));
                        }
                        Some(_) => {
                            return Err(self.error_here("expected `,` or `]` in the list literal"));
                        }
                    }
                }
                Ok(Literal::List(items))
            }
            Some('{') => {
                self.pos += 1;
                let mut entries: Vec<(String, Literal)> = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Ok(Literal::Map(entries));
                }
                loop {
                    self.skip_ws();
                    let key = match self.peek() {
                        Some('"') => self.parse_string()?.0,
                        _ => match self.try_ident() {
                            Some((key, _, _)) => key,
                            None => {
                                return Err(
                                    self.error_here("expected a key in the map literal")
                                );
                            }
                        },
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return Err(self.error_here("expected `:` after the map key"));
                    }
                    self.pos += 1;
                    let value = self.parse_literal()?;
                    entries.push((key, value));
                    self.skip_ws();
                    match self.peek() {
                        Some(',') => {
                            self.pos += 1;
                            self.skip_ws();
                            if self.peek() == Some('}') {
                                self.pos += 1;
                                break;
                            }
                        }
                        Some('}') => {
                            self.pos += 1;
                            break;
                        }
                        None => {
                            return Err(self.error_at(
                                start,
                                self.pos,
                                "unterminated map literal: expected `}`",
                            ));
                        }
                        Some(_) => {
                            return Err(self.error_here("expected `,` or `}` in the map literal"));
                        }
                    }
                }
                Ok(Literal::Map(entries))
            }
            Some(c) if c.is_ascii_digit() || c == '-' || c == '+' => self.parse_number(),
            Some(c) if is_ident_start(c) => {
                if let Some(literal) = self.try_keyword_literal() {
                    return Ok(literal);
                }
                let path = parse_path_core(self)?;
                Ok(Literal::Cell(path))
            }
            Some(_) => Err(self.error_here(
                "expected a value: a number, a string, `true`, `false`, `null`, a list, a map or a cell path",
            )),
        }
    }

    /// `true` / `false` / `null` when not followed by `.`, `(`, `[`, `@`, `~` (which would make
    /// it the root of a cell path).
    fn try_keyword_literal(&mut self) -> Option<Literal> {
        let saved = self.pos;
        let ident = self.try_ident()?;
        let next = self.peek();
        let is_path_start = matches!(
            next,
            Some('.') | Some('(') | Some('[') | Some('@') | Some('~')
        );
        if is_path_start {
            self.pos = saved;
            return None;
        }
        match ident.0.as_str() {
            "true" => Some(Literal::Bool(true)),
            "false" => Some(Literal::Bool(false)),
            "null" => Some(Literal::Null),
            _ => {
                self.pos = saved;
                None
            }
        }
    }
}

/// The root plus the `.segment` chain. Stops before `@`, `~`, `?`, `,` and end of input.
fn parse_path_core(parser: &mut Parser) -> Result<CellPath, ParseError> {
    parser.skip_ws();
    let Some((root, _, _)) = parser.try_ident() else {
        return Err(parser.error_here(
            "expected a cell path: a root domain name (a letter or `_` followed by letters, digits, `_` or `-`)",
        ));
    };
    let mut segments = Vec::new();
    loop {
        parser.skip_ws();
        if parser.peek() == Some('[') {
            // A bracket postfix directly after a segment: `ctx.history[0]`, `files[*]`. The
            // canonical writer prints a bracket segment without the dot, so a `(args)` call and
            // `?` follow the brackets exactly as they follow a dotted segment (`files[*](x)?`);
            // the fuzz target (ORD-005) found the asymmetry when the postfix branch accepted
            // neither.
            let seg_start = parser.pos;
            let kind = parse_brackets(parser)?;
            let (call, optional) = parse_call_and_optional(parser)?;
            segments.push(Segment {
                kind,
                optional,
                call,
                span: parser.span(seg_start, parser.pos),
            });
            continue;
        }
        if parser.peek() != Some('.') {
            break;
        }
        parser.pos += 1;
        parser.skip_ws();
        let seg_start = parser.pos;
        let kind = if parser.peek() == Some('[') {
            parse_brackets(parser)?
        } else if parser.peek() == Some('"') {
            let (name, _) = parser.parse_string()?;
            SegmentKind::Key(name)
        } else if parser.peek() == Some('(') {
            SegmentKind::Call
        } else if parser.peek() == Some('~') {
            parser.pos += 1;
            if let Some(c) = parser.peek()
                && is_ident_continue(c)
            {
                return Err(parser.error_at(
                    parser.pos - 1,
                    parser.pos + c.len_utf8(),
                    "`~` after `.` is the home segment; an action follows a segment directly (`txn.x~undo`)",
                ));
            }
            SegmentKind::Home
        } else if let Some((name, _, _)) = parser.try_ident() {
            SegmentKind::Key(name)
        } else if parser.eof() {
            return Err(parser.error_at(seg_start, seg_start, "expected a segment after `.`"));
        } else {
            return Err(parser.error_here(
                "expected a segment after `.`: an identifier, a quoted name, a numeric index, `*` or `~`",
            ));
        };
        let (call, optional) = parse_call_and_optional(parser)?;
        segments.push(Segment {
            kind,
            optional,
            call,
            span: parser.span(seg_start, parser.pos),
        });
    }
    Ok(CellPath { root, segments })
}

/// The tail of a segment after its kind: an optional `(args)` call slot, then an optional `?`.
/// (`kind == SegmentKind::Call` carries its required `(args)` here too — `parse_args` demands
/// the opening `(` at the cursor.)
fn parse_call_and_optional(parser: &mut Parser) -> Result<(Option<CallArgs>, bool), ParseError> {
    parser.skip_ws();
    let call = if parser.peek() == Some('(') {
        Some(parser.parse_args()?)
    } else {
        None
    };
    parser.skip_ws();
    let mut optional = false;
    if parser.peek() == Some('?') {
        parser.pos += 1;
        optional = true;
    }
    Ok((call, optional))
}

fn parse_brackets(parser: &mut Parser) -> Result<SegmentKind, ParseError> {
    let open = parser.pos;
    parser.pos += 1; // '['
    parser.skip_ws();
    if parser.peek() == Some('*') {
        parser.pos += 1;
        parser.skip_ws();
        if parser.peek() != Some(']') {
            return Err(parser.error_here("expected `]` after `*`: a wildcard is written `[*]`"));
        }
        parser.pos += 1;
        return Ok(SegmentKind::Wildcard);
    }
    let lo = parse_bracket_int(parser, open)?;
    parser.skip_ws();
    if parser.rest().starts_with("..") {
        parser.pos += 2;
        parser.skip_ws();
        let hi = parse_bracket_int(parser, open)?;
        parser.skip_ws();
        close_bracket(parser, open)?;
        Ok(SegmentKind::Range { lo, hi })
    } else {
        close_bracket(parser, open)?;
        Ok(SegmentKind::Index(lo))
    }
}

fn parse_bracket_int(parser: &mut Parser, open: usize) -> Result<i64, ParseError> {
    let start = parser.pos;
    let next = if parser.peek() == Some('-') {
        parser.peek2()
    } else {
        parser.peek()
    };
    if !next.is_some_and(|c| c.is_ascii_digit()) {
        return Err(parser.error_at(
            start,
            parser.pos,
            format!("expected an integer index inside the `[` opened at byte {open}"),
        ));
    }
    parser.parse_int()
}

fn close_bracket(parser: &mut Parser, open: usize) -> Result<(), ParseError> {
    if parser.peek() == Some(']') {
        parser.pos += 1;
        Ok(())
    } else {
        Err(parser.error_here(format!(
            "expected `]` to close the `[` opened at byte {open}"
        )))
    }
}

fn parse_facet_sel(parser: &mut Parser) -> Result<FacetSel, ParseError> {
    let start = parser.pos;
    parser.pos += 1; // '@'
    parser.skip_ws();
    let name = match parser.peek() {
        Some('"') => parser.parse_string()?.0,
        _ => match parser.try_ident() {
            Some((name, _, _)) => name,
            None => {
                return Err(parser.error_at(start, parser.pos, "expected a facet name after `@`"));
            }
        },
    };
    Ok(FacetSel {
        name,
        span: parser.span(start, parser.pos),
    })
}

fn parse_action(parser: &mut Parser) -> Result<Action, ParseError> {
    let start = parser.pos;
    parser.pos += 1; // '~'
    let Some((name, name_start, name_end)) = parser.try_ident() else {
        return Err(parser.error_at(start, parser.pos, "expected an action name after `~`"));
    };
    let Some(kind) = ActionKind::from_name(&name) else {
        let allowed: Vec<String> = ActionKind::ALL.iter().map(|a| a.to_string()).collect();
        return Err(parser.error_at(
            name_start,
            name_end,
            format!(
                "unknown action `~{name}`: the `~` actions are {}",
                allowed.join(", ")
            ),
        ));
    };
    let args = if parser.peek() == Some('(') {
        Some(parser.parse_args()?)
    } else {
        None
    };
    Ok(Action {
        kind,
        args,
        span: parser.span(start, parser.pos),
    })
}

fn parse_tail(parser: &mut Parser) -> Result<ParsedTail, ParseError> {
    let mut facets = Vec::new();
    let mut actions = Vec::new();
    let mut optional = false;
    loop {
        parser.skip_ws();
        match parser.peek() {
            Some('@') => facets.push(parse_facet_sel(parser)?),
            Some('~') => actions.push(parse_action(parser)?),
            Some('?') => {
                let pos = parser.pos;
                parser.pos += 1;
                if optional {
                    return Err(parser.error_at(pos, pos + 1, "`?` is already set on this path"));
                }
                optional = true;
            }
            Some(',') => {
                let pos = parser.pos;
                parser.pos += 1;
                parser.skip_ws();
                if parser.peek() != Some('@') {
                    return Err(parser.error_at(pos, parser.pos, "expected `@facet` after `,`"));
                }
            }
            _ => break,
        }
    }
    Ok(ParsedTail {
        facets,
        actions,
        optional,
    })
}

// ───────────────────────────────────────── canonical writing ─────────────────────────────────────────

fn push_escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
}

fn push_name(out: &mut String, name: &str) {
    if is_plain_name(name) {
        out.push_str(name);
    } else {
        out.push('"');
        push_escaped(out, name);
        out.push('"');
    }
}

impl Segment {
    fn write_to(&self, out: &mut String) {
        match &self.kind {
            SegmentKind::Key(key) => push_name(out, key),
            SegmentKind::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
            SegmentKind::Wildcard => out.push_str("[*]"),
            SegmentKind::Range { lo, hi } => {
                out.push('[');
                out.push_str(&lo.to_string());
                out.push_str("..");
                out.push_str(&hi.to_string());
                out.push(']');
            }
            SegmentKind::Home => out.push('~'),
            SegmentKind::Call => {}
        }
        if let Some(args) = &self.call {
            out.push('(');
            args.write_to(out);
            out.push(')');
        }
        if self.optional {
            out.push('?');
        }
    }
}

impl CallArgs {
    fn write_to(&self, out: &mut String) {
        let mut first = true;
        for flag in &self.flags {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push_str("--");
            out.push_str(&flag.name);
            if let Some(value) = &flag.value {
                out.push('=');
                value.write_to(out);
            }
        }
        for value in &self.positional {
            if !first {
                out.push_str(", ");
            }
            first = false;
            value.write_to(out);
        }
    }
}

impl Literal {
    fn write_to(&self, out: &mut String) {
        match self {
            Literal::Null => out.push_str("null"),
            Literal::Bool(true) => out.push_str("true"),
            Literal::Bool(false) => out.push_str("false"),
            Literal::Int(i) => out.push_str(&i.to_string()),
            Literal::Float(f) => {
                // Rust's Debug for f64 is shortest-round-trip and keeps a `.0` or an exponent,
                // so a written float parses back as a float (never as an Int).
                let _ = write!(out, "{f:?}");
            }
            Literal::Str(s) => {
                out.push('"');
                push_escaped(out, s);
                out.push('"');
            }
            Literal::List(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.write_to(out);
                }
                out.push(']');
            }
            Literal::Map(entries) => {
                out.push('{');
                for (i, (key, value)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    push_name(out, key);
                    out.push_str(": ");
                    value.write_to(out);
                }
                out.push('}');
            }
            Literal::Cell(path) => out.push_str(&path.to_string()),
        }
    }
}

impl FacetSel {
    fn write_to(&self, out: &mut String) {
        out.push('@');
        push_name(out, &self.name);
    }
}

impl Action {
    fn write_to(&self, out: &mut String) {
        out.push('~');
        out.push_str(self.kind.name());
        if let Some(args) = &self.args {
            out.push('(');
            args.write_to(out);
            out.push(')');
        }
    }
}

impl fmt::Display for CellPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::from(self.root.as_str());
        for segment in &self.segments {
            // Bracket segments are postfix (`files[3]`), not dotted children.
            if !matches!(
                segment.kind,
                SegmentKind::Index(_) | SegmentKind::Wildcard | SegmentKind::Range { .. }
            ) {
                out.push('.');
            }
            segment.write_to(&mut out);
        }
        f.write_str(&out)
    }
}

impl fmt::Display for CellExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = self.path.to_string();
        for facet in &self.facets {
            facet.write_to(&mut out);
        }
        for action in &self.actions {
            action.write_to(&mut out);
        }
        if self.optional {
            out.push('?');
        }
        f.write_str(&out)
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        self.write_to(&mut out);
        f.write_str(&out)
    }
}

impl fmt::Display for CallArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        self.write_to(&mut out);
        f.write_str(&out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn numeric_and_bracket_postfix() {
        // `ctx.history[0]` is a bracket postfix on `history`, not a dotted segment.
        let p = round_trip_path("ctx.history[0]");
        assert_eq!(p.segments.len(), 2);
        assert_eq!(p.segments[1].kind, SegmentKind::Index(0));
        assert_eq!(p.to_string(), "ctx.history[0]");
        // The dotted form `.files[3]` produces the same two segments.
        let dotted = round_trip_path("fs.files[3]");
        assert_eq!(dotted.segments[1].kind, SegmentKind::Index(3));
        // A bracket right after the root is allowed too.
        let p = round_trip_path("ctx[0].name");
        assert_eq!(p.segments[0].kind, SegmentKind::Index(0));
        assert_eq!(p.segments[1].kind, SegmentKind::Key("name".into()));
    }

    // ---- span-insensitive AST comparison helpers for round-trip tests ----

    fn zero_path(p: &mut CellPath) {
        for seg in &mut p.segments {
            seg.span = Span::zero();
            if let Some(args) = &mut seg.call {
                zero_args(args);
            }
        }
    }

    fn zero_args(args: &mut CallArgs) {
        for flag in &mut args.flags {
            flag.span = Span::zero();
            if let Some(value) = &mut flag.value {
                zero_literal(value);
            }
        }
        for value in &mut args.positional {
            zero_literal(value);
        }
    }

    fn zero_literal(lit: &mut Literal) {
        match lit {
            Literal::List(items) => {
                for item in items {
                    zero_literal(item);
                }
            }
            Literal::Map(entries) => {
                for (_, value) in entries {
                    zero_literal(value);
                }
            }
            Literal::Cell(path) => zero_path(path),
            _ => {}
        }
    }

    fn zero_expr(expr: &mut CellExpr) {
        zero_path(&mut expr.path);
        for facet in &mut expr.facets {
            facet.span = Span::zero();
        }
        for action in &mut expr.actions {
            action.span = Span::zero();
            if let Some(args) = &mut action.args {
                zero_args(args);
            }
        }
    }

    fn round_trip_path(input: &str) -> CellPath {
        let mut parsed = parse_path(input).unwrap_or_else(|e| panic!("`{input}` must parse: {e}"));
        let written = parsed.to_string();
        let mut reparsed =
            parse_path(&written).unwrap_or_else(|e| panic!("`{written}` must reparse: {e}"));
        zero_path(&mut parsed);
        zero_path(&mut reparsed);
        assert_eq!(parsed, reparsed, "round trip of `{input}` via `{written}`");
        // The canonical text is a fixed point.
        assert_eq!(reparsed.to_string(), written, "canonical text of `{input}`");
        reparsed
    }

    fn round_trip_expr(input: &str) -> CellExpr {
        let mut parsed = parse_expr(input).unwrap_or_else(|e| panic!("`{input}` must parse: {e}"));
        let written = parsed.to_string();
        let mut reparsed =
            parse_expr(&written).unwrap_or_else(|e| panic!("`{written}` must reparse: {e}"));
        zero_expr(&mut parsed);
        zero_expr(&mut reparsed);
        assert_eq!(parsed, reparsed, "round trip of `{input}` via `{written}`");
        assert_eq!(reparsed.to_string(), written, "canonical text of `{input}`");
        reparsed
    }

    #[test]
    fn spec_examples_parse() {
        // Paths and expressions that appear verbatim in §7.2, §7.5, §7.10, §8.6.
        for text in [
            "env.PATH",
            "env.HOME",
            "fs.\"~/.config\".files[3].size",
            "bin.sort",
            "config.\"~/.config/fish/config.fish\".functions.greet",
            "shell.default.config?",
            "shell.installed.zsh",
            "pkg.brew.installed.eza",
            "jobs.refresh_indexes@next_run",
            "comp.fish.config@layers",
            "ctx.history[0]",
            "dev.db.sqlite.\"~/app.db\".tables",
            "dev.lang.rust.version",
            "fs.files[0].size",
            "folder.prev",
            "folder@prev",
            "txn.tx1~undo",
            "txn.\"01JGABC\"~undo",
            "bin.rg.env~verify",
            "value.(args)",
        ] {
            let expr = round_trip_expr(text);
            // Sanity: `folder.prev` is a child, `folder@prev` is a facet (§7.2).
            if text == "folder.prev" {
                assert_eq!(expr.path.segments[0].kind, SegmentKind::Key("prev".into()));
                assert!(expr.facets.is_empty());
            }
            if text == "folder@prev" {
                assert!(expr.path.is_root());
                assert_eq!(expr.facets[0].name, "prev");
            }
        }
    }

    #[test]
    fn simple_paths_round_trip() {
        let p = round_trip_path("env.PATH");
        assert_eq!(p.root, "env");
        assert_eq!(p.segments.len(), 1);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("PATH".into()));
        round_trip_path("ctx.history[0]");
        round_trip_path("fs.\"~/.config\".files[3].size");
        round_trip_path("config.\"~/.config/fish/config.fish\".functions.greet");
        round_trip_path("bin.sort");
        round_trip_path("env");
        assert!(parse_path("env").expect("root").is_root());
    }

    #[test]
    fn canonical_text_is_stable() {
        assert_eq!(round_trip_path("fs.~").to_string(), "fs.~");
        assert_eq!(round_trip_path("env.PATH").to_string(), "env.PATH");
        assert_eq!(
            round_trip_path("fs.\"~/.config\".files[3].size").to_string(),
            "fs.\"~/.config\".files[3].size"
        );
        assert_eq!(
            round_trip_path("ctx.history[0]").to_string(),
            "ctx.history[0]"
        );
        assert_eq!(
            round_trip_path("fs.files[0..5]").to_string(),
            "fs.files[0..5]"
        );
        assert_eq!(round_trip_path("fs.files[*]").to_string(), "fs.files[*]");
        assert_eq!(
            round_trip_path("fs.files[0..5]").segments[1].kind,
            SegmentKind::Range { lo: 0, hi: 5 }
        );
        assert_eq!(
            round_trip_path("fs.files[*]").segments[1].kind,
            SegmentKind::Wildcard
        );
    }

    #[test]
    fn home_segment_round_trips() {
        let p = round_trip_path("fs.~");
        assert_eq!(p.segments[0].kind, SegmentKind::Home);
        assert_eq!(p.to_string(), "fs.~");
    }

    #[test]
    fn optional_segments_and_trailing_question() {
        let p = round_trip_path("shell.default.config?");
        assert!(p.segments.last().expect("segment").optional);
        assert_eq!(p.to_string(), "shell.default.config?");

        let e = round_trip_expr("env.PATH@type?");
        assert!(e.optional);
        assert_eq!(e.to_string(), "env.PATH@type?");
        assert!(!parse_expr("env.PATH?").expect("expr").optional);
        assert!(
            parse_expr("env.PATH?")
                .expect("expr")
                .path
                .segments
                .last()
                .expect("segment")
                .optional
        );
    }

    #[test]
    fn quoted_segments_and_escapes_round_trip() {
        let p = round_trip_path(r#"fs."/etc/@weird.conf""#);
        assert_eq!(
            p.segments[0].kind,
            SegmentKind::Key("/etc/@weird.conf".into())
        );

        let p = round_trip_path(r#"foo."a.b""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("a.b".into()));

        let p = round_trip_path(r#"foo."a\"b""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("a\"b".into()));

        let p = round_trip_path(r#"foo."a\\b""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("a\\b".into()));

        let p = round_trip_path(r#"foo."tab\there""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("tab\there".into()));

        let p = round_trip_path(r#"foo."line\nbreak""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("line\nbreak".into()));

        let p = round_trip_path(r#"foo."cr\r""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("cr\r".into()));

        let p = round_trip_path(r#"foo."nul\0""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("nul\0".into()));

        let p = round_trip_path(r#"foo."\u{1F600}""#);
        assert_eq!(p.segments[0].kind, SegmentKind::Key("\u{1F600}".into()));

        let p = round_trip_path("foo.\"spa ce\"");
        assert_eq!(p.segments[0].kind, SegmentKind::Key("spa ce".into()));

        // A name that is not a plain identifier is quoted when written back.
        let p = parse_path("foo.x").expect("path");
        assert_eq!(p.to_string(), "foo.x");
        let weird = CellPath {
            root: "fs".into(),
            segments: vec![Segment {
                kind: SegmentKind::Key("has space".into()),
                optional: false,
                call: None,
                span: Span::zero(),
            }],
        };
        assert_eq!(weird.to_string(), "fs.\"has space\"");
        let back = weird.to_string().parse::<CellPath>().expect("reparse");
        assert_eq!(back.to_string(), weird.to_string());
    }

    #[test]
    fn control_characters_are_escaped_when_written() {
        let path = CellPath {
            root: "fs".into(),
            segments: vec![Segment {
                kind: SegmentKind::Key("bell\u{7}".into()),
                optional: false,
                call: None,
                span: Span::zero(),
            }],
        };
        assert_eq!(path.to_string(), "fs.\"bell\\u{7}\"");
        let back = path.to_string().parse::<CellPath>().expect("reparse");
        assert_eq!(back.to_string(), path.to_string());
    }

    #[test]
    fn numeric_indices_and_ranges() {
        let p = round_trip_path("list[42]");
        assert_eq!(p.segments[0].kind, SegmentKind::Index(42));
        let p = round_trip_path("list[-1]");
        assert_eq!(p.segments[0].kind, SegmentKind::Index(-1));
        let p = round_trip_path("list[0..10]");
        assert_eq!(p.segments[0].kind, SegmentKind::Range { lo: 0, hi: 10 });
        let p = round_trip_path("list[ 1 .. 2 ]");
        assert_eq!(p.segments[0].kind, SegmentKind::Range { lo: 1, hi: 2 });
    }

    #[test]
    fn facets_and_facet_batches() {
        let e = round_trip_expr("env.PATH@value");
        assert_eq!(e.facets.len(), 1);
        assert_eq!(e.facets[0].name, "value");
        assert_eq!(e.to_string(), "env.PATH@value");

        let e = round_trip_expr("env.PATH@type@desc");
        assert_eq!(e.facets.len(), 2);
        assert_eq!(e.to_string(), "env.PATH@type@desc");

        let e = round_trip_expr("env.PATH@type,@desc");
        assert_eq!(e.facets.len(), 2);
        assert_eq!(e.facets[0].name, "type");
        assert_eq!(e.facets[1].name, "desc");
        assert_eq!(e.to_string(), "env.PATH@type@desc");

        let e = round_trip_expr("ctx@\"agent:claude\"");
        assert_eq!(e.facets[0].name, "agent:claude");
        assert_eq!(e.to_string(), "ctx@\"agent:claude\"");
    }

    #[test]
    fn actions_are_the_closed_set_and_round_trip() {
        for text in [
            "txn.abc~undo",
            "bin.rg.env~verify",
            "jobs.refresh~on_fail",
            "fs.files~dry_run",
            "txn.abc~undo@value",
        ] {
            let e = round_trip_expr(text);
            assert_eq!(e.actions.len(), 1, "{text}");
            assert_eq!(
                e.actions[0].kind,
                ActionKind::from_name(e.actions[0].kind.name()).expect("kind")
            );
        }
        let e = round_trip_expr("txn.abc~undo");
        assert_eq!(e.actions[0].kind, ActionKind::Undo);
        assert_eq!(e.to_string(), "txn.abc~undo");
        assert_eq!(ActionKind::Verify.to_string(), "~verify");
        assert_eq!(ActionKind::OnFail.name(), "on_fail");
        assert_eq!(ActionKind::DryRun.name(), "dry_run");
        assert_eq!(ActionKind::ALL.len(), 4);
    }

    #[test]
    fn actions_with_arguments_parse_but_do_not_evaluate() {
        let e = round_trip_expr("fs.files~verify(true)");
        let action = &e.actions[0];
        assert_eq!(action.kind, ActionKind::Verify);
        let args = action.args.as_ref().expect("args");
        assert_eq!(args.positional.len(), 1);
        assert_eq!(e.to_string(), "fs.files~verify(true)");
    }

    #[test]
    fn call_slots_parse_but_do_not_evaluate() {
        let p = round_trip_path("fn.take(10)");
        let seg = &p.segments[0];
        assert_eq!(seg.kind, SegmentKind::Key("take".into()));
        let args = seg.call.as_ref().expect("call");
        assert_eq!(args.positional, vec![Literal::Int(10)]);
        assert_eq!(p.to_string(), "fn.take(10)");

        let p = round_trip_path("fn.sort(--reverse, --numeric=true, 5)");
        let args = p.segments[0].call.as_ref().expect("call");
        assert_eq!(args.flags.len(), 2);
        assert_eq!(args.flags[0].name, "reverse");
        assert_eq!(args.flags[0].value, None);
        assert_eq!(args.flags[1].name, "numeric");
        assert_eq!(args.flags[1].value, Some(Literal::Bool(true)));
        assert_eq!(args.positional, vec![Literal::Int(5)]);

        let p = round_trip_path("value.(1, \"x\")");
        assert_eq!(p.segments[0].kind, SegmentKind::Call);
        assert_eq!(p.to_string(), "value.(1, \"x\")");

        let p = round_trip_path("fn.map([1, 2, 3])");
        assert_eq!(
            p.segments[0].call.as_ref().expect("call").positional[0],
            Literal::List(vec![Literal::Int(1), Literal::Int(2), Literal::Int(3)])
        );

        let p = round_trip_path("fn.f({a: 1, b: \"two\"})");
        assert_eq!(
            p.segments[0].call.as_ref().expect("call").positional[0],
            Literal::Map(vec![
                ("a".into(), Literal::Int(1)),
                ("b".into(), Literal::Str("two".into())),
            ])
        );

        let p = round_trip_path("fn.t(literal.x, null, 1.5, -2, 1e3)");
        let args = p.segments[0].call.as_ref().expect("call");
        assert_eq!(args.positional.len(), 5);
        assert!(matches!(args.positional[0], Literal::Cell(_)));
        assert_eq!(args.positional[0].to_string(), "literal.x");
        assert_eq!(args.positional[1], Literal::Null);
        assert_eq!(args.positional[2], Literal::Float(1.5));
        assert_eq!(args.positional[3], Literal::Int(-2));
        assert_eq!(args.positional[4], Literal::Float(1000.0));

        let p = round_trip_path("fn.f()");
        assert!(p.segments[0].call.as_ref().expect("call").is_empty());
    }

    #[test]
    fn whitespace_between_tokens_is_skipped() {
        let e = parse_expr("  env . PATH @ type , @ desc  ").expect("expr");
        assert_eq!(e.path.to_string(), "env.PATH");
        assert_eq!(e.facets.len(), 2);
    }

    fn parse_err(input: &str) -> ParseError {
        match parse_expr(input) {
            Ok(expr) => panic!("`{input}` must fail, parsed {expr}"),
            Err(e) => {
                assert_eq!(e.code(), ErrorCode::Parse);
                e
            }
        }
    }

    #[test]
    fn failures_missing_root_and_structure() {
        assert_eq!(parse_err("").span.start, 0);
        assert_eq!(parse_err("").span.line, 1);
        assert_eq!(parse_err("").span.col, 1);
        assert!(parse_err("  ").message.contains("expected a cell path"));

        let e = parse_err(".foo");
        assert_eq!(e.span.start, 0);
        assert_eq!(e.span.end, 1);
        assert!(e.message.contains("expected a cell path"), "{}", e.message);

        let e = parse_err("123");
        assert_eq!(e.span.start, 0);
        assert!(e.message.contains("expected a cell path"));

        let e = parse_err("env.");
        assert_eq!(e.span.start, 4, "span sits after the dot: {e}");
        assert_eq!(e.span.end, 4);
        assert!(
            e.message.contains("expected a segment after `.`"),
            "{}",
            e.message
        );

        let e = parse_err("env..x");
        assert!(
            e.message.contains("expected a segment after `.`"),
            "{}",
            e.message
        );
        assert_eq!(e.span.start, 4);

        let e = parse_err("env.@type");
        assert_eq!(e.span.start, 4);
        assert!(
            e.message.contains("expected a segment after `.`"),
            "{}",
            e.message
        );

        let e = parse_err("env.PATH garbage");
        assert_eq!(e.span.start, 9);
        assert!(
            e.message.contains("unexpected trailing input"),
            "{}",
            e.message
        );

        let e = parse_err("env.PATH?x");
        assert_eq!(e.span.start, 9);
        assert!(
            e.message.contains("unexpected trailing input"),
            "{}",
            e.message
        );
    }

    #[test]
    fn failures_strings_and_escapes() {
        let e = parse_err(r#"foo."unterminated"#);
        assert_eq!(e.span.start, 4);
        assert_eq!(e.span.end, 17);
        assert!(
            e.message.contains("unterminated string literal"),
            "{}",
            e.message
        );

        let e = parse_err(r#"foo."bad\q""#);
        assert!(e.message.contains("unknown escape `\\q`"), "{}", e.message);
        assert_eq!(e.span.start, 8);
        assert_eq!(e.span.end, 10);

        let e = parse_err(r#"foo."\u{}""#);
        assert!(e.message.contains("1 to 6 hex digits"), "{}", e.message);

        let e = parse_err(r#"foo."\u{zz}""#);
        assert!(e.message.contains("1 to 6 hex digits"), "{}", e.message);

        let e = parse_err(r#"foo."\u{12"#);
        assert!(e.message.contains("expected `}`"), "{}", e.message);

        let e = parse_err(r#"foo."\u{110000}""#);
        assert!(
            e.message.contains("not a Unicode scalar value"),
            "{}",
            e.message
        );

        let e = parse_err(r#"foo."\u12""#);
        assert!(
            e.message.contains("expected `{` after `\\u`"),
            "{}",
            e.message
        );

        let e = parse_err("foo.\"line\nbreak\"");
        assert!(e.message.contains("raw newline"), "{}", e.message);
    }

    #[test]
    fn failures_brackets() {
        let e = parse_err("foo[");
        assert!(
            e.message.contains("expected an integer index"),
            "{}",
            e.message
        );
        assert_eq!(e.span.start, 4);

        let e = parse_err("foo[]");
        assert!(
            e.message.contains("expected an integer index"),
            "{}",
            e.message
        );

        let e = parse_err("foo[abc]");
        assert!(
            e.message.contains("expected an integer index"),
            "{}",
            e.message
        );

        let e = parse_err("foo[1..]");
        assert!(
            e.message.contains("expected an integer index"),
            "{}",
            e.message
        );
        assert_eq!(e.span.start, 7);

        let e = parse_err("foo[1");
        assert!(e.message.contains("expected `]`"), "{}", e.message);

        let e = parse_err("foo[*x]");
        assert!(
            e.message.contains("expected `]` after `*`"),
            "{}",
            e.message
        );

        let e = parse_err("foo[1..2");
        assert!(e.message.contains("expected `]`"), "{}", e.message);

        let e = parse_err("foo[999999999999999999999999]");
        assert!(e.message.contains("out of range"), "{}", e.message);
    }

    #[test]
    fn failures_facets_and_actions() {
        let e = parse_err("env.PATH@");
        assert_eq!(e.span.start, 8);
        assert_eq!(e.span.end, 9);
        assert!(
            e.message.contains("expected a facet name after `@`"),
            "{}",
            e.message
        );

        let e = parse_err("env.PATH@\"unterminated");
        assert!(
            e.message.contains("unterminated string literal"),
            "{}",
            e.message
        );

        let e = parse_err("env.PATH@type,");
        assert!(
            e.message.contains("expected `@facet` after `,`"),
            "{}",
            e.message
        );
        assert_eq!(e.span.start, 13);

        let e = parse_err("env.PATH~refresh");
        assert!(
            e.message.contains("unknown action `~refresh`"),
            "{}",
            e.message
        );
        assert!(e.message.contains("~verify"), "{}", e.message);
        assert_eq!(e.span.start, 9);
        assert_eq!(e.span.end, 16);

        let e = parse_err("env.PATH~");
        assert_eq!(e.span.start, 8);
        assert!(
            e.message.contains("expected an action name after `~`"),
            "{}",
            e.message
        );

        let e = parse_err("fs.~foo");
        assert!(e.message.contains("home segment"), "{}", e.message);

        let e = parse_err("env.PATH@type??");
        assert!(e.message.contains("`?` is already set"), "{}", e.message);
    }

    #[test]
    fn failures_call_args() {
        let e = parse_err("fn.take(10");
        assert!(
            e.message.contains("unterminated argument list"),
            "{}",
            e.message
        );
        assert_eq!(e.span.start, 7);

        let e = parse_err("fn.take(10 20)");
        assert!(e.message.contains("expected `,` or `)`"), "{}", e.message);

        let e = parse_err("fn.take(--)");
        assert!(
            e.message.contains("expected a switch name after `--`"),
            "{}",
            e.message
        );

        let e = parse_err("fn.take([1, 2)");
        assert!(e.message.contains("expected `,` or `]`"), "{}", e.message);

        let e = parse_err("fn.take({a 1})");
        assert!(
            e.message.contains("expected `:` after the map key"),
            "{}",
            e.message
        );

        let e = parse_err("fn.take(99999999999999999999999)");
        assert!(e.message.contains("out of range"), "{}", e.message);
    }

    #[test]
    fn error_spans_carry_line_and_col_for_multiline_input() {
        // `env.PATH` on line 1, then a dot on line 2 with no segment after it.
        let e = parse_err("env.PATH\n.");
        assert_eq!(e.span.line, 2);
        assert_eq!(e.span.col, 2);
        assert_eq!(e.span.start, 10);
        assert!(
            e.message.contains("expected a segment after `.`"),
            "{}",
            e.message
        );

        // A trailing-token error on line 3.
        let e = parse_err("env.PATH\n.\nfoo..bar");
        assert_eq!(e.span.line, 3);
        assert_eq!(e.span.col, 5);
    }

    #[test]
    fn parse_path_rejects_facets_actions_and_trailing_question() {
        assert!(parse_path("env.PATH@type").is_err());
        assert!(parse_path("txn.x~undo").is_err());
        assert!(parse_path("env.PATH@type?").is_err());
        assert!(parse_path("env.PATH").is_ok());
        // A `?` on a segment is part of the path.
        let p = parse_path("shell.default.config?").expect("optional segment");
        assert!(p.segments.last().expect("segment").optional);
    }

    #[test]
    fn facet_requests_parse() {
        let r = parse_facet_request("@value").expect("request");
        assert!(r.path.is_none());
        assert_eq!(r.facets, vec![Facet::Value]);
        assert!(r.wants_value());

        let r = parse_facet_request("@type,@desc").expect("request");
        assert!(r.path.is_none());
        assert_eq!(r.facets, vec![Facet::Type, Facet::Desc]);
        assert!(!r.wants_value());

        let r = parse_facet_request("env.PATH@source").expect("request");
        assert_eq!(r.path.expect("path").to_string(), "env.PATH");
        assert_eq!(r.facets, vec![Facet::Source]);

        let r = parse_facet_request("env.PATH").expect("request");
        assert_eq!(r.path.expect("path").to_string(), "env.PATH");
        assert_eq!(r.facets, vec![Facet::Value]);

        let r = parse_facet_request("env.PATH@type,@desc").expect("request");
        assert_eq!(r.facets, vec![Facet::Type, Facet::Desc]);

        let r = parse_facet_request("fs.\"~/.config\".files[0]@mtime,@size").expect("request");
        assert_eq!(
            r.path.expect("path").to_string(),
            "fs.\"~/.config\".files[0]"
        );
        assert_eq!(r.facets, vec![Facet::Mtime, Facet::Size]);

        let r = FacetRequest::value("env.PATH".parse().expect("path"));
        assert_eq!(r.facets, vec![Facet::Value]);
    }

    #[test]
    fn facet_request_errors() {
        let e = parse_facet_request("").expect_err("empty");
        assert_eq!(e.code(), ErrorCode::Parse);

        let e = parse_facet_request("env.PATH@nope").expect_err("unknown facet");
        assert_eq!(e.code(), ErrorCode::NoFacet);
        match e {
            CodexError::NoFacet { facet, path, hint } => {
                assert_eq!(facet, "nope");
                assert_eq!(path.as_deref(), Some("env.PATH"));
                assert!(hint.is_none() || hint.unwrap().contains('@'));
            }
            other => panic!("expected NoFacet, got {other:?}"),
        }

        // A near miss gets a hint pointing at the real facet.
        match parse_facet_request("@manged_by").expect_err("typo") {
            CodexError::NoFacet { facet, hint, .. } => {
                assert_eq!(facet, "manged_by");
                let hint = hint.expect("hint for a near miss");
                assert!(hint.contains("@managed_by"), "{hint}");
            }
            other => panic!("expected NoFacet, got {other:?}"),
        }

        let e = parse_facet_request("txn.x~undo").expect_err("action in request");
        assert_eq!(e.code(), ErrorCode::Parse);
        assert!(e.to_string().contains("facet request"), "{e}");

        let e = parse_facet_request("env.PATH@type@nope").expect_err("second facet unknown");
        assert_eq!(e.code(), ErrorCode::NoFacet);
    }

    #[test]
    fn cell_path_serde_is_a_string() {
        let path = "fs.\"~/.config\".files[3].size"
            .parse::<CellPath>()
            .expect("path");
        let json = serde_json::to_string(&path).expect("json");
        assert_eq!(json, "\"fs.\\\"~/.config\\\".files[3].size\"");
        let back: CellPath = serde_json::from_str(&json).expect("parse");
        assert_eq!(back, path);
        assert!(serde_json::from_str::<CellPath>("\"not a path!\"").is_err());
    }

    #[test]
    fn from_str_impls() {
        assert_eq!("env.PATH".parse::<CellPath>().expect("path").root, "env");
        assert_eq!(
            "env.PATH@type"
                .parse::<CellExpr>()
                .expect("expr")
                .facets
                .len(),
            1
        );
        assert!("env.".parse::<CellExpr>().is_err());
    }
}
