//! Recursive-descent parser for the Codex language (§8.2 + v3.9 additions).
//!
//! Expressions parse with the normative precedence (low → high): `||`/`|` (bool-or), `&&`/`&`
//! (bool-and), comparisons, `..` ranges, `|>` pipelines, `+ -`, `* / %`, unary, postfix, primary.
//! The parser is depth-counted ([`MAX_DEPTH`] = 64): any nesting past it is an `E_PARSE`
//! "nesting too deep", never a stack overflow; left-associative chains iterate.

use codex_proto::{CodexError, ErrorCode, ErrorPayload, Span};

use crate::ast::*;
use crate::span::LineIndex;
use crate::token::{RawPart, StrTok, Token, TokenKind};

/// Maximum nesting depth of expressions and blocks (INV11's parser bound).
pub const MAX_DEPTH: usize = 64;

pub(crate) struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    src: &'a str,
    li: &'a LineIndex,
    depth: usize,
    redirect_ok: bool,
    /// True while parsing a command statement's argument atoms: `~name` there is a command
    /// action, not the `~action` postfix step.
    no_action_postfix: bool,
    /// True while parsing a command statement's argument expression: a `-` that starts a
    /// valid flag atom ends the current argument expression (the next command argument)
    /// instead of being parsed as subtraction (`dibi bo -co` is two args, fuzz crash 5f0b15d3).
    cmd_arg_expr: bool,
    /// The last primary was a backtick-fenced string (a newline after it is inert before a
    /// continuation operator or postfix step).
    after_fenced: bool,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(tokens: Vec<Token>, src: &'a str, li: &'a LineIndex) -> Self {
        Self {
            tokens,
            pos: 0,
            src,
            li,
            depth: 0,
            redirect_ok: false,
            no_action_postfix: false,
            cmd_arg_expr: false,
            after_fenced: false,
        }
    }

    fn error(&self, message: impl Into<String>, start: u32, end: u32, hint: &str) -> CodexError {
        let (line, col) = self.li.line_col_in(self.src, start);
        let mut payload = ErrorPayload::new(ErrorCode::Parse, message);
        payload.span = Some(Span::new(start, end, line, col));
        payload.hint = Some(hint.to_string());
        CodexError::Coded(payload)
    }

    fn peek(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_n(&self, n: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + n)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_token(&self) -> &Token {
        let index = self.pos.min(self.tokens.len().saturating_sub(1));
        &self.tokens[index]
    }

    fn cur_span(&self) -> (u32, u32) {
        let t = self.peek_token();
        (t.start, t.end)
    }

    fn text_at(&self, token: &Token) -> &'a str {
        self.src
            .get(token.start as usize..token.end as usize)
            .unwrap_or("")
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.pos.min(self.tokens.len() - 1)].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn at(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(self.peek()) == std::mem::discriminant(kind)
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, what: &str, hint: &str) -> Result<Token, CodexError> {
        if self.at(kind) {
            Ok(self.bump())
        } else {
            let (s, e) = self.cur_span();
            let found = self.describe_cur();
            Err(self.error(format!("expected {what}, found {found}"), s, e, hint))
        }
    }

    fn describe_cur(&self) -> String {
        let token = self.peek_token();
        match self.peek() {
            TokenKind::Eof => "end of input".to_string(),
            TokenKind::Newline => "a newline".to_string(),
            _ => format!("`{}`", self.text_at(token)),
        }
    }

    fn span(&self, start: u32, end: u32) -> Span {
        let (line, col) = self.li.line_col_in(self.src, start);
        Span::new(start, end, line, col)
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), TokenKind::Newline) {
            self.bump();
        }
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek(), TokenKind::Newline | TokenKind::Semi) {
            self.bump();
        }
    }

    fn enter(&mut self) -> Result<(), CodexError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            let (s, e) = self.cur_span();
            return Err(self.error(
                "nesting too deep",
                s,
                e,
                &format!(
                    "blocks, parentheses and brackets nest at most {MAX_DEPTH} deep (§8.8; INV11 \
                     parser bound)"
                ),
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    // ------------------------------------------------------------------
    // program and statements
    // ------------------------------------------------------------------

    pub(crate) fn parse_program(&mut self) -> Result<Program, CodexError> {
        let start = self.peek_token().start;
        self.skip_separators();
        let mut stmts = Vec::new();
        while !matches!(self.peek(), TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
            match self.peek() {
                TokenKind::Newline | TokenKind::Semi => self.skip_separators(),
                TokenKind::Eof => break,
                TokenKind::RBrace => {
                    let (s, e) = self.cur_span();
                    return Err(self.error(
                        "unexpected `}`",
                        s,
                        e,
                        "a `}` closes a block that was never opened",
                    ));
                }
                _ => {
                    let (s, e) = self.cur_span();
                    let found = self.describe_cur();
                    return Err(self.error(
                        format!("expected a newline or `;` after a statement, found {found}"),
                        s,
                        e,
                        "statements are separated by a newline or `;`",
                    ));
                }
            }
        }
        let end = self.peek_token().end;
        Ok(Program {
            stmts,
            span: self.span(start, end),
        })
    }

    fn parse_stmt(&mut self) -> Result<Stmt, CodexError> {
        let start = self.peek_token().start;
        match self.peek() {
            TokenKind::KwLet => self.parse_let_stmt(start),
            TokenKind::KwExport => self.parse_export_stmt(start),
            TokenKind::KwFn => {
                if matches!(self.peek_n(1), TokenKind::Dot) {
                    self.parse_simple_stmt(start)
                } else {
                    self.parse_fn(false, start)
                }
            }
            TokenKind::KwIf => self.parse_if(start),
            TokenKind::KwFor => self.parse_for_stmt(start),
            TokenKind::KwWhile => self.parse_while_stmt(start),
            TokenKind::KwMatch => self.parse_match(start),
            TokenKind::KwSet => self.parse_set_stmt(start),
            TokenKind::LBrace => {
                if self.brace_starts_map() {
                    self.parse_simple_stmt(start)
                } else {
                    self.parse_block_stmt(start)
                }
            }
            _ => self.parse_simple_stmt(start),
        }
    }

    fn parse_let_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.bump();
        let name = self.expect_ident("a name after `let`")?;
        self.expect(&TokenKind::Eq, "`=`", "`let name = value`")?;
        let value = self.parse_expr_plain()?;
        let end = value.span.end;
        Ok(Stmt {
            kind: StmtKind::Let { name, value },
            span: self.span(start, end),
        })
    }

    fn parse_export_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.bump();
        if !matches!(self.peek(), TokenKind::KwFn) {
            let (s, e) = self.cur_span();
            return Err(self.error(
                "expected `fn` after `export`",
                s,
                e,
                "`export` only qualifies a function definition: `export fn name() { … }`",
            ));
        }
        self.parse_fn(true, start)
    }

    fn parse_for_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.bump();
        let var = self.expect_ident("a loop variable after `for`")?;
        self.expect(&TokenKind::KwIn, "`in`", "`for x in expr { … }`")?;
        let iter = self.parse_expr_plain()?;
        let body = self.parse_block()?;
        let end = body.span.end;
        Ok(Stmt {
            kind: StmtKind::For { var, iter, body },
            span: self.span(start, end),
        })
    }

    fn parse_while_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.bump();
        let cond = self.parse_expr_plain()?;
        let body = self.parse_block()?;
        let end = body.span.end;
        Ok(Stmt {
            kind: StmtKind::While { cond, body },
            span: self.span(start, end),
        })
    }

    /// The left side of an assignment must be a cell path: a bare name (or `ENV_IDENT`) with
    /// member/index/facet/overlay steps, never a call, literal, lambda, operator or range
    /// (fuzz crash 8d1a593b: a lambda was accepted as an assignment target and the canonical
    /// writer could not re-parse its `target = value`).
    fn is_cellpath(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(_) | ExprKind::EnvRead(_) => true,
            ExprKind::Postfix { base, step } => {
                Self::is_cellpath(base)
                    && matches!(
                        step,
                        Postfix::Member { args: None, .. }
                            | Postfix::Index(_)
                            | Postfix::Overlay(_)
                            | Postfix::Facet(_)
                    )
            }
            _ => false,
        }
    }

    fn check_assign_target(&self, target: &Expr) -> Result<(), CodexError> {
        if Self::is_cellpath(target) {
            Ok(())
        } else {
            Err(self.error(
                "cannot assign to this expression".to_string(),
                target.span.start,
                target.span.end,
                "the left side of an assignment must be a cell path (`name` or `name.path`)",
            ))
        }
    }

    fn parse_set_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.bump();
        let target = self.parse_expr_plain()?;
        self.check_assign_target(&target)?;
        let op = self.parse_assign_op()?;
        let value = self.parse_expr_plain()?;
        let end = value.span.end;
        Ok(Stmt {
            kind: StmtKind::Assign {
                set: true,
                op,
                target,
                value,
            },
            span: self.span(start, end),
        })
    }

    fn parse_block_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        // A block statement (`{ … }` possibly followed by redirects) is an expression
        // statement whose expression is a block (ORD-110 decision: `{` starts a block at
        // statement start, a map literal inside expressions).
        let block = self.parse_block()?;
        let end = block.span.end;
        let expr = Expr {
            kind: ExprKind::Block(block),
            span: self.span(start, end),
        };
        let redirects = self.parse_redirects()?;
        let end = redirects.last().map(|r| r.span.end).unwrap_or(end);
        Ok(Stmt {
            kind: StmtKind::Expr { expr, redirects },
            span: self.span(start, end),
        })
    }

    fn parse_assign_op(&mut self) -> Result<AssignOp, CodexError> {
        let op = match self.peek() {
            TokenKind::Eq => AssignOp::Set,
            TokenKind::PlusEq => AssignOp::Append,
            TokenKind::MinusEq => AssignOp::Remove,
            _ => {
                let (s, e) = self.cur_span();
                return Err(self.error(
                    format!("expected `=`, `+=` or `-=`, found {}", self.describe_cur()),
                    s,
                    e,
                    "an assignment is `[set] cellpath (=|+=|-=) expr`",
                ));
            }
        };
        self.bump();
        Ok(op)
    }

    fn parse_fn(&mut self, export: bool, start: u32) -> Result<Stmt, CodexError> {
        self.expect(
            &TokenKind::KwFn,
            "`fn`",
            "`[export] fn mount.path(params) { … }`",
        )?;
        let first = if matches!(self.peek(), TokenKind::KwFn) {
            self.bump();
            "fn".to_string()
        } else {
            self.expect_ident("a function name after `fn`")?
        };
        let mut path = vec![first];
        while self.eat(&TokenKind::Dot) {
            path.push(self.expect_ident("a path segment after `.`")?);
        }
        self.expect(
            &TokenKind::LParen,
            "`(`",
            "a function definition is `fn name(params) { … }`",
        )?;
        let params = self.parse_params()?;
        self.expect(
            &TokenKind::RParen,
            "`)`",
            "close the parameter list with `)`",
        )?;
        let body = self.parse_block()?;
        let end = body.span.end;
        let (line, _col) = self.li.line_col_in(self.src, start);
        if path.first().is_some_and(|segment| segment == "fn") {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!(
                        "a function cannot be mounted inside the registry namespace: `{}`",
                        path.join(".")
                    ),
                )
                .with_span(self.span(start, end))
                .with_hint("mount onto a graph path (e.g. `fn files.markdowns(...)`); the definition lives under `fn.user.*`"),
            ));
        }
        if nested_same_path(&body, &path) {
            return Err(CodexError::Coded(
                ErrorPayload::new(
                    ErrorCode::Validation,
                    format!(
                        "a function cannot be defined inside itself: `{}`",
                        path.join(".")
                    ),
                )
                .with_span(self.span(start, end))
                .with_hint("a mount path must not contain a definition of the same path"),
            ));
        }
        let doc = self.doc_above(line);
        Ok(Stmt {
            kind: StmtKind::Fn {
                export,
                path,
                params,
                body,
                doc,
            },
            span: self.span(start, end),
        })
    }

    /// Collect consecutive `#:` doc-comment lines directly above `line` (1-indexed) and join
    /// them with spaces; ordinary `#` comments and blank lines stop the scan.
    fn doc_above(&self, line: u32) -> Option<String> {
        let lines: Vec<&str> = self.src.lines().collect();
        let mut index = line.saturating_sub(1) as usize;
        let mut parts: Vec<String> = Vec::new();
        while index > 0 {
            index -= 1;
            let Some(raw) = lines.get(index) else {
                break;
            };
            let trimmed = raw.trim_start();
            if let Some(rest) = trimmed.strip_prefix("#:") {
                let text = rest.trim();
                if !text.is_empty() {
                    parts.push(text.to_string());
                }
            } else {
                break;
            }
        }
        parts.reverse();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" "))
        }
    }

    fn parse_if(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.expect(&TokenKind::KwIf, "`if`", "`if cond { … }`")?;
        let cond = self.parse_expr_plain()?;
        let then_block = self.parse_block()?;
        let mut end = then_block.span.end;
        let else_branch = if self.eat(&TokenKind::KwElse) {
            if matches!(self.peek(), TokenKind::KwIf) {
                let if_start = self.peek_token().start;
                let nested = self.parse_if(if_start)?;
                end = nested.span.end;
                Some(ElseBranch::If(Box::new(nested)))
            } else {
                let block = self.parse_block()?;
                end = block.span.end;
                Some(ElseBranch::Block(block))
            }
        } else {
            None
        };
        Ok(Stmt {
            kind: StmtKind::If {
                cond,
                then_block,
                else_branch,
            },
            span: self.span(start, end),
        })
    }

    fn parse_match(&mut self, start: u32) -> Result<Stmt, CodexError> {
        self.expect(
            &TokenKind::KwMatch,
            "`match`",
            "`match expr { pat => body }`",
        )?;
        let scrutinee = self.parse_expr_plain()?;
        self.expect(
            &TokenKind::LBrace,
            "`{`",
            "a match is `match expr { pattern => body … }`",
        )?;
        let mut arms = Vec::new();
        loop {
            self.skip_match_seps();
            if matches!(self.peek(), TokenKind::RBrace) {
                break;
            }
            if matches!(self.peek(), TokenKind::Eof) {
                let (s, e) = self.cur_span();
                return Err(self.error(
                    "unterminated `match` block",
                    s,
                    e,
                    "close the match with `}`",
                ));
            }
            let arm_start = self.peek_token().start;
            let pattern = self.parse_pattern()?;
            self.skip_newlines();
            self.expect(
                &TokenKind::Arrow,
                "`=>`",
                "a match arm is `pattern => body`",
            )?;
            self.skip_newlines();
            let body = if matches!(self.peek(), TokenKind::LBrace) && !self.brace_starts_map() {
                BlockOrExpr::Block(self.parse_block()?)
            } else {
                BlockOrExpr::Expr(self.parse_expr_plain()?)
            };
            let end = match &body {
                BlockOrExpr::Expr(expr) => expr.span.end,
                BlockOrExpr::Block(block) => block.span.end,
            };
            arms.push(MatchArm {
                pattern,
                body,
                span: self.span(arm_start, end),
            });
            if matches!(self.peek(), TokenKind::Comma | TokenKind::Semi) {
                self.bump();
            }
        }
        let close = self.expect(&TokenKind::RBrace, "`}`", "close the match with `}`")?;
        Ok(Stmt {
            kind: StmtKind::Match { scrutinee, arms },
            span: self.span(start, close.end),
        })
    }

    fn skip_match_seps(&mut self) {
        while matches!(self.peek(), TokenKind::Newline | TokenKind::Semi) {
            self.bump();
        }
    }

    /// `{ key: …` (identifier or string followed by `:`) is a map literal, not a block.
    fn brace_starts_map(&self) -> bool {
        matches!(self.peek(), TokenKind::LBrace)
            && matches!(self.peek_n(1), TokenKind::Ident(_) | TokenKind::Str(_))
            && matches!(self.peek_n(2), TokenKind::Colon)
    }

    fn parse_pattern(&mut self) -> Result<Pattern, CodexError> {
        let start = self.peek_token().start;
        match self.peek() {
            TokenKind::Ident(name) if name == "_" => {
                self.bump();
                if matches!(self.peek(), TokenKind::KwIf) {
                    self.bump();
                    let guard = self.parse_expr_plain()?;
                    let end = guard.span.end;
                    return Ok(Pattern {
                        kind: PatternKind::WildcardIf(Box::new(guard)),
                        span: self.span(start, end),
                    });
                }
                let end = self.tokens[self.pos.saturating_sub(1)].end;
                Ok(Pattern {
                    kind: PatternKind::Bind("_".to_string()),
                    span: self.span(start, end),
                })
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                let token = self.bump();
                Ok(Pattern {
                    kind: PatternKind::Bind(name),
                    span: self.span(token.start, token.end),
                })
            }
            TokenKind::Minus => {
                self.bump();
                let token = self.bump();
                let raw = format!("-{}", self.text_at(&token));
                if !matches!(token.kind, TokenKind::Number(_)) {
                    return Err(self.error(
                        "expected a numeric literal after `-` in a pattern",
                        token.start,
                        token.end,
                        "a pattern is a literal, an identifier, `_` or `_ if expr`",
                    ));
                }
                Ok(Pattern {
                    kind: PatternKind::Literal(Literal::Number(raw)),
                    span: self.span(start, token.end),
                })
            }
            TokenKind::Str(_) => {
                let token = self.bump();
                let TokenKind::Str(StrTok {
                    raw,
                    fenced: _,
                    parts,
                }) = token.kind.clone()
                else {
                    unreachable!("checked above")
                };
                let lit = StrLit {
                    raw,
                    parts: self.convert_parts(parts)?,
                };
                Ok(Pattern {
                    kind: PatternKind::Str(lit),
                    span: self.span(token.start, token.end),
                })
            }
            TokenKind::True | TokenKind::False => {
                let flag = matches!(self.peek(), TokenKind::True);
                let token = self.bump();
                Ok(Pattern {
                    kind: PatternKind::Literal(Literal::Bool(flag)),
                    span: self.span(token.start, token.end),
                })
            }
            TokenKind::Null => {
                let token = self.bump();
                Ok(Pattern {
                    kind: PatternKind::Literal(Literal::Null),
                    span: self.span(token.start, token.end),
                })
            }
            TokenKind::Regex(_)
            | TokenKind::Glob(_)
            | TokenKind::Number(_)
            | TokenKind::Size(_)
            | TokenKind::Duration(_)
            | TokenKind::Percent(_) => {
                let token = self.bump();
                let lit = match token.kind {
                    TokenKind::Regex(pattern) => Literal::Regex(pattern),
                    TokenKind::Glob(pattern) => Literal::Glob(pattern),
                    TokenKind::Number(raw) => Literal::Number(raw),
                    TokenKind::Size(raw) => Literal::Size(raw),
                    TokenKind::Duration(raw) => Literal::Duration(raw),
                    TokenKind::Percent(raw) => Literal::Percent(raw),
                    _ => unreachable!("matched above"),
                };
                Ok(Pattern {
                    kind: PatternKind::Literal(lit),
                    span: self.span(token.start, token.end),
                })
            }
            _ => {
                let (s, e) = self.cur_span();
                Err(self.error(
                    format!("expected a pattern, found {}", self.describe_cur()),
                    s,
                    e,
                    "a pattern is a literal, an identifier, `_` or `_ if expr`",
                ))
            }
        }
    }

    /// Expression statements, assignments without `set`, and command statements.
    fn parse_simple_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        if self.is_cmd_stmt() {
            return self.parse_cmd_stmt(start);
        }
        let saved = self.redirect_ok;
        self.redirect_ok = true;
        let lhs = self.parse_expr();
        self.redirect_ok = saved;
        let lhs = lhs?;
        if matches!(
            self.peek(),
            TokenKind::Eq | TokenKind::PlusEq | TokenKind::MinusEq
        ) {
            self.check_assign_target(&lhs)?;
            let op = self.parse_assign_op()?;
            let value = self.parse_expr_plain()?;
            let end = value.span.end;
            return Ok(Stmt {
                kind: StmtKind::Assign {
                    set: false,
                    op,
                    target: lhs,
                    value,
                },
                span: self.span(start, end),
            });
        }
        let redirects = self.parse_redirects()?;
        let end = redirects.last().map(|r| r.span.end).unwrap_or(lhs.span.end);
        Ok(Stmt {
            kind: StmtKind::Expr {
                expr: lhs,
                redirects,
            },
            span: self.span(start, end),
        })
    }

    /// A command statement starts with a verb identifier followed by an argument atom
    /// (D-2: statement start only). A `-` only starts a command argument when it is a flag
    /// (`-la`, `--json`): `a - b` and `a - (b)` stay arithmetic expressions.
    fn is_cmd_stmt(&self) -> bool {
        let TokenKind::Ident(_) = self.peek() else {
            return false;
        };
        match self.peek_n(1) {
            TokenKind::Minus => self.flag_scan(self.pos + 1).is_some(),
            TokenKind::Ident(_)
            | TokenKind::EnvIdent(_)
            | TokenKind::Number(_)
            | TokenKind::Size(_)
            | TokenKind::Duration(_)
            | TokenKind::Percent(_)
            | TokenKind::Str(_)
            | TokenKind::Glob(_)
            | TokenKind::Regex(_)
            | TokenKind::True
            | TokenKind::False
            | TokenKind::Null => true,
            _ => false,
        }
    }

    /// A flag-like atom starting at token `index` (`-l`, `-la`, `--json`, `-n5`, `--opt=v`):
    /// a `-` immediately followed by an ASCII letter, or `--` followed by an alphanumeric,
    /// extending through `[-A-Za-z0-9_.=]`, whose span is exactly covered by adjacent tokens.
    /// Returns the byte end and the token index after it.
    fn flag_scan(&self, index: usize) -> Option<(usize, usize)> {
        let token = self.tokens.get(index)?;
        if !matches!(token.kind, TokenKind::Minus) {
            return None;
        }
        let start = token.start as usize;
        let rest = self.src.get(start..).unwrap_or("");
        let bytes = rest.as_bytes();
        let is_flag = (bytes.len() >= 2 && bytes[0] == b'-' && bytes[1].is_ascii_alphabetic())
            || (bytes.len() >= 3
                && bytes[0] == b'-'
                && bytes[1] == b'-'
                && bytes[2].is_ascii_alphanumeric());
        if !is_flag {
            return None;
        }
        let mut end = start + 1;
        while let Some(b) = self.src.as_bytes().get(end) {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'=') {
                end += 1;
            } else {
                break;
            }
        }
        let mut scan = index;
        let mut covered = token.start;
        while covered < (end as u32) {
            let tok = self.tokens.get(scan)?;
            if tok.start != covered {
                return None;
            }
            // A flag is made of name-like lexemes only: `-la`, `--json`, `-n5`, `--opt=v`.
            // Keywords and other token kinds mean the text is an expression (`-true` is unary
            // negation of `true`, not a flag).
            if !matches!(
                tok.kind,
                TokenKind::Minus | TokenKind::Ident(_) | TokenKind::Eq | TokenKind::Number(_)
            ) {
                return None;
            }
            covered = tok.end;
            scan += 1;
            if covered > end as u32 {
                return None;
            }
        }
        if covered != end as u32 {
            return None;
        }
        Some((end, scan))
    }

    fn parse_cmd_stmt(&mut self, start: u32) -> Result<Stmt, CodexError> {
        let verb = self.expect_ident("a command name")?;
        if let Some(hint) = reserved_construct(&verb) {
            let (s, e) = self.cur_span();
            return Err(self.error(
                format!("`{verb}` is not part of the Codex language grammar"),
                start,
                e.max(s),
                hint,
            ));
        }
        let mut args = Vec::new();
        let mut actions = Vec::new();
        loop {
            // After a backtick-fenced string the closing fence ends its line. A single newline
            // is a continuation of this command (next argument or action); a blank line or the
            // end of input ends the statement. The canonical writer emits exactly that shape:
            // fence newline, continuation on the next line, blank line between statements.
            if self.after_fenced {
                self.after_fenced = false;
                if matches!(self.peek(), TokenKind::Newline) {
                    let save = self.pos;
                    self.bump();
                    if matches!(self.peek(), TokenKind::Newline) {
                        self.pos = save;
                        break;
                    }
                }
            }
            match self.peek() {
                TokenKind::Newline | TokenKind::Semi | TokenKind::Eof | TokenKind::RBrace => break,
                TokenKind::Tilde => {
                    let action_start = self.peek_token().start;
                    self.bump();
                    let name = self.expect_ident("an action name after `~`")?;
                    let call_args = if matches!(self.peek(), TokenKind::LParen) {
                        Some(self.parse_call_args()?)
                    } else {
                        None
                    };
                    let end = self.tokens[self.pos.saturating_sub(1)].end;
                    actions.push(Action {
                        name,
                        args: call_args,
                        span: self.span(action_start, end),
                    });
                }
                TokenKind::Gt
                | TokenKind::GtGt
                | TokenKind::BangGt
                | TokenKind::BangGtGt
                | TokenKind::ColonGt
                | TokenKind::ColonGtGt
                | TokenKind::Lt => break,
                TokenKind::At => break,
                _ => {
                    let saved_no_action = self.no_action_postfix;
                    let saved_cmd_arg = self.cmd_arg_expr;
                    self.no_action_postfix = true;
                    self.cmd_arg_expr = true;
                    let arg = self.parse_arg_atom(false);
                    self.no_action_postfix = saved_no_action;
                    self.cmd_arg_expr = saved_cmd_arg;
                    args.push(arg?);
                }
            }
        }
        let redirects = self.parse_redirects()?;
        let end = redirects
            .last()
            .map(|r| r.span.end)
            .or_else(|| actions.last().map(|a| a.span.end))
            .or_else(|| args.last().map(|a| a.span.end))
            .unwrap_or(start + verb.len() as u32);
        Ok(Stmt {
            kind: StmtKind::Cmd {
                verb,
                args,
                actions,
                redirects,
            },
            span: self.span(start, end),
        })
    }

    fn parse_redirects(&mut self) -> Result<Vec<Redirect>, CodexError> {
        let mut redirects = Vec::new();
        loop {
            let kind = match self.peek() {
                TokenKind::Gt => RedirectKind::Stdout,
                TokenKind::GtGt => RedirectKind::StdoutAppend,
                TokenKind::BangGt => RedirectKind::Stderr,
                TokenKind::BangGtGt => RedirectKind::StderrAppend,
                TokenKind::ColonGt => RedirectKind::Both,
                TokenKind::ColonGtGt => RedirectKind::BothAppend,
                TokenKind::Lt => RedirectKind::Stdin,
                _ => break,
            };
            let op = self.bump();
            let target = self.parse_unary_plain()?;
            let end = target.span.end;
            redirects.push(Redirect {
                kind,
                target,
                span: self.span(op.start, end),
            });
        }
        Ok(redirects)
    }

    fn expect_name(&mut self, what: &str) -> Result<String, CodexError> {
        match self.peek().clone() {
            TokenKind::Ident(name) | TokenKind::EnvIdent(name) => {
                self.bump();
                Ok(name)
            }
            other => {
                if let Some(name) = keyword_name(&other) {
                    self.bump();
                    Ok(name)
                } else {
                    let (s, e) = self.cur_span();
                    let found = self.describe_cur();
                    Err(self.error(
                        format!("expected {what}, found {found}"),
                        s,
                        e,
                        "identifiers start with a letter or `_`",
                    ))
                }
            }
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, CodexError> {
        match self.peek().clone() {
            TokenKind::Ident(name) => {
                self.bump();
                Ok(name)
            }
            _ => {
                let (s, e) = self.cur_span();
                let found = self.describe_cur();
                Err(self.error(
                    format!("expected {what}, found {found}"),
                    s,
                    e,
                    "identifiers start with a letter or `_`",
                ))
            }
        }
    }

    fn parse_block(&mut self) -> Result<Block, CodexError> {
        let open = self.expect(&TokenKind::LBrace, "`{`", "a block is `{ stmt … }`")?;
        self.enter()?;
        self.skip_separators();
        let mut stmts = Vec::new();
        while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
            match self.peek() {
                TokenKind::Newline | TokenKind::Semi => self.skip_separators(),
                TokenKind::RBrace => break,
                _ => {
                    let (s, e) = self.cur_span();
                    let found = self.describe_cur();
                    self.leave();
                    return Err(self.error(
                        format!("expected a newline, `;` or `}}` after a statement, found {found}"),
                        s,
                        e,
                        "statements are separated by a newline or `;`",
                    ));
                }
            }
        }
        let close = self.expect(&TokenKind::RBrace, "`}`", "close the block with `}`")?;
        self.leave();
        Ok(Block {
            stmts,
            span: self.span(open.start, close.end),
        })
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, CodexError> {
        let mut params = Vec::new();
        self.skip_newlines();
        if matches!(self.peek(), TokenKind::RParen) {
            return Ok(params);
        }
        loop {
            self.skip_newlines();
            let token = self.peek_token().clone();
            let name = self.expect_ident("a parameter name")?;
            let mut end = token.end;
            let annotation = if self.eat(&TokenKind::Colon) {
                let type_start = self.peek_token().start;
                let mut type_end = type_start;
                let mut depth = 0usize;
                loop {
                    match self.peek() {
                        TokenKind::Comma | TokenKind::RParen | TokenKind::Eq if depth == 0 => {
                            break;
                        }
                        TokenKind::Newline => break,
                        TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                            depth += 1;
                            type_end = self.peek_token().end;
                            self.bump();
                        }
                        TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace
                            if depth > 0 =>
                        {
                            depth -= 1;
                            type_end = self.peek_token().end;
                            self.bump();
                        }
                        TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => break,
                        TokenKind::Eof => break,
                        _ => {
                            type_end = self.peek_token().end;
                            self.bump();
                        }
                    }
                }
                let text = self
                    .src
                    .get(type_start as usize..type_end as usize)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if text.is_empty() {
                    let (s, e) = self.cur_span();
                    return Err(self.error(
                        "expected a type annotation after `:`".to_string(),
                        s,
                        e,
                        "a parameter type is written `name: Type`, e.g. `dir: ExistingPath{dir}`",
                    ));
                }
                end = type_end;
                Some(text)
            } else {
                None
            };
            let default = if self.eat(&TokenKind::Eq) {
                let value = self.parse_expr_plain()?;
                end = value.span.end;
                Some(value)
            } else {
                None
            };
            params.push(Param {
                name,
                annotation,
                default,
                span: self.span(token.start, end),
            });
            self.skip_newlines();
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(params)
    }

    // ------------------------------------------------------------------
    // expressions
    // ------------------------------------------------------------------

    fn parse_expr_plain(&mut self) -> Result<Expr, CodexError> {
        let saved = self.redirect_ok;
        self.redirect_ok = false;
        let result = self.parse_expr();
        self.redirect_ok = saved;
        result
    }

    fn parse_unary_plain(&mut self) -> Result<Expr, CodexError> {
        let saved = self.redirect_ok;
        self.redirect_ok = false;
        let result = self.parse_unary();
        self.redirect_ok = saved;
        result
    }

    fn parse_expr(&mut self) -> Result<Expr, CodexError> {
        self.enter()?;
        let result = self.parse_expr_body();
        self.leave();
        result
    }

    #[inline(always)]
    fn parse_expr_body(&mut self) -> Result<Expr, CodexError> {
        if let Some(expr) = self.try_lambda()? {
            return Ok(expr);
        }
        self.parse_bp(0)
    }

    fn try_lambda(&mut self) -> Result<Option<Expr>, CodexError> {
        if let TokenKind::Ident(name) = self.peek().clone()
            && matches!(self.peek_n(1), TokenKind::Arrow)
        {
            let start = self.peek_token().start;
            let ident_token = self.bump();
            self.bump(); // =>
            let param = Param {
                name,
                annotation: None,
                default: None,
                span: self.span(ident_token.start, ident_token.end),
            };
            let body = self.parse_expr()?;
            let end = body.span.end;
            return Ok(Some(Expr {
                kind: ExprKind::Lambda {
                    params: vec![param],
                    body: Box::new(body),
                },
                span: self.span(start, end),
            }));
        }
        if matches!(self.peek(), TokenKind::LParen) && self.paren_followed_by_arrow() {
            let start = self.peek_token().start;
            self.bump(); // (
            let params = self.parse_params()?;
            self.expect(
                &TokenKind::RParen,
                "`)`",
                "close the lambda parameters with `)`",
            )?;
            self.expect(&TokenKind::Arrow, "`=>`", "a lambda is `(params) => expr`")?;
            let body = self.parse_expr()?;
            let end = body.span.end;
            return Ok(Some(Expr {
                kind: ExprKind::Lambda {
                    params,
                    body: Box::new(body),
                },
                span: self.span(start, end),
            }));
        }
        Ok(None)
    }

    /// Whether the `(` at the cursor closes before `=>` (so it is a lambda parameter list).
    fn paren_followed_by_arrow(&self) -> bool {
        let mut depth = 0usize;
        let mut i = self.pos;
        while let Some(token) = self.tokens.get(i) {
            match token.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(
                            self.tokens.get(i + 1).map(|t| &t.kind),
                            Some(TokenKind::Arrow)
                        );
                    }
                }
                TokenKind::Eof => return false,
                _ => {}
            }
            i += 1;
        }
        false
    }

    /// Binding powers for the Pratt loop: `||`/`|` 1, `&&`/`&` 2, comparisons 3, `..` 4,
    /// `|>` 5, `+ -` 6, `* / %` 7; unary 8 and postfix 9 live in `parse_unary`/`parse_postfix`.
    fn parse_bp(&mut self, min_bp: u8) -> Result<Expr, CodexError> {
        let mut lhs = self.parse_unary()?;
        let mut extra = 0usize;
        loop {
            // At statement level `>` / `<` begin a redirect rather than a comparison.
            if self.redirect_ok && matches!(self.peek(), TokenKind::Gt | TokenKind::Lt) {
                break;
            }
            // In a command argument expression a `-` starting a flag atom is the next argument.
            if self.cmd_arg_expr
                && matches!(self.peek(), TokenKind::Minus)
                && self.flag_scan(self.pos).is_some()
            {
                break;
            }
            // A newline after a fenced string is inert when a continuation operator follows.
            if self.after_fenced {
                if matches!(self.peek(), TokenKind::Newline) {
                    let save = self.pos;
                    while matches!(self.peek(), TokenKind::Newline) {
                        self.bump();
                    }
                    let continues = !(self.redirect_ok
                        && matches!(self.peek(), TokenKind::Gt | TokenKind::Lt))
                        && (matches!(self.peek(), TokenKind::DotDot)
                            || infix_op(self.peek()).is_some());
                    if !continues {
                        self.pos = save;
                    }
                }
                self.after_fenced = false;
            }
            if matches!(self.peek(), TokenKind::DotDot) {
                let prec = 4u8;
                if prec < min_bp {
                    break;
                }
                let start = lhs.span.start;
                let op_token = self.bump();
                let end = if self.starts_operand() {
                    Some(Box::new(self.parse_bp(5)?))
                } else {
                    None
                };
                let end_offset = end.as_ref().map(|e| e.span.end).unwrap_or(op_token.end);
                lhs = Expr {
                    kind: ExprKind::Range {
                        start: Some(Box::new(lhs)),
                        end,
                    },
                    span: self.span(start, end_offset),
                };
                extra += 1;
                self.enter()?;
                continue;
            }
            let Some((op, prec)) = infix_op(self.peek()) else {
                break;
            };
            if prec < min_bp {
                break;
            }
            self.bump();
            let rhs = self.parse_bp(prec + 1)?;
            lhs = binary(op, lhs, rhs, self);
            extra += 1;
            self.enter()?;
        }
        for _ in 0..extra {
            self.leave();
        }
        Ok(lhs)
    }

    fn starts_operand(&self) -> bool {
        matches!(
            self.peek(),
            TokenKind::Ident(_)
                | TokenKind::EnvIdent(_)
                | TokenKind::Number(_)
                | TokenKind::Size(_)
                | TokenKind::Duration(_)
                | TokenKind::Percent(_)
                | TokenKind::Str(_)
                | TokenKind::Glob(_)
                | TokenKind::Regex(_)
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Null
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::Bang
                | TokenKind::Minus
                | TokenKind::DotDot
        )
    }
    #[inline(always)]
    fn parse_unary(&mut self) -> Result<Expr, CodexError> {
        // A prefix range (`..x`, `..`) is an operand, not a postfix base: `..x.y` is
        // `..(x.y)` and `...` cannot take a member step (fuzz crash 16d249e2, ORD-110).
        if matches!(self.peek(), TokenKind::DotDot) {
            return self.parse_range_prefix();
        }
        let mut ops: Vec<(UnaryOp, u32)> = Vec::new();
        loop {
            match self.peek() {
                TokenKind::Bang => {
                    self.enter()?;
                    let token = self.bump();
                    ops.push((UnaryOp::Not, token.start));
                }
                TokenKind::Minus => {
                    self.enter()?;
                    let token = self.bump();
                    ops.push((UnaryOp::Neg, token.start));
                }
                _ => break,
            }
        }
        let count = ops.len();
        let mut expr = self.parse_postfix()?;
        for (op, start) in ops.into_iter().rev() {
            let end = expr.span.end;
            expr = Expr {
                kind: ExprKind::Unary {
                    op,
                    expr: Box::new(expr),
                },
                span: self.span(start, end),
            };
        }
        for _ in 0..count {
            self.leave();
        }
        Ok(expr)
    }

    #[inline(always)]
    /// Whether the current token continues a postfix chain. In a command argument a `[…]`
    /// index must be adjacent to the base (a spaced `[…]` is the next argument, e.g. a list),
    /// and `~` is a command action unless `no_action_postfix` is cleared.
    fn at_postfix_step(&self) -> bool {
        let bracket = matches!(self.peek(), TokenKind::LBracket)
            && (!self.cmd_arg_expr
                || self.peek_token().start == self.tokens[self.pos.saturating_sub(1)].end);
        matches!(self.peek(), TokenKind::Dot | TokenKind::At)
            || bracket
            || (matches!(self.peek(), TokenKind::Tilde) && !self.no_action_postfix)
    }

    fn parse_postfix(&mut self) -> Result<Expr, CodexError> {
        let mut expr = self.parse_primary()?;
        let mut steps = 0usize;
        loop {
            if self.after_fenced && matches!(self.peek(), TokenKind::Newline) {
                let save = self.pos;
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let continues = matches!(
                    self.peek(),
                    TokenKind::Dot | TokenKind::At | TokenKind::LBracket
                ) || (matches!(self.peek(), TokenKind::Tilde)
                    && !self.no_action_postfix);
                if !continues {
                    self.pos = save;
                    break;
                }
            }
            if !self.at_postfix_step() {
                break;
            }
            self.after_fenced = false;
            self.enter()?;
            steps += 1;
            expr = self.parse_one_step(expr)?;
        }
        for _ in 0..steps {
            self.leave();
        }
        Ok(expr)
    }

    fn parse_one_step(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        match self.peek() {
            TokenKind::Dot => self.step_dot(expr),
            TokenKind::At => self.step_facet(expr),
            TokenKind::Tilde => self.step_action(expr),
            _ => self.step_bracket(expr),
        }
    }

    fn step_dot(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        self.bump();
        match self.peek().clone() {
            TokenKind::LParen => {
                let args = self.parse_call_args()?;
                let end = self.tokens[self.pos.saturating_sub(1)].end;
                let span = self.span(expr.span.start, end);
                Ok(Expr {
                    kind: ExprKind::Postfix {
                        base: Box::new(expr),
                        step: Postfix::Apply(args),
                    },
                    span,
                })
            }
            _ => {
                if matches!(self.peek(), TokenKind::Str(_)) {
                    let token = self.bump();
                    let name = self.plain_string(&token, "a member name")?;
                    self.finish_member(expr, name, token.end)
                } else {
                    let Some(name) = self.peek_member_name() else {
                        let (s, e) = self.cur_span();
                        return Err(self.error(
                            format!(
                                "expected a member name after `.`, found {}",
                                self.describe_cur()
                            ),
                            s,
                            e,
                            "postfix steps are `.name`, `.name(args)`, `.(args)`, `@facet`, `~action`, `[brackets]`",
                        ));
                    };
                    let token = self.bump();
                    self.finish_member(expr, name, token.end)
                }
            }
        }
    }

    fn finish_member(
        &mut self,
        expr: Expr,
        name: String,
        name_end: u32,
    ) -> Result<Expr, CodexError> {
        // A `.name(args)` call needs the `(` adjacent in a command argument so a following
        // parenthesised argument is not swallowed as call arguments (`jzz.z (..)` stays two
        // arguments; fuzz crash 9463026e). Elsewhere whitespace is not significant.
        let args = if matches!(self.peek(), TokenKind::LParen)
            && (!self.cmd_arg_expr || self.peek_token().start == name_end)
        {
            Some(self.parse_call_args()?)
        } else {
            None
        };
        let end = self.tokens[self.pos.saturating_sub(1)].end;
        let span = self.span(expr.span.start, end);
        Ok(Expr {
            kind: ExprKind::Postfix {
                base: Box::new(expr),
                step: Postfix::Member { name, args },
            },
            span,
        })
    }

    /// The name that may follow `.`: an identifier, an ENV_IDENT (e.g. `env.FOO`), a keyword
    /// used as a name, or a string literal (handled by the caller).
    fn peek_member_name(&self) -> Option<String> {
        match self.peek() {
            TokenKind::Ident(name) | TokenKind::EnvIdent(name) => Some(name.clone()),
            other => keyword_name(other),
        }
    }

    fn step_facet(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        self.bump();
        let facet = match self.peek().clone() {
            TokenKind::Ident(name) | TokenKind::EnvIdent(name) => {
                self.bump();
                FacetName::Name(name)
            }
            TokenKind::Str(_) => {
                let token = self.bump();
                FacetName::Str(self.plain_string(&token, "a facet name")?)
            }
            other => {
                if let Some(name) = keyword_name(&other) {
                    self.bump();
                    FacetName::Name(name)
                } else {
                    let (s, e) = self.cur_span();
                    return Err(self.error(
                        format!(
                            "expected a facet name after `@`, found {}",
                            self.describe_cur()
                        ),
                        s,
                        e,
                        "a facet is `@ident` or `@\"str\"`",
                    ));
                }
            }
        };
        let end = self.tokens[self.pos.saturating_sub(1)].end;
        let span = self.span(expr.span.start, end);
        Ok(Expr {
            kind: ExprKind::Postfix {
                base: Box::new(expr),
                step: Postfix::Facet(facet),
            },
            span,
        })
    }

    fn step_action(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        self.bump();
        let name = self.expect_name("an action name after `~`")?;
        let args = if matches!(self.peek(), TokenKind::LParen) {
            Some(self.parse_call_args()?)
        } else {
            None
        };
        let end = self.tokens[self.pos.saturating_sub(1)].end;
        let span = self.span(expr.span.start, end);
        Ok(Expr {
            kind: ExprKind::Postfix {
                base: Box::new(expr),
                step: Postfix::Action { name, args },
            },
            span,
        })
    }

    fn step_bracket(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        self.bump();
        let is_overlay = matches!(self.peek(), TokenKind::EnvIdent(_))
            && matches!(
                self.peek_n(1),
                TokenKind::Eq | TokenKind::Comma | TokenKind::RBracket
            );
        if is_overlay {
            return self.step_overlay(expr);
        }
        let saved = self.redirect_ok;
        let saved_cmd_arg = self.cmd_arg_expr;
        self.redirect_ok = false;
        self.cmd_arg_expr = false;
        let index = self.parse_expr();
        self.redirect_ok = saved;
        self.cmd_arg_expr = saved_cmd_arg;
        let index = index?;
        let close = self.expect(&TokenKind::RBracket, "`]`", "close the index with `]`")?;
        let span = self.span(expr.span.start, close.end);
        Ok(Expr {
            kind: ExprKind::Postfix {
                base: Box::new(expr),
                step: Postfix::Index(Box::new(index)),
            },
            span,
        })
    }

    fn step_overlay(&mut self, expr: Expr) -> Result<Expr, CodexError> {
        let mut binds = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek(), TokenKind::RBracket) {
                break;
            }
            let token = self.peek_token().clone();
            let TokenKind::EnvIdent(name) = self.peek().clone() else {
                let (s, e) = self.cur_span();
                return Err(self.error(
                    format!(
                        "expected an ENV_IDENT in an overlay, found {}",
                        self.describe_cur()
                    ),
                    s,
                    e,
                    "an overlay is `[FOO, BAR=expr, …]`",
                ));
            };
            self.bump();
            let mut end = token.end;
            let value = if self.eat(&TokenKind::Eq) {
                let value = self.parse_expr_plain()?;
                end = value.span.end;
                Some(value)
            } else {
                None
            };
            binds.push(EnvBind {
                name,
                value,
                span: self.span(token.start, end),
            });
            self.skip_newlines();
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let close = self.expect(&TokenKind::RBracket, "`]`", "close the overlay with `]`")?;
        let span = self.span(expr.span.start, close.end);
        Ok(Expr {
            kind: ExprKind::Postfix {
                base: Box::new(expr),
                step: Postfix::Overlay(binds),
            },
            span,
        })
    }

    fn parse_call_args(&mut self) -> Result<Vec<Arg>, CodexError> {
        self.expect(&TokenKind::LParen, "`(`", "a call has `(args)`")?;
        let saved = self.redirect_ok;
        let saved_cmd_arg = self.cmd_arg_expr;
        self.redirect_ok = false;
        self.cmd_arg_expr = false;
        self.skip_newlines();
        let mut args = Vec::new();
        if matches!(self.peek(), TokenKind::RParen) {
            self.bump();
            self.redirect_ok = saved;
            self.cmd_arg_expr = saved_cmd_arg;
            return Ok(args);
        }
        loop {
            self.skip_newlines();
            if matches!(self.peek(), TokenKind::RParen) {
                break;
            }
            args.push(self.parse_arg_atom(true)?);
            self.skip_newlines();
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.skip_newlines();
        let close = self.expect(
            &TokenKind::RParen,
            "`)`",
            "close the argument list with `)`",
        );
        self.redirect_ok = saved;
        self.cmd_arg_expr = saved_cmd_arg;
        close?;
        Ok(args)
    }

    fn parse_arg_atom(&mut self, full: bool) -> Result<Arg, CodexError> {
        // Command argument atoms: a leading flag is always an atom (the command grammar has
        // separate arg atoms). Call arguments are full expressions (§8.2: `ident "(" args ")"`,
        // args are exprs); a flag atom `-l`/`--json` is only taken when the whole argument is the
        // flag, i.e. `,` or `)` (optionally after newlines) ends the list element. Otherwise
        // `-true |> f(0)` or `-x |> g` is a full expression (CI counterexample
        // `set env.FOO = f(-true |> f(0))`; T110c).
        if full
            && let TokenKind::Ident(name) = self.peek().clone()
            && matches!(self.peek_n(1), TokenKind::Eq)
        {
            let start = self.peek_token().start;
            self.bump();
            self.bump();
            let value = self.parse_expr_plain()?;
            let end = value.span.end;
            return Ok(Arg {
                kind: ArgKind::Named { name, value },
                span: self.span(start, end),
            });
        }
        if full {
            if let Some((_, next)) = self.flag_scan(self.pos) {
                let mut look = next;
                while matches!(
                    self.tokens.get(look).map(|t| &t.kind),
                    Some(TokenKind::Newline)
                ) {
                    look += 1;
                }
                if matches!(
                    self.tokens.get(look).map(|t| &t.kind),
                    Some(TokenKind::Comma | TokenKind::RParen)
                ) && let Some(flag) = self.try_flag_atom()?
                {
                    return Ok(flag);
                }
            }
        } else if let Some(flag) = self.try_flag_atom()? {
            return Ok(flag);
        }
        // Call arguments are full expressions; command argument atoms stop at the unary/postfix
        // level (grammar: `cmd_stmt := verb_ident { arg_atom } { action }`), so `cmd a -co` is
        // an argument `a` followed by the flag `-co`, never subtraction, and canonical command
        // arguments need no parentheses to stay separate (fuzz crashes 5f0b15d3, e15a1a79).
        let expr = if full {
            self.parse_expr_plain()?
        } else {
            self.parse_unary_plain()?
        };
        let span = expr.span;
        Ok(Arg {
            kind: ArgKind::Expr(expr),
            span,
        })
    }

    /// A flag-like atom: `-l`, `-la`, `--json`, `-n5`, `--opt=value` — recognised only here, in
    /// call and command argument position (ORD-110 decision): a `-` immediately followed by an
    /// ASCII letter, or `--` immediately followed by an alphanumeric, extends through
    /// `[-A-Za-z0-9_.=]` as one atom.
    fn try_flag_atom(&mut self) -> Result<Option<Arg>, CodexError> {
        let Some((end, next)) = self.flag_scan(self.pos) else {
            return Ok(None);
        };
        let start = self.peek_token().start;
        let text = self.src.get(start as usize..end).unwrap_or("").to_string();
        self.pos = next;
        Ok(Some(Arg {
            kind: ArgKind::Flag(text),
            span: self.span(start, end as u32),
        }))
    }

    fn plain_string(&self, token: &Token, what: &str) -> Result<String, CodexError> {
        match &token.kind {
            TokenKind::Str(StrTok {
                raw: _,
                fenced: _,
                parts,
            }) => match parts.as_slice() {
                [] => Ok(String::new()),
                [RawPart::Lit(text)] => {
                    if text
                        .chars()
                        .any(|c| c.is_control() && c != '\n' && c != '\t')
                    {
                        return Err(self.error(
                            format!("{what} contains a control character"),
                            token.start,
                            token.end,
                            "control characters other than tab and newline are refused in strings",
                        ));
                    }
                    Ok(text.clone())
                }
                _ => Err(self.error(
                    format!("{what} must not interpolate"),
                    token.start,
                    token.end,
                    "write a plain string literal here",
                )),
            },
            _ => Err(self.error(
                format!("expected {what}"),
                token.start,
                token.end,
                "write a string literal",
            )),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, CodexError> {
        match self.peek() {
            TokenKind::LParen => self.parse_paren_expr(),
            TokenKind::LBracket => self.parse_list_literal(),
            TokenKind::LBrace => self.parse_map_literal(),
            TokenKind::Bang | TokenKind::Minus => self.parse_unary(),
            _ => self.parse_atom_primary(),
        }
    }

    fn parse_paren_expr(&mut self) -> Result<Expr, CodexError> {
        // Parentheses group for parsing and are not kept in the AST (ORD-110 decision: the
        // tree encodes precedence; the canonical writer re-inserts parentheses only where
        // precedence needs them, so `parse(write(ast))` is structurally equal for every tree).
        self.bump();
        let saved = self.redirect_ok;
        let saved_no_action = self.no_action_postfix;
        let saved_cmd_arg = self.cmd_arg_expr;
        self.redirect_ok = false;
        self.no_action_postfix = false;
        self.cmd_arg_expr = false;
        let inner = self.parse_expr();
        self.redirect_ok = saved;
        self.no_action_postfix = saved_no_action;
        self.cmd_arg_expr = saved_cmd_arg;
        let inner = inner?;
        self.skip_newlines();
        self.expect(&TokenKind::RParen, "`)`", "close the group with `)`")?;
        Ok(inner)
    }

    fn parse_list_literal(&mut self) -> Result<Expr, CodexError> {
        let start = self.peek_token().start;
        self.bump();
        let saved = self.redirect_ok;
        let saved_cmd_arg = self.cmd_arg_expr;
        self.redirect_ok = false;
        self.cmd_arg_expr = false;
        let elements = self.parse_list_items();
        self.redirect_ok = saved;
        self.cmd_arg_expr = saved_cmd_arg;
        let elements = elements?;
        let close = self.expect(&TokenKind::RBracket, "`]`", "close the list with `]`")?;
        let _ = close;
        let span = self.span(start, self.tokens[self.pos.saturating_sub(1)].end);
        Ok(Expr {
            kind: ExprKind::List(elements),
            span,
        })
    }

    fn parse_range_prefix(&mut self) -> Result<Expr, CodexError> {
        let op = self.bump();
        self.enter()?;
        // In a command argument a flag-like `-…` is the next argument, never the range end
        // (fuzz crash 9463026e: `.. -BBjj` was re-read as a range to a negated name, breaking
        // canonical idempotence).
        let flag_ends = self.cmd_arg_expr
            && matches!(self.peek(), TokenKind::Minus)
            && self.flag_scan(self.pos).is_some();
        let end = if !flag_ends && self.starts_operand() {
            Some(Box::new(self.parse_bp(5)?))
        } else {
            None
        };
        self.leave();
        let end_offset = end.as_ref().map(|e| e.span.end).unwrap_or(op.end);
        Ok(Expr {
            kind: ExprKind::Range { start: None, end },
            span: self.span(op.start, end_offset),
        })
    }

    fn parse_atom_primary(&mut self) -> Result<Expr, CodexError> {
        let token = self.peek_token().clone();
        let start = token.start;
        let kind = match self.peek().clone() {
            TokenKind::Number(raw) => {
                self.bump();
                ExprKind::Literal(Literal::Number(raw))
            }
            TokenKind::Size(raw) => {
                self.bump();
                ExprKind::Literal(Literal::Size(raw))
            }
            TokenKind::Duration(raw) => {
                self.bump();
                ExprKind::Literal(Literal::Duration(raw))
            }
            TokenKind::Percent(raw) => {
                self.bump();
                ExprKind::Literal(Literal::Percent(raw))
            }
            TokenKind::Regex(pattern) => {
                self.bump();
                ExprKind::Literal(Literal::Regex(pattern))
            }
            TokenKind::Glob(pattern) => {
                self.bump();
                ExprKind::Literal(Literal::Glob(pattern))
            }
            TokenKind::True => {
                self.bump();
                ExprKind::Literal(Literal::Bool(true))
            }
            TokenKind::False => {
                self.bump();
                ExprKind::Literal(Literal::Bool(false))
            }
            TokenKind::Null => {
                self.bump();
                ExprKind::Literal(Literal::Null)
            }
            TokenKind::Str(StrTok { raw, fenced, parts }) => {
                self.after_fenced = fenced;
                self.bump();
                let parts = self.convert_parts(parts)?;
                ExprKind::Str(StrLit { raw, parts })
            }
            TokenKind::EnvIdent(name) => {
                self.bump();
                ExprKind::EnvRead(name)
            }
            TokenKind::KwFn if matches!(self.peek_n(1), TokenKind::Dot) => {
                // Explicit registry qualifier: `fn.files.markdowns(x)` (T113).
                self.bump(); // fn
                let mut segments: Vec<String> = Vec::new();
                while self.eat(&TokenKind::Dot) {
                    segments.push(self.expect_ident("a function path segment after `.`")?);
                }
                if segments.is_empty() {
                    return Err(self.error(
                        "expected a function path after `fn.`".to_string(),
                        start,
                        self.peek_token().end,
                        "the explicit spelling is `fn.files.markdowns(args)`",
                    ));
                }
                let full = format!("fn.{}", segments.join("."));
                if matches!(self.peek(), TokenKind::LParen) {
                    let args = self.parse_call_args()?;
                    ExprKind::Call { name: full, args }
                } else {
                    ExprKind::Ident(full)
                }
            }
            TokenKind::KwIn => {
                // `in` used as a name where an operand is expected (e.g. a redirect target).
                self.bump();
                ExprKind::Ident("in".to_string())
            }
            TokenKind::Ident(name) => {
                let ident_end = self.peek_token().end;
                self.bump();
                // In a command argument a spaced `(` after a bare name is the next argument
                // (parenthesised expression), not a call: `cmd f (-x)` is two arguments. Calls
                // stay adjacent (`cmd f(x)`), and the canonical writer always writes calls
                // adjacent. Outside command arguments whitespace is not significant.
                let call = matches!(self.peek(), TokenKind::LParen)
                    && (!self.cmd_arg_expr || self.peek_token().start == ident_end);
                if call {
                    let args = self.parse_call_args()?;
                    ExprKind::Call { name, args }
                } else {
                    ExprKind::Ident(name)
                }
            }
            _ => {
                let (s, e) = self.cur_span();
                return Err(self.error(
                    format!("expected an expression, found {}", self.describe_cur()),
                    s,
                    e,
                    "see §8.2 for the expression grammar",
                ));
            }
        };
        let end = self.tokens[self.pos.saturating_sub(1)].end;
        Ok(Expr {
            kind,
            span: self.span(start, end),
        })
    }

    fn parse_list_items(&mut self) -> Result<Vec<Expr>, CodexError> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek(), TokenKind::RBracket) {
                break;
            }
            items.push(self.parse_expr()?);
            self.skip_newlines();
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.skip_newlines();
        Ok(items)
    }

    fn parse_map_literal(&mut self) -> Result<Expr, CodexError> {
        let open = self.expect(
            &TokenKind::LBrace,
            "`{`",
            "a map literal is `{ key: expr }`",
        )?;
        let saved = self.redirect_ok;
        let saved_cmd_arg = self.cmd_arg_expr;
        self.redirect_ok = false;
        self.cmd_arg_expr = false;
        let mut entries = Vec::new();
        let result: Result<(), CodexError> = (|| {
            loop {
                self.skip_newlines();
                if matches!(self.peek(), TokenKind::RBrace) {
                    break;
                }
                let entry_start = self.peek_token().start;
                let key = match self.peek().clone() {
                    TokenKind::Ident(name) => {
                        self.bump();
                        MapKey::Ident(name)
                    }
                    TokenKind::Str(_) => {
                        let token = self.bump();
                        let name = self.plain_string(&token, "a map key")?;
                        MapKey::Str(name)
                    }
                    _ => {
                        let (s, e) = self.cur_span();
                        return Err(self.error(
                            format!("expected a map key, found {}", self.describe_cur()),
                            s,
                            e,
                            "map keys are identifiers or plain strings: `{ key: expr }`",
                        ));
                    }
                };
                self.expect(&TokenKind::Colon, "`:`", "a map entry is `key: expr`")?;
                let value = self.parse_expr()?;
                let end = value.span.end;
                entries.push(MapEntry {
                    key,
                    value,
                    span: self.span(entry_start, end),
                });
                self.skip_newlines();
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            Ok(())
        })();
        self.redirect_ok = saved;
        self.cmd_arg_expr = saved_cmd_arg;
        result?;
        let close = self.expect(&TokenKind::RBrace, "`}`", "close the map literal with `}`")?;
        Ok(Expr {
            kind: ExprKind::Map(entries),
            span: self.span(open.start, close.end),
        })
    }

    fn convert_parts(&self, parts: Vec<RawPart>) -> Result<Vec<StrPart>, CodexError> {
        let mut out = Vec::with_capacity(parts.len());
        for part in parts {
            match part {
                RawPart::Lit(text) => out.push(StrPart::Lit(text)),
                RawPart::Expr(tokens) => {
                    out.push(StrPart::Expr(self.parse_embedded(tokens)?));
                }
            }
        }
        Ok(out)
    }

    fn parse_embedded(&self, tokens: Vec<Token>) -> Result<Expr, CodexError> {
        let mut sub = Parser::new(tokens, self.src, self.li);
        sub.depth = self.depth;
        let expr = sub.parse_expr()?;
        sub.skip_newlines();
        if !matches!(sub.peek(), TokenKind::Eof) {
            let (s, e) = sub.cur_span();
            return Err(sub.error(
                format!(
                    "expected the interpolation to be one expression, found {}",
                    sub.describe_cur()
                ),
                s,
                e,
                "an interpolation is `{expr}`",
            ));
        }
        Ok(expr)
    }
}

/// Constructs that are deliberately not in the grammar (ORD-110): reject with a hint.
fn reserved_construct(verb: &str) -> Option<&'static str> {
    match verb {
        "import" | "module" | "use" => {
            Some("scripts do not have imports or modules; parameters and `env` carry values (§8.2)")
        }
        "try" | "catch" | "finally" => Some(
            "there is no `try`; fallible calls return results handled with `match` or `?` is not \
             in the grammar either",
        ),
        "macro" => Some("macros are not in the grammar; use `fn`"),
        "class" | "struct" | "enum" | "impl" | "trait" | "interface" | "type" => {
            Some("the language has maps, lists and functions; named types are not in §8.2")
        }
        "async" | "await" => Some("concurrency is not in the grammar; a `cmd_stmt` runs a program"),
        "const" | "static" | "var" => Some("use `let` to bind a name"),
        "func" | "function" => Some("use `fn` to define a function"),
        _ => None,
    }
}

/// Keyword spellings as names (after `.`, `~`, `@` — contextual: keywords name things there).
fn keyword_name(kind: &TokenKind) -> Option<String> {
    let word = match kind {
        TokenKind::KwLet => "let",
        TokenKind::KwFn => "fn",
        TokenKind::KwExport => "export",
        TokenKind::KwIf => "if",
        TokenKind::KwElse => "else",
        TokenKind::KwFor => "for",
        TokenKind::KwWhile => "while",
        TokenKind::KwMatch => "match",
        TokenKind::KwSet => "set",
        TokenKind::KwIn => "in",
        TokenKind::True => "true",
        TokenKind::False => "false",
        TokenKind::Null => "null",
        _ => return None,
    };
    Some(word.to_string())
}

/// The infix operators of the Pratt loop and their binding powers.
fn infix_op(kind: &TokenKind) -> Option<(BinOp, u8)> {
    Some(match kind {
        TokenKind::PipePipe => (BinOp::OrOr, 1),
        TokenKind::Pipe => (BinOp::Or, 1),
        TokenKind::AmpAmp => (BinOp::AndAnd, 2),
        TokenKind::Amp => (BinOp::And, 2),
        TokenKind::EqEq => (BinOp::Eq, 3),
        TokenKind::Ne => (BinOp::Ne, 3),
        TokenKind::Lt => (BinOp::Lt, 3),
        TokenKind::Le => (BinOp::Le, 3),
        TokenKind::Gt => (BinOp::Gt, 3),
        TokenKind::Ge => (BinOp::Ge, 3),
        TokenKind::MatchOp => (BinOp::Match, 3),
        TokenKind::NotMatch => (BinOp::NotMatch, 3),
        TokenKind::KwIn => (BinOp::In, 3),
        TokenKind::PipeGt => (BinOp::Pipe, 5),
        TokenKind::Plus => (BinOp::Add, 6),
        TokenKind::Minus => (BinOp::Sub, 6),
        TokenKind::Star => (BinOp::Mul, 7),
        TokenKind::Slash => (BinOp::Div, 7),
        TokenKind::PercentOp => (BinOp::Mod, 7),
        _ => return None,
    })
}

fn binary(op: BinOp, lhs: Expr, rhs: Expr, parser: &Parser<'_>) -> Expr {
    let start = lhs.span.start;
    let end = rhs.span.end;
    Expr {
        kind: ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        span: parser.span(start, end),
    }
}

/// Whether a block directly or transitively defines a `fn` with exactly `target` as its path
/// (a definition mounted inside itself is `E_VALIDATION`, §8.13).
fn nested_same_path(block: &Block, target: &[String]) -> bool {
    block.stmts.iter().any(|stmt| match &stmt.kind {
        StmtKind::Fn { path, body, .. } => path == target || nested_same_path(body, target),
        StmtKind::If {
            then_block,
            else_branch,
            ..
        } => {
            nested_same_path(then_block, target)
                || match else_branch {
                    Some(ElseBranch::Block(block)) => nested_same_path(block, target),
                    Some(ElseBranch::If(inner)) => {
                        matches!(&inner.kind, StmtKind::Fn { path, .. } if path == target)
                    }
                    None => false,
                }
        }
        StmtKind::For { body, .. } | StmtKind::While { body, .. } => nested_same_path(body, target),
        StmtKind::Match { arms, .. } => arms.iter().any(|arm| match &arm.body {
            BlockOrExpr::Block(block) => nested_same_path(block, target),
            BlockOrExpr::Expr(_) => false,
        }),
        StmtKind::Expr {
            expr:
                Expr {
                    kind: ExprKind::Block(block),
                    ..
                },
            ..
        } => nested_same_path(block, target),
        _ => false,
    })
}
