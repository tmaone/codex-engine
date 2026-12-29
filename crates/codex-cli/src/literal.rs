//! The `set` value input (§7.2's value grammar): a quoted string, a number, `true`/`false`/`null`,
//! a list `[...]` or a map `{...}` (keys quoted or bare identifiers). A bare word is a parse
//! error — quote it. Trailing input after the value is a parse error.
//!
//! The grammar mirrors `codex-proto`'s `Literal` parser (the §7.2 value slot); `codex-proto`
//! exposes `Literal` but no public standalone literal entry point, so the CLI carries this small
//! parser and produces `DataValue` directly.

use codex_proto::{CodexError, DataValue, ErrorCode, ErrorPayload, Map, Span};

const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    depth: usize,
}

fn parse_error(message: impl Into<String>) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(ErrorCode::Parse, message)
            .with_span(Span::zero())
            .with_hint(
                "values are §7.2 literals: `\"text\"`, 42, 4.5, true, false, null, `[a, b]`, \
                 `{key: value}` — a bare word must be quoted (`\"word\"`)",
            ),
    )
}

/// Parse one value literal into a [`DataValue`].
pub(crate) fn parse_value(input: &str) -> Result<DataValue, CodexError> {
    let mut parser = Parser {
        src: input,
        pos: 0,
        depth: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos < parser.src.len() {
        return Err(parse_error(format!(
            "unexpected trailing input after the value: `{}`",
            &parser.src[parser.pos..]
        )));
    }
    Ok(value)
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<DataValue, CodexError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(parse_error(format!(
                "nesting is deeper than {MAX_DEPTH} levels"
            )));
        }
        let result = self.parse_value_inner();
        self.depth -= 1;
        result
    }

    fn parse_value_inner(&mut self) -> Result<DataValue, CodexError> {
        self.skip_ws();
        let Some(c) = self.peek() else {
            return Err(parse_error("expected a value"));
        };
        match c {
            '"' => Ok(DataValue::Str(self.parse_string()?)),
            '[' => self.parse_list(),
            '{' => self.parse_map(),
            '0'..='9' | '-' | '+' => self.parse_number(),
            _ if c.is_ascii_alphabetic() || c == '_' => {
                let word = self.parse_ident();
                match word.as_str() {
                    "true" => Ok(DataValue::Bool(true)),
                    "false" => Ok(DataValue::Bool(false)),
                    "null" => Ok(DataValue::Null),
                    other => Err(CodexError::Coded(
                        ErrorPayload::new(
                            ErrorCode::Parse,
                            format!(
                                "`{other}` is a bare word, not a value: quote a string \
                                 (`\"{other}\"`)"
                            ),
                        )
                        .with_span(Span::zero())
                        .with_hint(
                            "values are §7.2 literals: `\"text\"`, 42, 4.5, true, false, null, \
                             `[a, b]`, `{key: value}`",
                        ),
                    )),
                }
            }
            other => Err(parse_error(format!("expected a value, found `{other}`"))),
        }
    }

    fn parse_ident(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn parse_string(&mut self) -> Result<String, CodexError> {
        let start = self.pos;
        self.pos += 1; // the opening quote
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(parse_error("unterminated string: expected a closing `\"`"));
            };
            self.pos += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(esc) = self.peek() else {
                        return Err(parse_error(
                            "unterminated escape: expected a character after `\\`",
                        ));
                    };
                    self.pos += esc.len_utf8();
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000c}'),
                        'u' => {
                            let hex = self.take_hex(4)?;
                            let code = u32::from_str_radix(&hex, 16)
                                .map_err(|_| parse_error(format!("invalid `\\u{hex}` escape")))?;
                            let ch = char::from_u32(code).ok_or_else(|| {
                                parse_error(format!("`\\u{hex}` is not a Unicode scalar"))
                            })?;
                            out.push(ch);
                        }
                        other => {
                            return Err(parse_error(format!(
                                "unknown escape `\\{other}` in the string starting at byte \
                                 {start}"
                            )));
                        }
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn take_hex(&mut self, count: usize) -> Result<String, CodexError> {
        let start = self.pos;
        let mut taken = 0;
        while taken < count {
            let Some(c) = self.peek() else {
                return Err(parse_error(format!(
                    "expected {count} hex digits in the `\\u` escape"
                )));
            };
            if !c.is_ascii_hexdigit() {
                return Err(parse_error(format!(
                    "expected {count} hex digits in the `\\u` escape"
                )));
            }
            self.pos += 1;
            taken += 1;
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_number(&mut self) -> Result<DataValue, CodexError> {
        let start = self.pos;
        if matches!(self.peek(), Some('+') | Some('-')) {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return Err(parse_error(format!(
                "expected digits in the number at byte {start}"
            )));
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(parse_error("expected digits after the decimal point"));
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(parse_error("expected digits in the exponent"));
            }
        }
        let text = &self.src[start..self.pos];
        if is_float {
            match text.parse::<f64>() {
                Ok(value) if value.is_finite() => Ok(DataValue::Float(value)),
                Ok(_) => Err(parse_error(format!(
                    "float `{text}` is out of range for f64"
                ))),
                Err(_) => Err(parse_error(format!("invalid float `{text}`"))),
            }
        } else {
            text.parse::<i64>()
                .map(DataValue::Int)
                .map_err(|_| parse_error(format!("integer `{text}` is out of range for i64")))
        }
    }

    fn parse_list(&mut self) -> Result<DataValue, CodexError> {
        self.pos += 1; // [
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(']') {
                self.pos += 1;
                return Ok(DataValue::List(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(DataValue::List(items));
                }
                None => return Err(parse_error("unterminated list: expected `]`")),
                Some(_) => {
                    return Err(parse_error("expected `,` or `]` in the list"));
                }
            }
        }
    }

    fn parse_map(&mut self) -> Result<DataValue, CodexError> {
        self.pos += 1; // {
        let mut map = Map::new();
        loop {
            self.skip_ws();
            if self.peek() == Some('}') {
                self.pos += 1;
                return Ok(DataValue::Map(map));
            }
            let key = match self.peek() {
                Some('"') => self.parse_string()?,
                Some(c) if c.is_ascii_alphabetic() || c == '_' => self.parse_ident(),
                _ => return Err(parse_error("expected a map key (quoted or an identifier)")),
            };
            self.skip_ws();
            if self.peek() != Some(':') {
                return Err(parse_error("expected `:` after the map key"));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(DataValue::Map(map));
                }
                None => return Err(parse_error("unterminated map: expected `}`")),
                Some(_) => {
                    return Err(parse_error("expected `,` or `}` in the map"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars_lists_and_maps() {
        assert_eq!(
            parse_value("\"text\"").unwrap(),
            DataValue::Str("text".into())
        );
        assert_eq!(parse_value("42").unwrap(), DataValue::Int(42));
        assert_eq!(parse_value("-7").unwrap(), DataValue::Int(-7));
        assert_eq!(parse_value("4.5").unwrap(), DataValue::Float(4.5));
        assert_eq!(parse_value("1e3").unwrap(), DataValue::Float(1000.0));
        assert_eq!(parse_value("true").unwrap(), DataValue::Bool(true));
        assert_eq!(parse_value("null").unwrap(), DataValue::Null);
        assert_eq!(
            parse_value(" [ \"/a\", \"/b\", ] ").unwrap(),
            DataValue::List(vec![
                DataValue::Str("/a".into()),
                DataValue::Str("/b".into())
            ])
        );
        let map = parse_value("{a: 1, \"b c\": [true]}").unwrap();
        match map {
            DataValue::Map(m) => {
                assert_eq!(m.get("a"), Some(&DataValue::Int(1)));
                assert_eq!(
                    m.get("b c"),
                    Some(&DataValue::List(vec![DataValue::Bool(true)]))
                );
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            parse_value("\"a\\nb\\\"c\"").unwrap(),
            DataValue::Str("a\nb\"c".into())
        );
    }

    #[test]
    fn bare_words_and_junk_are_parse_errors() {
        for bad in [
            "word",
            "word ",
            "hello world",
            "1 2",
            "\"unterminated",
            "[1, 2",
            "{a 1}",
            "{a: 1",
            "1.",
        ] {
            let err = parse_value(bad).expect_err(bad);
            assert_eq!(err.code(), ErrorCode::Parse, "{bad}");
        }
        let err = parse_value("http").unwrap_err();
        let msg = err.to_payload().message;
        assert!(msg.contains("bare word"), "{msg}");
        assert!(
            msg.contains("\\(\\\"http\\\")") || msg.contains("quote"),
            "{msg}"
        );
    }
}
