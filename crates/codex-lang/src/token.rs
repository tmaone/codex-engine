//! Tokens and the lexer for the Codex language (§8.2 + v3.9 additions).

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::span::LineIndex;

/// One token with its byte range in the source.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    /// The token kind.
    pub(crate) kind: TokenKind,
    /// Byte offset of the first byte.
    pub(crate) start: u32,
    /// Byte offset one past the last byte.
    pub(crate) end: u32,
}

/// The raw pieces of a string token: literal text or the tokens of an interpolated `{expr}`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RawPart {
    /// Literal text.
    Lit(String),
    /// Tokenised interpolation expression.
    Expr(Vec<Token>),
}

/// String token payload.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StrTok {
    /// `r`-prefixed (no escapes, no interpolation).
    pub(crate) raw: bool,
    /// Backtick-fenced (a closing fence ends its line; a following newline is inert).
    pub(crate) fenced: bool,
    /// The parts.
    pub(crate) parts: Vec<RawPart>,
}

/// Token kinds (glyph forms are normalised to the ASCII kinds by the lexer; keyword aliases
/// `and`/`or`/`not` become the boolean operators, `in` becomes [`TokenKind::KwIn`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
    /// A newline (a statement separator).
    Newline,
    /// `;`.
    Semi,
    /// `,`.
    Comma,
    /// `:`.
    Colon,
    /// `.`.
    Dot,
    /// `..` / `‥`.
    DotDot,
    /// `(`.
    LParen,
    /// `)`.
    RParen,
    /// `[`.
    LBracket,
    /// `]`.
    RBracket,
    /// `{`.
    LBrace,
    /// `}`.
    RBrace,
    /// A plain identifier.
    Ident(String),
    /// A bare `ENV_IDENT` (`^[A-Z_][A-Z0-9_]*$`).
    EnvIdent(String),
    /// An integer or float literal lexeme.
    Number(String),
    /// A size literal lexeme.
    Size(String),
    /// A duration literal lexeme.
    Duration(String),
    /// A percent literal lexeme.
    Percent(String),
    /// A short, fenced or raw string literal.
    Str(StrTok),
    /// A glob literal `'…'`.
    Glob(String),
    /// A regex literal `/…/`.
    Regex(String),
    /// `let`.
    KwLet,
    /// `fn`.
    KwFn,
    /// `export`.
    KwExport,
    /// `if`.
    KwIf,
    /// `else`.
    KwElse,
    /// `for`.
    KwFor,
    /// `while`.
    KwWhile,
    /// `match`.
    KwMatch,
    /// `set`.
    KwSet,
    /// `in` / `∈` (the `for … in …` keyword and the comparison operator).
    KwIn,
    /// `true`.
    True,
    /// `false`.
    False,
    /// `null`.
    Null,
    /// `|>` / `->` / `▷`.
    PipeGt,
    /// `=>` / `⇒`.
    Arrow,
    /// `&&` / `∧` / `and`.
    AmpAmp,
    /// `||` / `∨` / `or`.
    PipePipe,
    /// `&` / `⋏`.
    Amp,
    /// `|` / `⋎`.
    Pipe,
    /// `!` / `¬` / `not`.
    Bang,
    /// `!=` / `≠`.
    Ne,
    /// `>=` / `≥`.
    Ge,
    /// `<=` / `≤`.
    Le,
    /// `==` / `≡`.
    EqEq,
    /// `~=` / `≃`.
    MatchOp,
    /// `!~` / `≄`.
    NotMatch,
    /// `=` / `≔`.
    Eq,
    /// `+=`.
    PlusEq,
    /// `-=`.
    MinusEq,
    /// `+`.
    Plus,
    /// `-`.
    Minus,
    /// `*`.
    Star,
    /// `/`.
    Slash,
    /// `%` (modulo; a `%` directly after a number is a percent literal).
    PercentOp,
    /// `<`.
    Lt,
    /// `>`.
    Gt,
    /// `>>`.
    GtGt,
    /// `!>`.
    BangGt,
    /// `!>>`.
    BangGtGt,
    /// `:>`.
    ColonGt,
    /// `:>>`.
    ColonGtGt,
    /// `@`.
    At,
    /// `~`.
    Tilde,
    /// End of input.
    Eof,
}

const SIZE_UNITS: &[&str] = &[
    "KiB", "MiB", "GiB", "TiB", "PiB", "KB", "MB", "GB", "TB", "PB", "B",
];
const DURATION_UNITS: &[&str] = &["ns", "us", "µs", "ms", "s", "m", "h", "d"];

/// A `#` comment runs from `#` to the end of the line (outside strings).
pub(crate) fn lex(src: &str, li: &LineIndex) -> Result<Vec<Token>, CodexError> {
    let mut lexer = Lexer {
        src,
        li,
        pos: 0,
        end: src.len(),
        expect_operand: true,
        tokens: Vec::new(),
        depth: 0,
    };
    lexer.run()?;
    Ok(lexer.tokens)
}

struct Lexer<'a> {
    src: &'a str,
    li: &'a LineIndex,
    pos: usize,
    end: usize,
    expect_operand: bool,
    tokens: Vec<Token>,
    /// Interpolation nesting depth (bounds lexer recursion, like the parser bound).
    depth: usize,
}

impl<'a> Lexer<'a> {
    fn error(
        &self,
        message: impl Into<String>,
        start: usize,
        end: usize,
        hint: &str,
    ) -> CodexError {
        let (line, col) = self.li.line_col_in(self.src, start as u32);
        let span = codex_proto::Span::new(start as u32, end as u32, line, col);
        let mut payload = ErrorPayload::new(ErrorCode::Parse, message);
        payload.span = Some(span);
        payload.hint = Some(hint.to_string());
        CodexError::Coded(payload)
    }

    fn peek(&self) -> Option<char> {
        self.src
            .get(self.pos..self.end)
            .and_then(|s| s.chars().next())
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.src
            .get(self.pos + offset..self.end)
            .and_then(|s| s.chars().next())
    }

    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        self.expect_operand = !matches!(
            kind,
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
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
        );
        self.tokens.push(Token {
            kind,
            start: start as u32,
            end: end as u32,
        });
    }

    fn run(&mut self) -> Result<(), CodexError> {
        while self.pos < self.end {
            let Some(c) = self.peek() else { break };
            let start = self.pos;
            match c {
                ' ' | '\t' | '\r' | '\u{a0}' => {
                    self.pos += c.len_utf8();
                }
                '\n' => {
                    self.pos += 1;
                    self.push(TokenKind::Newline, start, self.pos);
                }
                '#' => {
                    while let Some(ch) = self.peek() {
                        if ch == '\n' {
                            break;
                        }
                        self.pos += ch.len_utf8();
                    }
                }
                '"' => self.short_string(start, false)?,
                '\'' => self.glob(start)?,
                '`' => self.fenced_string(start, false)?,
                'r' if self.raw_prefix_follows() => {
                    self.pos += 1;
                    if self.peek() == Some('"') {
                        self.short_string(self.pos - 1, true)?;
                    } else {
                        self.fenced_string(self.pos - 1, true)?;
                    }
                }
                '0'..='9' => self.number(start)?,
                '/' if self.expect_operand => self.regex(start)?,
                c if c.is_alphabetic() || c == '_' => self.ident(start)?,
                _ => self.punctuation(c, start)?,
            }
        }
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            start: self.end as u32,
            end: self.end as u32,
        });
        Ok(())
    }

    fn raw_prefix_follows(&self) -> bool {
        matches!(self.peek_at(1), Some('"') | Some('`'))
    }

    fn ident(&mut self, start: usize) -> Result<(), CodexError> {
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        let kind = match text {
            "let" => TokenKind::KwLet,
            "fn" => TokenKind::KwFn,
            "export" => TokenKind::KwExport,
            "if" => TokenKind::KwIf,
            "else" => TokenKind::KwElse,
            "for" => TokenKind::KwFor,
            "while" => TokenKind::KwWhile,
            "match" => TokenKind::KwMatch,
            "set" => TokenKind::KwSet,
            "in" => TokenKind::KwIn,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            "and" => TokenKind::AmpAmp,
            "or" => TokenKind::PipePipe,
            "not" => TokenKind::Bang,
            _ if is_env_ident(text) => TokenKind::EnvIdent(text.to_string()),
            _ => TokenKind::Ident(text.to_string()),
        };
        self.push(kind, start, self.pos);
        Ok(())
    }

    fn number(&mut self, start: usize) -> Result<(), CodexError> {
        self.scan_digits();
        // Fraction: a `.` followed by a digit (not `..`, not `.ident`).
        if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
            self.scan_digits();
        }
        // Exponent (float only).
        if matches!(self.peek(), Some('e') | Some('E')) {
            let save = self.pos;
            let mut look = self.pos + 1;
            let bytes = self.src.as_bytes();
            if bytes.get(look).is_some_and(|b| *b == b'+' || *b == b'-') {
                look += 1;
            }
            if bytes.get(look).is_some_and(|b| b.is_ascii_digit()) {
                self.pos = look;
                self.scan_digits();
            } else {
                self.pos = save;
            }
        }
        if self.peek() == Some('%') {
            self.pos += 1;
            let text = self.src[start..self.pos].to_string();
            self.push(TokenKind::Percent(text), start, self.pos);
            return Ok(());
        }
        let number_end = self.pos;
        // Suffix: letters (and digits for compound durations, e.g. `1m30s`).
        if self.peek().is_some_and(|c| c.is_alphabetic() || c == 'µ') {
            let mut letters = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_alphabetic() || c == 'µ' {
                    letters.push(c);
                    self.pos += c.len_utf8();
                } else {
                    break;
                }
            }
            if SIZE_UNITS.contains(&letters.as_str())
                && !self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                let text = self.src[start..self.pos].to_string();
                self.push(TokenKind::Size(text), start, self.pos);
                return Ok(());
            }
            // Duration: one or more `<number><unit>` components.
            let mut ok = DURATION_UNITS.contains(&letters.as_str());
            while ok {
                if self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.scan_digits();
                    if self.peek() == Some('.')
                        && self.peek_at(1).is_some_and(|c| c.is_ascii_digit())
                    {
                        self.pos += 1;
                        self.scan_digits();
                    }
                    let mut unit = String::new();
                    while let Some(c) = self.peek() {
                        if c.is_ascii_alphabetic() || c == 'µ' {
                            unit.push(c);
                            self.pos += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    ok = DURATION_UNITS.contains(&unit.as_str());
                } else {
                    break;
                }
            }
            if ok && !letters.is_empty() {
                let text = self.src[start..self.pos].to_string();
                self.push(TokenKind::Duration(text), start, self.pos);
                return Ok(());
            }
            return Err(self.error(
                format!(
                    "unknown numeric suffix `{}` after `{}`",
                    self.src[number_end..self.pos].trim(),
                    &self.src[start..number_end]
                ),
                start,
                self.pos,
                "size units are B, KB, MB, GB, TB, PB, KiB, MiB, GiB, TiB; duration units are ns, \
                 us, µs, ms, s, m, h, d (e.g. `4MiB`, `2s`, `1m30s`, `50%`)",
            ));
        }
        let text = self.src[start..self.pos].to_string();
        self.push(TokenKind::Number(text), start, self.pos);
        Ok(())
    }

    fn scan_digits(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn regex(&mut self, start: usize) -> Result<(), CodexError> {
        // `start` is at the opening `/`.
        self.pos += 1;
        let mut closed = false;
        while let Some(c) = self.peek() {
            if c == '\\' {
                self.pos += 1;
                if let Some(next) = self.peek() {
                    if next == '\n' {
                        break;
                    }
                    self.pos += next.len_utf8();
                }
                continue;
            }
            if c == '/' {
                closed = true;
                self.pos += 1;
                break;
            }
            if c == '\n' {
                break;
            }
            self.pos += c.len_utf8();
        }
        if !closed {
            return Err(self.error(
                "unterminated regex literal",
                start,
                self.pos,
                "close the regex with `/` (escape a literal slash as `\\/`; regexes are one line)",
            ));
        }
        let pattern = self.src[start + 1..self.pos - 1].to_string();
        self.push(TokenKind::Regex(pattern), start, self.pos);
        Ok(())
    }

    fn glob(&mut self, start: usize) -> Result<(), CodexError> {
        self.pos += 1;
        let content_start = self.pos;
        loop {
            match self.peek() {
                Some('\'') => {
                    let text = self.src[content_start..self.pos].to_string();
                    self.pos += 1;
                    self.push(TokenKind::Glob(text), start, self.pos);
                    return Ok(());
                }
                Some('\n') | None => {
                    return Err(self.error(
                        "unterminated glob literal",
                        start,
                        self.pos,
                        "close the glob with `'` (globs are one line; use `\"…\"` for strings)",
                    ));
                }
                Some(c) => self.pos += c.len_utf8(),
            }
        }
    }

    fn short_string(&mut self, start: usize, raw: bool) -> Result<(), CodexError> {
        // `start` is the `r` for raw strings or the opening `"`.
        let quote = self.pos;
        self.pos = quote + 1;
        let content_start = self.pos;
        if raw {
            loop {
                match self.peek() {
                    Some('"') => {
                        let text = self.src[content_start..self.pos].to_string();
                        self.pos += 1;
                        self.push(
                            TokenKind::Str(StrTok {
                                raw: true,
                                fenced: false,
                                parts: vec![RawPart::Lit(text)],
                            }),
                            start,
                            self.pos,
                        );
                        return Ok(());
                    }
                    Some('\n') | None => {
                        return Err(self.error(
                            "unterminated raw string (short strings are one line)",
                            start,
                            self.pos,
                            "close the string with `\"` or use a ``` fenced string``` for several \
                             lines",
                        ));
                    }
                    Some(c) => self.pos += c.len_utf8(),
                }
            }
        }
        // Interpolating short string: scan in place over `src` (absolute offsets).
        let mut parts: Vec<RawPart> = Vec::new();
        let mut lit = String::new();
        loop {
            match self.peek() {
                Some('"') => {
                    self.pos += 1;
                    if !lit.is_empty() {
                        parts.push(RawPart::Lit(std::mem::take(&mut lit)));
                    }
                    self.push(
                        TokenKind::Str(StrTok {
                            raw: false,
                            fenced: false,
                            parts,
                        }),
                        start,
                        self.pos,
                    );
                    return Ok(());
                }
                Some('\n') | None => {
                    return Err(self.error(
                        "unterminated string (short strings are one line)",
                        start,
                        self.pos,
                        "close the string with `\"`, or use a ``` fenced string``` for several lines",
                    ));
                }
                Some('\\') => {
                    let esc_start = self.pos;
                    self.pos += 1;
                    let Some(esc) = self.peek() else {
                        return Err(self.error(
                            "unterminated escape sequence",
                            esc_start,
                            self.pos,
                            "a backslash must be followed by n, t, \\, \", { or }",
                        ));
                    };
                    match esc {
                        'n' => lit.push('\n'),
                        't' => lit.push('\t'),
                        '\\' => lit.push('\\'),
                        '"' => lit.push('"'),
                        '{' => lit.push('{'),
                        '}' => lit.push('}'),
                        other => {
                            self.pos += other.len_utf8();
                            return Err(self.error(
                                format!("unknown escape `\\{other}` in a string"),
                                esc_start,
                                self.pos,
                                "valid escapes are \\n \\t \\\\ \\\" \\{ \\}",
                            ));
                        }
                    }
                    self.pos += esc.len_utf8();
                }
                Some('{') => {
                    let open = self.pos;
                    let Some(close) = find_close_brace(self.src, open, self.end) else {
                        return Err(self.error(
                            "unterminated `{` interpolation in a string",
                            open,
                            self.pos,
                            "close the interpolation with `}` (write `\\{` for a literal brace)",
                        ));
                    };
                    if !lit.is_empty() {
                        parts.push(RawPart::Lit(std::mem::take(&mut lit)));
                    }
                    let inner = lex_range(self.src, self.li, open + 1, close, self.depth + 1)?;
                    parts.push(RawPart::Expr(inner));
                    self.pos = close + 1;
                }
                Some('}') => {
                    return Err(self.error(
                        "unmatched `}` in a string",
                        self.pos,
                        self.pos + 1,
                        "write `\\}` for a literal brace",
                    ));
                }
                Some(c) if c.is_control() && c != '\t' => {
                    return Err(self.error(
                        "a control character is not allowed in a string literal",
                        self.pos,
                        self.pos + c.len_utf8(),
                        "strings are UTF-8 text with \\n and \\t escapes; other control characters \
                         are refused (they have no canonical form)",
                    ));
                }
                Some(c) => {
                    lit.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn fenced_string(&mut self, start: usize, raw: bool) -> Result<(), CodexError> {
        // `start` is the `r` for raw strings or the first backtick.
        let fence_start = self.pos;
        let mut fence_len = 0usize;
        let mut index = fence_start;
        while self.src.as_bytes().get(index) == Some(&b'`') {
            fence_len += 1;
            index += 1;
        }
        if fence_len < 3 {
            return Err(self.error(
                "a fenced string needs at least three backticks",
                start,
                index,
                "write ``` to open a fenced string",
            ));
        }
        // The opening fence must be alone on its line (spaces/tabs allowed after it).
        let mut pos = index;
        while let Some(b) = self.src.as_bytes().get(pos) {
            if *b == b' ' || *b == b'\t' || *b == b'\r' {
                pos += 1;
            } else {
                break;
            }
        }
        match self.src.as_bytes().get(pos) {
            Some(b'\n') => pos += 1,
            None => {
                return Err(self.error(
                    "unterminated fenced string (no closing fence)",
                    start,
                    pos,
                    "close the fence with ``` alone on its line",
                ));
            }
            Some(_) => {
                return Err(self.error(
                    "unexpected text after a fenced-string opening fence",
                    pos,
                    pos + 1,
                    "a fenced string's opening fence must be alone on its line",
                ));
            }
        }
        let mut lines: Vec<(usize, usize)> = Vec::new(); // (line start, line end without \n)
        let mut scan = pos;
        let bytes = self.src.as_bytes();
        loop {
            let line_start = scan;
            let mut line_end = scan;
            while line_end < self.end && bytes[line_end] != b'\n' {
                line_end += 1;
            }
            let line = &self.src[line_start..line_end];
            let trimmed = line.trim();
            let is_fence = trimmed.len() >= fence_len && trimmed.bytes().all(|b| b == b'`');
            if is_fence && trimmed.len() >= 3 {
                // Closing fence: the content is the lines collected so far; the newline after
                // the fence stays in the stream (it separates this statement from the next).
                self.pos = line_end;
                let content = self.template_from_lines(&lines, raw)?;
                self.push(content, start, self.pos);
                return Ok(());
            }
            if line_end >= self.end {
                return Err(self.error(
                    "unterminated fenced string (no closing fence)",
                    start,
                    self.end,
                    "close the fence with ``` alone on its line",
                ));
            }
            lines.push((line_start, line_end));
            scan = line_end + 1;
        }
    }

    /// Dedent the collected lines (common leading whitespace of the non-blank lines) and scan
    /// the dedented text for escapes/interpolation, mapping positions back to absolute source
    /// offsets for the interpolated expressions.
    fn template_from_lines(
        &self,
        lines: &[(usize, usize)],
        raw: bool,
    ) -> Result<TokenKind, CodexError> {
        // Leading whitespace prefix of each non-blank line (one leading whitespace char unit
        // per entry, compared as strings for the common prefix).
        let mut prefix: Option<Vec<char>> = None;
        let leading = |line: &str| -> Vec<char> {
            line.chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect()
        };
        for (ls, le) in lines {
            let line = &self.src[*ls..*le];
            if line.trim().is_empty() {
                continue;
            }
            let ws = leading(line);
            prefix = Some(match prefix {
                None => ws,
                Some(mut common) => {
                    let mut keep = 0;
                    for (a, b) in common.iter().zip(ws.iter()) {
                        if a == b {
                            keep += 1;
                        } else {
                            break;
                        }
                    }
                    common.truncate(keep);
                    common
                }
            });
        }
        let strip: String = prefix.unwrap_or_default().into_iter().collect();
        let mut dedented = String::new();
        // (dedented byte offset of line start, absolute source byte offset of the same point)
        let mut segments: Vec<(usize, usize)> = Vec::new();
        for (ls, le) in lines {
            let line = &self.src[*ls..*le];
            let stripped = if line.trim().is_empty() {
                ""
            } else {
                line.strip_prefix(&strip).unwrap_or(line)
            };
            let removed = line.len() - stripped.len();
            segments.push((dedented.len(), ls + removed));
            dedented.push_str(stripped);
            dedented.push('\n');
        }
        if raw {
            return Ok(TokenKind::Str(StrTok {
                raw: true,
                fenced: true,
                parts: vec![RawPart::Lit(dedented)],
            }));
        }
        let map = |offset: usize| -> usize {
            match segments.binary_search_by(|(d, _)| d.cmp(&offset)) {
                Ok(i) => segments[i].1,
                Err(0) => segments.first().map(|(_, a)| *a).unwrap_or(0),
                Err(i) => {
                    let (d, a) = segments[i - 1];
                    a + (offset - d)
                }
            }
        };
        let mut parts: Vec<RawPart> = Vec::new();
        let mut lit = String::new();

        let mut i = 0usize;
        while i < dedented.len() {
            let c = dedented[i..].chars().next().unwrap_or('\0');
            match c {
                '\\' if i + 1 < dedented.len() => {
                    let Some(esc) = dedented[i + 1..].chars().next() else {
                        break;
                    };
                    match esc {
                        'n' => lit.push('\n'),
                        't' => lit.push('\t'),
                        '\\' => lit.push('\\'),
                        '"' => lit.push('"'),
                        '{' => lit.push('{'),
                        '}' => lit.push('}'),
                        other => {
                            return Err(self.error(
                                format!("unknown escape `\\{other}` in a fenced string"),
                                map(i),
                                map(i + 1) + other.len_utf8(),
                                "valid escapes are \\n \\t \\\\ \\\" \\{ \\}",
                            ));
                        }
                    }
                    i += 1 + esc.len_utf8();
                }
                '{' => {
                    let Some(close) = find_close_brace(&dedented, i, dedented.len()) else {
                        return Err(self.error(
                            "unterminated `{` interpolation in a fenced string",
                            map(i),
                            map(i) + 1,
                            "close the interpolation with `}` (write `\\{` for a literal brace)",
                        ));
                    };
                    if !lit.is_empty() {
                        parts.push(RawPart::Lit(std::mem::take(&mut lit)));
                    }
                    let (a, b) = (map(i + 1).min(self.end), map(close).min(self.end));
                    let inner = lex_range(self.src, self.li, a, b, self.depth + 1)?;
                    parts.push(RawPart::Expr(inner));
                    i = close + 1;
                }
                '}' => {
                    return Err(self.error(
                        "unmatched `}` in a fenced string",
                        map(i),
                        map(i) + 1,
                        "write `\\}` for a literal brace",
                    ));
                }
                other => {
                    if other.is_control() && other != '\n' && other != '\t' {
                        return Err(self.error(
                            "a control character is not allowed in a fenced string",
                            map(i),
                            map(i) + other.len_utf8(),
                            "strings are UTF-8 text; control characters other than tab and newline \
                             are refused (they have no canonical form)",
                        ));
                    }
                    lit.push(other);
                    i += other.len_utf8();
                }
            }
        }
        if !lit.is_empty() {
            parts.push(RawPart::Lit(lit));
        }

        Ok(TokenKind::Str(StrTok {
            raw: false,
            fenced: true,
            parts,
        }))
    }

    fn punctuation(&mut self, c: char, start: usize) -> Result<(), CodexError> {
        let next = self.peek_at(1);
        // Multi-character ASCII operators first.
        if c == '|' && next == Some('>') {
            self.pos += 2;
            self.push(TokenKind::PipeGt, start, self.pos);
            return Ok(());
        }
        if c == '-' && next == Some('>') {
            self.pos += 2;
            self.push(TokenKind::PipeGt, start, self.pos);
            return Ok(());
        }
        if c == '=' && next == Some('>') {
            self.pos += 2;
            self.push(TokenKind::Arrow, start, self.pos);
            return Ok(());
        }
        if c == '&' && next == Some('&') {
            self.pos += 2;
            self.push(TokenKind::AmpAmp, start, self.pos);
            return Ok(());
        }
        if c == '|' && next == Some('|') {
            self.pos += 2;
            self.push(TokenKind::PipePipe, start, self.pos);
            return Ok(());
        }
        if c == '-' && next == Some('=') {
            self.pos += 2;
            self.push(TokenKind::MinusEq, start, self.pos);
            return Ok(());
        }
        if c == '+' && next == Some('=') {
            self.pos += 2;
            self.push(TokenKind::PlusEq, start, self.pos);
            return Ok(());
        }
        if c == '=' && next == Some('=') {
            self.pos += 2;
            self.push(TokenKind::EqEq, start, self.pos);
            return Ok(());
        }
        if c == '!' {
            match next {
                Some('=') => {
                    self.pos += 2;
                    self.push(TokenKind::Ne, start, self.pos);
                    return Ok(());
                }
                Some('~') => {
                    self.pos += 2;
                    self.push(TokenKind::NotMatch, start, self.pos);
                    return Ok(());
                }
                Some('>') => {
                    if self.peek_at(2) == Some('>') {
                        self.pos += 3;
                        self.push(TokenKind::BangGtGt, start, self.pos);
                    } else {
                        self.pos += 2;
                        self.push(TokenKind::BangGt, start, self.pos);
                    }
                    return Ok(());
                }
                _ => {
                    self.pos += 1;
                    self.push(TokenKind::Bang, start, self.pos);
                    return Ok(());
                }
            }
        }
        if c == '~' && next == Some('=') {
            self.pos += 2;
            self.push(TokenKind::MatchOp, start, self.pos);
            return Ok(());
        }
        if c == '>' {
            if next == Some('>') {
                self.pos += 2;
                self.push(TokenKind::GtGt, start, self.pos);
            } else if next == Some('=') {
                self.pos += 2;
                self.push(TokenKind::Ge, start, self.pos);
            } else {
                self.pos += 1;
                self.push(TokenKind::Gt, start, self.pos);
            }
            return Ok(());
        }
        if c == '<' {
            if next == Some('=') {
                self.pos += 2;
                self.push(TokenKind::Le, start, self.pos);
            } else {
                self.pos += 1;
                self.push(TokenKind::Lt, start, self.pos);
            }
            return Ok(());
        }
        if c == ':' {
            if next == Some('>') {
                if self.peek_at(2) == Some('>') {
                    self.pos += 3;
                    self.push(TokenKind::ColonGtGt, start, self.pos);
                } else {
                    self.pos += 2;
                    self.push(TokenKind::ColonGt, start, self.pos);
                }
            } else {
                self.pos += 1;
                self.push(TokenKind::Colon, start, self.pos);
            }
            return Ok(());
        }
        let kind = match c {
            ';' => TokenKind::Semi,
            ',' => TokenKind::Comma,
            '.' => {
                if next == Some('.') {
                    self.pos += 2;
                    self.push(TokenKind::DotDot, start, self.pos);
                    return Ok(());
                }
                TokenKind::Dot
            }
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '&' => TokenKind::Amp,
            '|' => TokenKind::Pipe,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::PercentOp,
            '=' => TokenKind::Eq,
            '@' => TokenKind::At,
            '~' => TokenKind::Tilde,
            // Glyph layer (SR-03): accepted, normalised to the ASCII token kinds.
            '▷' => TokenKind::PipeGt,
            '⇒' => TokenKind::Arrow,
            '∧' => TokenKind::AmpAmp,
            '∨' => TokenKind::PipePipe,
            '⋏' => TokenKind::Amp,
            '⋎' => TokenKind::Pipe,
            '¬' => TokenKind::Bang,
            '≠' => TokenKind::Ne,
            '≥' => TokenKind::Ge,
            '≤' => TokenKind::Le,
            '≡' => TokenKind::EqEq,
            '≃' => TokenKind::MatchOp,
            '≄' => TokenKind::NotMatch,
            '≔' => TokenKind::Eq,
            '∈' => TokenKind::KwIn,
            '‥' => TokenKind::DotDot,
            other => {
                self.pos += other.len_utf8();
                return Err(self.error(
                    format!("unexpected character `{other}`"),
                    start,
                    self.pos,
                    "this character is not part of the Codex language grammar (§8.2)",
                ));
            }
        };
        self.pos += c.len_utf8();
        self.push(kind, start, self.pos);
        Ok(())
    }
}

fn is_env_ident(text: &str) -> bool {
    if text == "_" || text.is_empty() {
        return false;
    }
    let mut chars = text.chars();
    let first = chars.next().unwrap_or('a');
    if !(first.is_ascii_uppercase() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Lex a sub-range of `src` (an interpolation body) with absolute offsets.
pub(crate) fn lex_range(
    src: &str,
    li: &LineIndex,
    start: usize,
    end: usize,
    depth: usize,
) -> Result<Vec<Token>, CodexError> {
    if depth > crate::parser::MAX_DEPTH {
        let (line, col) = li.line_col_in(src, start as u32);
        let mut payload = ErrorPayload::new(ErrorCode::Parse, "nesting too deep");
        payload.span = Some(codex_proto::Span::new(start as u32, end as u32, line, col));
        payload.hint = Some(format!(
            "string interpolations nest at most {} deep (INV11 parser bound)",
            crate::parser::MAX_DEPTH
        ));
        return Err(CodexError::Coded(payload));
    }
    let mut lexer = Lexer {
        src,
        li,
        pos: start,
        end,
        expect_operand: true,
        tokens: Vec::new(),
        depth,
    };
    lexer.run()?;
    Ok(lexer.tokens)
}

/// Find the `}` matching the `{` at `open` inside `text`, skipping escapes and nested quotes,
/// and counting nested braces (so a map literal inside an interpolation works).
fn find_close_brace(text: &str, open: usize, limit: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = open + 1;
    let mut depth = 1usize;
    while i < limit {
        let b = bytes[i];
        match b {
            b'\\' => {
                i += 2;
            }
            b'"' => {
                i += 1;
                while i < limit {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            break;
                        }
                        b'\n' => return None,
                        _ => i += 1,
                    }
                }
            }
            b'\'' => {
                i += 1;
                while i < limit && bytes[i] != b'\'' && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < limit && bytes[i] == b'\'' {
                    i += 1;
                } else {
                    return None;
                }
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}
