//! `EvalValue` — the §8.14 runtime value layer (T111), conversions to/from
//! `codex_proto::DataValue`, and the documented text form used by interpolation/printing.
//!
//! Units: `Size` stores bytes plus the display unit it was written/derived in (decimal
//! `kB MB GB TB` = 10³, binary `KiB MiB GiB TiB` = 2¹⁰; `B` is bytes); `Duration` stores
//! nanoseconds (`ns us ms s min h d w`) and an optional display unit; `Percent` stores the
//! numeric percent 0–100.
//!
//! `to_data_value`/`from_data_value` are lossless for the shared kinds (`Null`, `Bool`,
//! `Int`, `Float`, `Str`, `List`, `Map`, `Size`, `Duration`, `Percent`, `Regex`):
//! `Size` maps to `DataValue::Size{bytes, base}` (the display unit is recomputed from the
//! base on the way back), `Duration` to `DataValue::Duration(ns)`, `Percent` to
//! `DataValue::Percent`, `Regex` to `DataValue::Regex{pattern, flags}`, `List`/`Map`
//! recursively. `Error`/`Opaque` convert to an evaluation error (not a `DataValue`),
//! `CellPath` to `DataValue::Ref` when the stored path parses.

use std::fmt;
use std::rc::Rc;

use codex_proto::{
    CodexError, DataValue, Duration as ProtoDuration, ErrorCode, ErrorPayload, Map,
    Percent as ProtoPercent, Regex as ProtoRegex, Size as ProtoSize, SizeBase, Span, parse_path,
};

use crate::eval::ClosureValue;

/// The error codes the value/eval layers raise (§17.3 spellings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvalErrorCode {
    /// `E_TYPE` — wrong kind/type or cross-dimension operation.
    Type,
    /// `E_SHAPE` — vector length mismatch.
    Shape,
    /// `E_VALIDATION` — invalid literal/pattern/value or division by zero.
    Validation,
    /// `E_NOT_FOUND` — an unbound name/cell or missing member.
    NotFound,
    /// `E_BUDGET` — an `EvalBudget` limit (steps, depth, heap, deadline) was hit.
    Budget,
    /// `E_ENCODING` — a read value is not valid UTF-8 (read-only host read).
    Encoding,
    /// `E_TOO_LARGE` — an external capture or file read exceeded its cap.
    TooLarge,
    /// `E_UNSAFE_PATH` — a redirect path is relative/`..`/non-UTF-8 or escapes.
    UnsafePath,
    /// `E_FORBIDDEN` — a redirect is refused by policy (SIP, root-owned, device).
    Forbidden,
    /// `E_MANAGED` — a redirect targets a package-manager/system-managed path.
    Managed,
    /// `E_NEEDS_ELEVATION` — a redirect targets a system directory codex does not own.
    NeedsElevation,
    /// `E_NOT_WRITABLE` — a redirect target or its directory is not writable.
    NotWritable,
    /// `E_PARSE` — a script-supplied address/plan parse failure (host write).
    Parse,
    /// `E_UNSUPPORTED` — the write adapter/gate does not support the requested write.
    Unsupported,
    /// `E_CONFLICT` — the write gate's CAS conflict (after the one re-plan).
    Conflict,
}

impl EvalErrorCode {
    /// The wire spelling (`E_TYPE`, `E_SHAPE`, `E_VALIDATION`, `E_NOT_FOUND`, `E_BUDGET`,
    /// `E_ENCODING`, `E_TOO_LARGE`, `E_UNSAFE_PATH`, `E_FORBIDDEN`, `E_MANAGED`,
    /// `E_NEEDS_ELEVATION`, `E_NOT_WRITABLE`).
    pub const fn as_str(self) -> &'static str {
        match self {
            EvalErrorCode::Type => "E_TYPE",
            EvalErrorCode::Shape => "E_SHAPE",
            EvalErrorCode::Validation => "E_VALIDATION",
            EvalErrorCode::NotFound => "E_NOT_FOUND",
            EvalErrorCode::Budget => "E_BUDGET",
            EvalErrorCode::Encoding => "E_ENCODING",
            EvalErrorCode::TooLarge => "E_TOO_LARGE",
            EvalErrorCode::UnsafePath => "E_UNSAFE_PATH",
            EvalErrorCode::Forbidden => "E_FORBIDDEN",
            EvalErrorCode::Managed => "E_MANAGED",
            EvalErrorCode::NeedsElevation => "E_NEEDS_ELEVATION",
            EvalErrorCode::NotWritable => "E_NOT_WRITABLE",
            EvalErrorCode::Parse => "E_PARSE",
            EvalErrorCode::Unsupported => "E_UNSUPPORTED",
            EvalErrorCode::Conflict => "E_CONFLICT",
        }
    }

    /// The `codex_proto::ErrorCode` used by [`EvalValue::into_result`].
    ///
    /// `codex-proto` has no `Shape` variant (out of T111 scope); `Shape` maps to
    /// `ErrorCode::Validation` with the message carrying the `E_SHAPE:` prefix.
    pub const fn to_wire_code(self) -> ErrorCode {
        match self {
            EvalErrorCode::Type => ErrorCode::Type,
            EvalErrorCode::Shape | EvalErrorCode::Validation => ErrorCode::Validation,
            EvalErrorCode::NotFound => ErrorCode::NotFound,
            EvalErrorCode::Budget => ErrorCode::Budget,
            EvalErrorCode::Encoding => ErrorCode::Encoding,
            EvalErrorCode::TooLarge => ErrorCode::TooLarge,
            EvalErrorCode::UnsafePath => ErrorCode::UnsafePath,
            EvalErrorCode::Forbidden => ErrorCode::Forbidden,
            EvalErrorCode::Managed => ErrorCode::Managed,
            EvalErrorCode::NeedsElevation => ErrorCode::NeedsElevation,
            EvalErrorCode::NotWritable => ErrorCode::NotWritable,
            EvalErrorCode::Parse => ErrorCode::Parse,
            EvalErrorCode::Unsupported => ErrorCode::Unsupported,
            EvalErrorCode::Conflict => ErrorCode::Conflict,
        }
    }

    /// Map a `codex_proto::ErrorCode` back to the evaluator's small code set.
    pub const fn from_wire(code: ErrorCode) -> Self {
        match code {
            ErrorCode::NotFound => EvalErrorCode::NotFound,
            ErrorCode::Type => EvalErrorCode::Type,
            ErrorCode::Validation => EvalErrorCode::Validation,
            ErrorCode::Budget => EvalErrorCode::Budget,
            ErrorCode::Encoding => EvalErrorCode::Encoding,
            ErrorCode::TooLarge => EvalErrorCode::TooLarge,
            ErrorCode::UnsafePath => EvalErrorCode::UnsafePath,
            ErrorCode::Forbidden => EvalErrorCode::Forbidden,
            ErrorCode::Managed => EvalErrorCode::Managed,
            ErrorCode::NeedsElevation => EvalErrorCode::NeedsElevation,
            ErrorCode::NotWritable => EvalErrorCode::NotWritable,
            ErrorCode::Parse => EvalErrorCode::Parse,
            ErrorCode::Unsupported => EvalErrorCode::Unsupported,
            ErrorCode::Conflict => EvalErrorCode::Conflict,
            _ => EvalErrorCode::Validation,
        }
    }
}

impl fmt::Display for EvalErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An evaluation error carried as a value (§8.1/§8.8).
#[derive(Debug, Clone, PartialEq)]
pub struct EvalError {
    /// The §17.3 code.
    pub code: EvalErrorCode,
    /// Human-readable message.
    pub message: String,
    /// The expression span, when known.
    pub span: Option<Span>,
}

impl EvalError {
    /// Build an error without a span.
    pub fn new(code: EvalErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            span: None,
        }
    }

    /// Attach a span.
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// The display unit of a [`SizeValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeUnit {
    /// Bytes (1).
    B,
    /// Decimal kilobyte (10³).
    KB,
    /// Decimal megabyte (10⁶).
    MB,
    /// Decimal gigabyte (10⁹).
    GB,
    /// Decimal terabyte (10¹²).
    TB,
    /// Binary kibibyte (2¹⁰).
    KiB,
    /// Binary mebibyte (2²⁰).
    MiB,
    /// Binary gibibyte (2³⁰).
    GiB,
    /// Binary tebibyte (2⁴⁰).
    TiB,
}

impl SizeUnit {
    /// The suffix used in text (`MB`, `MiB`, …).
    pub const fn suffix(self) -> &'static str {
        match self {
            SizeUnit::B => "B",
            SizeUnit::KB => "KB",
            SizeUnit::MB => "MB",
            SizeUnit::GB => "GB",
            SizeUnit::TB => "TB",
            SizeUnit::KiB => "KiB",
            SizeUnit::MiB => "MiB",
            SizeUnit::GiB => "GiB",
            SizeUnit::TiB => "TiB",
        }
    }

    /// Bytes per unit (decimal 10³, binary 2¹⁰).
    pub const fn factor(self) -> u64 {
        match self {
            SizeUnit::B => 1,
            SizeUnit::KB => 1_000,
            SizeUnit::MB => 1_000_000,
            SizeUnit::GB => 1_000_000_000,
            SizeUnit::TB => 1_000_000_000_000,
            SizeUnit::KiB => 1_024,
            SizeUnit::MiB => 1_048_576,
            SizeUnit::GiB => 1_073_741_824,
            SizeUnit::TiB => 1_099_511_627_776,
        }
    }

    /// The `DataValue::Size` base corresponding to this unit.
    pub const fn base(self) -> SizeBase {
        match self {
            SizeUnit::B | SizeUnit::KB | SizeUnit::MB | SizeUnit::GB | SizeUnit::TB => SizeBase::Si,
            SizeUnit::KiB | SizeUnit::MiB | SizeUnit::GiB | SizeUnit::TiB => SizeBase::Iec,
        }
    }
}

/// A byte size: the byte count plus the unit used for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SizeValue {
    /// Bytes.
    pub bytes: u64,
    /// Display unit (kept so a literal prints back the way it was written).
    pub unit: SizeUnit,
}

impl SizeValue {
    /// Build a size from bytes and a display unit.
    pub const fn new(bytes: u64, unit: SizeUnit) -> Self {
        Self { bytes, unit }
    }
}

impl fmt::Display for SizeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            format_float(self.bytes as f64 / self.unit.factor() as f64),
            self.unit.suffix()
        )
    }
}

/// A duration display unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DurationUnit {
    /// Nanoseconds.
    Ns,
    /// Microseconds.
    Us,
    /// Milliseconds.
    Ms,
    /// Seconds.
    S,
    /// Minutes.
    Min,
    /// Hours.
    H,
    /// Days.
    D,
    /// Weeks.
    W,
}

impl DurationUnit {
    /// The suffix used in text.
    pub const fn suffix(self) -> &'static str {
        match self {
            DurationUnit::Ns => "ns",
            DurationUnit::Us => "us",
            DurationUnit::Ms => "ms",
            DurationUnit::S => "s",
            DurationUnit::Min => "min",
            DurationUnit::H => "h",
            DurationUnit::D => "d",
            DurationUnit::W => "w",
        }
    }

    /// Nanoseconds per unit.
    pub const fn factor(self) -> i128 {
        match self {
            DurationUnit::Ns => 1,
            DurationUnit::Us => 1_000,
            DurationUnit::Ms => 1_000_000,
            DurationUnit::S => 1_000_000_000,
            DurationUnit::Min => 60_000_000_000,
            DurationUnit::H => 3_600_000_000_000,
            DurationUnit::D => 86_400_000_000_000,
            DurationUnit::W => 604_800_000_000_000,
        }
    }
}

/// A duration in nanoseconds with an optional display unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DurationValue {
    /// Nanoseconds.
    pub nanos: i128,
    /// The display unit, when the value came from a single-unit literal or an operation.
    pub display: Option<DurationUnit>,
}

impl DurationValue {
    /// Build from nanoseconds with no preferred display unit.
    pub const fn new(nanos: i128) -> Self {
        Self {
            nanos,
            display: None,
        }
    }

    /// Build from nanoseconds with a preferred display unit.
    pub const fn with_unit(nanos: i128, unit: DurationUnit) -> Self {
        Self {
            nanos,
            display: Some(unit),
        }
    }

    /// A sane display unit for a value that has no preferred one.
    pub fn default_unit(nanos: i128) -> DurationUnit {
        const UNITS: [DurationUnit; 8] = [
            DurationUnit::W,
            DurationUnit::D,
            DurationUnit::H,
            DurationUnit::Min,
            DurationUnit::S,
            DurationUnit::Ms,
            DurationUnit::Us,
            DurationUnit::Ns,
        ];
        for unit in UNITS {
            if nanos % unit.factor() == 0 {
                return unit;
            }
        }
        DurationUnit::Ns
    }
}

impl fmt::Display for DurationValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = self
            .display
            .unwrap_or_else(|| DurationValue::default_unit(self.nanos));
        write!(
            f,
            "{}{}",
            format_float(self.nanos as f64 / unit.factor() as f64),
            unit.suffix()
        )
    }
}

/// A compiled regular expression with its source text and flags.
#[derive(Debug, Clone)]
pub struct RegexValue {
    /// The pattern text (without delimiters).
    pub pattern: String,
    /// Flag letters (`i m s x u`); empty for a plain `/…/` literal.
    pub flags: String,
    /// The compiled expression.
    pub compiled: regex::Regex,
}

impl RegexValue {
    /// Compile a pattern with optional flags (`i m s x u`). Invalid patterns are
    /// `E_VALIDATION`.
    pub fn compile(pattern: &str, flags: &str, span: Option<Span>) -> Result<Self, EvalError> {
        let source = if flags.is_empty() {
            pattern.to_string()
        } else {
            format!("(?{flags}){pattern}")
        };
        let compiled = regex::Regex::new(&source).map_err(|err| {
            let mut error = EvalError::new(
                EvalErrorCode::Validation,
                format!("invalid regex `/{pattern}/`: {err}"),
            );
            if let Some(span) = span {
                error = error.with_span(span);
            }
            error
        })?;
        Ok(Self {
            pattern: pattern.to_string(),
            flags: flags.to_string(),
            compiled,
        })
    }
}

impl fmt::Display for RegexValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "/{}/{}", self.pattern, self.flags)
    }
}

/// An insertion-ordered string-keyed map of [`EvalValue`]s (maps preserve insertion order;
/// re-inserting a key keeps its position).
#[derive(Debug, Clone, Default)]
pub struct EvalMap {
    entries: Vec<(String, EvalValue)>,
}

impl EvalMap {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Insert a value; an existing key keeps its position and its old value is returned.
    pub fn insert(&mut self, key: impl Into<String>, value: EvalValue) -> Option<EvalValue> {
        let key = key.into();
        if let Some((_, slot)) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            return Some(std::mem::replace(slot, value));
        }
        self.entries.push((key, value));
        None
    }

    /// Look up a key.
    pub fn get(&self, key: &str) -> Option<&EvalValue> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Whether a key is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    /// Remove a key, returning its value.
    pub fn remove(&mut self, key: &str) -> Option<EvalValue> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(index).1)
    }

    /// Iterate `(key, value)` in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &EvalValue)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The entries in insertion order.
    pub fn entries(&self) -> &[(String, EvalValue)] {
        &self.entries
    }
}

impl FromIterator<(String, EvalValue)> for EvalMap {
    fn from_iter<I: IntoIterator<Item = (String, EvalValue)>>(iter: I) -> Self {
        let mut map = EvalMap::new();
        for (key, value) in iter {
            map.insert(key, value);
        }
        map
    }
}

/// A runtime value of the language (§8.1/§8.14).
///
/// `PartialEq` is implemented in [`crate::semantics`] with the type-strict equality rules
/// (Int↔Float numeric widening, structural List/Map, NaN never equal).
#[derive(Debug, Clone)]
pub enum EvalValue {
    /// `null`.
    Null,
    /// Boolean.
    Bool(bool),
    /// 64-bit signed integer.
    Int(i64),
    /// 64-bit float.
    Float(f64),
    /// UTF-8 string.
    Str(String),
    /// Dimensioned byte size.
    Size(SizeValue),
    /// Duration.
    Duration(DurationValue),
    /// Percentage, 0–100 inclusive.
    Percent(f64),
    /// Compiled regex with its source and flags.
    Regex(RegexValue),
    /// Ordered list.
    List(Vec<EvalValue>),
    /// Insertion-ordered map.
    Map(EvalMap),
    /// A cell path as written.
    CellPath(String),
    /// A callable closure or lambda (captures its lexical environment by reference-counted
    /// chain; T112).
    Closure(Rc<ClosureValue>),
    /// An evaluation error carried as a value (§8.1/§8.8).
    Error(EvalError),
    /// An opaque tool value the language does not parse.
    Opaque(String),
}

impl EvalValue {
    /// The §8.14 type name as used in error messages and `@type`.
    pub const fn type_name(&self) -> &'static str {
        match self {
            EvalValue::Null => "Null",
            EvalValue::Bool(_) => "Bool",
            EvalValue::Int(_) => "Int",
            EvalValue::Float(_) => "Float",
            EvalValue::Str(_) => "Str",
            EvalValue::Size(_) => "Size",
            EvalValue::Duration(_) => "Duration",
            EvalValue::Percent(_) => "Percent",
            EvalValue::Regex(_) => "Regex",
            EvalValue::List(_) => "List",
            EvalValue::Map(_) => "Map",
            EvalValue::CellPath(_) => "CellPath",
            EvalValue::Closure(_) => "Closure",
            EvalValue::Error(_) => "Error",
            EvalValue::Opaque(_) => "Opaque",
        }
    }

    /// The text form used by interpolation and printing: numbers without a trailing `.0`,
    /// floats shortest round-trip (`NaN`/`inf`/`-inf` spellings), strings unquoted in text
    /// position, lists `[a, b]`, maps `{k: v}`, units with their suffix, regexes `/…/flags`,
    /// errors `CODE: message`.
    pub fn to_text(&self) -> String {
        self.to_string()
    }

    /// Extract the error value, if this is one.
    pub fn as_error(&self) -> Option<&EvalError> {
        match self {
            EvalValue::Error(error) => Some(error),
            _ => None,
        }
    }

    /// Convert to the crate-level `Result` form: an `EvalValue::Error` becomes a
    /// `codex_proto::CodexError` (`E_TYPE` for type errors, `E_VALIDATION` for shape and
    /// validation errors — `E_SHAPE` keeps its spelling in the message because
    /// `codex-proto` has no Shape code); any other value is `Ok(self)`.
    pub fn into_result(self) -> Result<EvalValue, CodexError> {
        match self {
            EvalValue::Error(error) => {
                let message = if error.code == EvalErrorCode::Shape {
                    format!("E_SHAPE: {}", error.message)
                } else {
                    error.message.clone()
                };
                let mut payload = ErrorPayload::new(error.code.to_wire_code(), message);
                if let Some(span) = error.span {
                    payload = payload.with_span(span);
                }
                Err(CodexError::Coded(payload))
            }
            value => Ok(value),
        }
    }

    /// Convert to `codex_proto::DataValue` (lossless for the shared kinds; see the module
    /// docs for the mapping). `Error`, `Opaque`, and an unparsable `CellPath` return an
    /// `E_VALIDATION` error value.
    pub fn to_data_value(&self) -> Result<DataValue, EvalError> {
        match self {
            EvalValue::Null => Ok(DataValue::Null),
            EvalValue::Bool(value) => Ok(DataValue::Bool(*value)),
            EvalValue::Int(value) => Ok(DataValue::Int(*value)),
            EvalValue::Float(value) => Ok(DataValue::Float(*value)),
            EvalValue::Str(value) => Ok(DataValue::Str(value.clone())),
            EvalValue::Size(size) => Ok(DataValue::Size(ProtoSize {
                bytes: size.bytes,
                base: size.unit.base(),
            })),
            EvalValue::Duration(duration) => Ok(DataValue::Duration(ProtoDuration(duration.nanos))),
            EvalValue::Percent(value) => Ok(DataValue::Percent(ProtoPercent(*value))),
            EvalValue::Regex(regex) => Ok(DataValue::Regex(ProtoRegex {
                pattern: regex.pattern.clone(),
                flags: regex.flags.clone(),
            })),
            EvalValue::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(item.to_data_value()?);
                }
                Ok(DataValue::List(out))
            }
            EvalValue::Map(map) => {
                let mut out = Map::new();
                for (key, value) in map.iter() {
                    out.insert(key, value.to_data_value()?);
                }
                Ok(DataValue::Map(out))
            }
            EvalValue::CellPath(path) => match parse_path(path) {
                Ok(parsed) => Ok(DataValue::Ref(parsed)),
                Err(err) => Err(EvalError::new(
                    EvalErrorCode::Validation,
                    format!("cell path `{path}` cannot be stored as `$ref`: {err}"),
                )),
            },
            EvalValue::Closure(_) => Err(EvalError::new(
                EvalErrorCode::Validation,
                "a Closure has no DataValue representation",
            )),
            EvalValue::Error(error) => Err(error.clone()),
            EvalValue::Opaque(text) => Err(EvalError::new(
                EvalErrorCode::Validation,
                format!("opaque value `{text}` has no DataValue representation"),
            )),
        }
    }

    /// Convert from `codex_proto::DataValue`.
    ///
    /// Shared kinds round-trip; sizes/durations take a display unit derived from their
    /// base/value; `DataValue::Error` becomes an error value; kinds with no `EvalValue`
    /// counterpart (`Bytes`, `Path`, `Table`, `Ref`, `Date`, `Range`) are `E_VALIDATION`.
    pub fn from_data_value(value: &DataValue) -> Result<EvalValue, EvalError> {
        match value {
            DataValue::Null => Ok(EvalValue::Null),
            DataValue::Bool(value) => Ok(EvalValue::Bool(*value)),
            DataValue::Int(value) => Ok(EvalValue::Int(*value)),
            DataValue::Float(value) => Ok(EvalValue::Float(*value)),
            DataValue::Str(value) => Ok(EvalValue::Str(value.clone())),
            DataValue::Size(size) => Ok(EvalValue::Size(SizeValue::new(
                size.bytes,
                default_size_unit(size.bytes, size.base),
            ))),
            DataValue::Duration(duration) => Ok(EvalValue::Duration(DurationValue {
                nanos: duration.nanos(),
                display: Some(DurationValue::default_unit(duration.nanos())),
            })),
            DataValue::Percent(percent) => {
                if !percent.0.is_finite() || !(0.0..=100.0).contains(&percent.0) {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        format!("Percent value {}% is outside 0–100", percent.0),
                    ));
                }
                Ok(EvalValue::Percent(percent.0))
            }
            DataValue::Regex(regex) => Ok(EvalValue::Regex(RegexValue::compile(
                &regex.pattern,
                &regex.flags,
                None,
            )?)),
            DataValue::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(EvalValue::from_data_value(item)?);
                }
                Ok(EvalValue::List(out))
            }
            DataValue::Map(map) => {
                let mut out = EvalMap::new();
                for (key, value) in map.iter() {
                    out.insert(key, EvalValue::from_data_value(value)?);
                }
                Ok(EvalValue::Map(out))
            }
            DataValue::Error(payload) => Ok(EvalValue::Error(EvalError {
                code: match payload.code {
                    ErrorCode::Type => EvalErrorCode::Type,
                    _ => EvalErrorCode::Validation,
                },
                message: payload.message.clone(),
                span: payload.span,
            })),
            other => Err(EvalError::new(
                EvalErrorCode::Validation,
                format!(
                    "DataValue kind `{}` has no EvalValue representation",
                    other.type_name()
                ),
            )),
        }
    }
}

impl fmt::Display for EvalValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalValue::Null => f.write_str("null"),
            EvalValue::Bool(value) => f.write_str(if *value { "true" } else { "false" }),
            EvalValue::Int(value) => write!(f, "{value}"),
            EvalValue::Float(value) => f.write_str(&format_float(*value)),
            EvalValue::Str(value) => f.write_str(value),
            EvalValue::Size(size) => write!(f, "{size}"),
            EvalValue::Duration(duration) => write!(f, "{duration}"),
            EvalValue::Percent(value) => write!(f, "{}%", format_float(*value)),
            EvalValue::Regex(regex) => write!(f, "{regex}"),
            EvalValue::List(items) => {
                f.write_str("[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str("]")
            }
            EvalValue::Map(map) => {
                f.write_str("{")?;
                for (index, (key, value)) in map.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{key}: {value}")?;
                }
                f.write_str("}")
            }
            EvalValue::CellPath(path) => f.write_str(path),
            EvalValue::Closure(_) => f.write_str("<closure>"),
            EvalValue::Error(error) => write!(f, "{error}"),
            EvalValue::Opaque(text) => f.write_str(text),
        }
    }
}

/// Shortest round-trip float text without a trailing `.0` (Rust's `Display` for `f64` is
/// already shortest; NaN and infinities use the documented lower-case spellings).
pub(crate) fn format_float(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value == f64::INFINITY {
        "inf".to_string()
    } else if value == f64::NEG_INFINITY {
        "-inf".to_string()
    } else {
        format!("{value}")
    }
}

/// Choose a display unit for a `DataValue::Size` (largest unit of its base that divides the
/// byte count evenly, falling back to `B`).
fn default_size_unit(bytes: u64, base: SizeBase) -> SizeUnit {
    let units: &[SizeUnit] = match base {
        SizeBase::Si => &[
            SizeUnit::TB,
            SizeUnit::GB,
            SizeUnit::MB,
            SizeUnit::KB,
            SizeUnit::B,
        ],
        SizeBase::Iec => &[
            SizeUnit::TiB,
            SizeUnit::GiB,
            SizeUnit::MiB,
            SizeUnit::KiB,
            SizeUnit::B,
        ],
    };
    for unit in units {
        if bytes.is_multiple_of(unit.factor()) {
            return *unit;
        }
    }
    SizeUnit::B
}

fn parse_decimal(input: &str) -> Result<(u128, u32), EvalError> {
    let cleaned = input.replace('_', "");
    if cleaned.is_empty() {
        return Err(EvalError::new(EvalErrorCode::Validation, "empty number"));
    }
    let (mantissa, exponent) = match cleaned.find(['e', 'E']) {
        Some(index) => {
            let exp: i32 = cleaned[index + 1..].parse().map_err(|_| {
                EvalError::new(
                    EvalErrorCode::Validation,
                    format!("invalid exponent in `{input}`"),
                )
            })?;
            (&cleaned[..index], exp)
        }
        None => (cleaned.as_str(), 0),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (mantissa, ""),
    };
    if (int_part.is_empty() && frac_part.is_empty())
        || !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            format!("invalid number `{input}`"),
        ));
    }
    let digits = format!("{int_part}{frac_part}");
    let mut value: u128 = digits.parse().map_err(|_| {
        EvalError::new(
            EvalErrorCode::Validation,
            format!("number `{input}` is too large"),
        )
    })?;
    let mut scale = frac_part.len() as i32 - exponent;
    if scale < 0 {
        for _ in 0..(-scale) {
            value = value.checked_mul(10).ok_or_else(|| {
                EvalError::new(
                    EvalErrorCode::Validation,
                    format!("number `{input}` is too large"),
                )
            })?;
        }
        scale = 0;
    }
    Ok((value, scale as u32))
}

/// Parse a size literal (`4MiB`, `500MB`, `1.5GB`, `2B`) into a [`SizeValue`].
pub fn parse_size_literal(input: &str, span: Option<Span>) -> Result<SizeValue, EvalError> {
    const UNITS: [(SizeUnit, &str); 10] = [
        (SizeUnit::TiB, "TiB"),
        (SizeUnit::GiB, "GiB"),
        (SizeUnit::MiB, "MiB"),
        (SizeUnit::KiB, "KiB"),
        (SizeUnit::TB, "TB"),
        (SizeUnit::GB, "GB"),
        (SizeUnit::MB, "MB"),
        (SizeUnit::KB, "kB"),
        (SizeUnit::KB, "KB"),
        (SizeUnit::B, "B"),
    ];
    let err = |message: String| {
        let error = EvalError::new(EvalErrorCode::Validation, message);
        match span {
            Some(span) => error.with_span(span),
            None => error,
        }
    };
    for (unit, suffix) in UNITS {
        if let Some(number) = input.strip_suffix(suffix) {
            let (value, scale) = parse_decimal(number).map_err(|e| err(e.message))?;
            let factor = unit.factor() as u128;
            let numerator = value
                .checked_mul(factor)
                .ok_or_else(|| err(format!("size literal `{input}` is too large")))?;
            let divisor = 10u128
                .checked_pow(scale)
                .ok_or_else(|| err(format!("size literal `{input}` is too large")))?;
            if numerator % divisor != 0 {
                return Err(err(format!(
                    "size literal `{input}` is not a whole number of bytes"
                )));
            }
            let bytes = numerator / divisor;
            let bytes = u64::try_from(bytes)
                .map_err(|_| err(format!("size literal `{input}` is too large")))?;
            return Ok(SizeValue::new(bytes, unit));
        }
    }
    Err(err(format!("invalid size literal `{input}`")))
}

/// Parse a duration literal (`2s`, `1m30s`, `500ms`, `1h`) into a [`DurationValue`].
pub fn parse_duration_literal(input: &str, span: Option<Span>) -> Result<DurationValue, EvalError> {
    let err = |message: String| {
        let error = EvalError::new(EvalErrorCode::Validation, message);
        match span {
            Some(span) => error.with_span(span),
            None => error,
        }
    };
    let bytes = input.as_bytes();
    let mut index = 0;
    let mut total: i128 = 0;
    let mut segments = 0usize;
    let mut only_unit = None;
    while index < bytes.len() {
        let start = index;
        while index < bytes.len()
            && (bytes[index].is_ascii_digit() || bytes[index] == b'.' || bytes[index] == b'_')
        {
            index += 1;
        }
        if index == start {
            return Err(err(format!("invalid duration literal `{input}`")));
        }
        let number = &input[start..index];
        let unit_start = index;
        while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
            index += 1;
        }
        let unit_text = &input[unit_start..index];
        let unit = match unit_text {
            "ns" => Some(DurationUnit::Ns),
            "us" | "µs" => Some(DurationUnit::Us),
            "ms" => Some(DurationUnit::Ms),
            "s" => Some(DurationUnit::S),
            "min" | "m" => Some(DurationUnit::Min),
            "h" => Some(DurationUnit::H),
            "d" => Some(DurationUnit::D),
            "w" => Some(DurationUnit::W),
            _ => None,
        }
        .ok_or_else(|| err(format!("unknown duration unit `{unit_text}` in `{input}`")))?;
        let (value, scale) = parse_decimal(number).map_err(|e| err(e.message))?;
        let numerator = value
            .checked_mul(unit.factor() as u128)
            .ok_or_else(|| err(format!("duration literal `{input}` is too large")))?;
        let divisor = 10u128
            .checked_pow(scale)
            .ok_or_else(|| err(format!("duration literal `{input}` is too large")))?;
        if numerator % divisor != 0 {
            return Err(err(format!(
                "duration literal `{input}` is not a whole number of nanoseconds"
            )));
        }
        let nanos = i128::try_from(numerator / divisor)
            .map_err(|_| err(format!("duration literal `{input}` is too large")))?;
        total = total
            .checked_add(nanos)
            .ok_or_else(|| err(format!("duration literal `{input}` is too large")))?;
        segments += 1;
        only_unit = Some(unit);
    }
    if segments == 0 {
        return Err(err(format!("invalid duration literal `{input}`")));
    }
    Ok(DurationValue {
        nanos: total,
        display: if segments == 1 { only_unit } else { None },
    })
}

/// Parse a percent literal (`50%`, `12.5%`) into 0–100 inclusive.
pub fn parse_percent_literal(input: &str, span: Option<Span>) -> Result<f64, EvalError> {
    let err = |message: String| {
        let error = EvalError::new(EvalErrorCode::Validation, message);
        match span {
            Some(span) => error.with_span(span),
            None => error,
        }
    };
    let Some(number) = input.strip_suffix('%') else {
        return Err(err(format!("invalid percent literal `{input}`")));
    };
    let value: f64 = number
        .replace('_', "")
        .parse()
        .map_err(|_| err(format!("invalid percent literal `{input}`")))?;
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(err(format!("percent literal `{input}` is outside 0–100")));
    }
    Ok(value)
}
