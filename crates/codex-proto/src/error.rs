//! The §17.3 error taxonomy: stable `E_*` codes, their `ContractErrorClass` (§16.9) and the
//! error payload shape the result envelope carries.
//!
//! The code list is §17.3's table plus the round-14 (C87-19) consolidation: `E_TYPE`,
//! `E_REGEX_UNSUPPORTED`, `E_ARG_TYPE`, `E_NO_SUCH_SWITCH`, `E_NOT_ALLOWED`, `E_BUDGET`,
//! `E_ANCHOR_GONE`, `E_ENCODING`, `E_UNSUPPORTED`, `E_TOO_MANY`, `E_UNAVAILABLE`, `E_TCC_DENIED`,
//! `E_DIR_NOT_WRITABLE`, `E_KEYRING_LOCKED` (the phantoms `E_LOCKED`/`E_GRANT` are not present),
//! plus the three M0 codes M0-DoR D2 names for the resolvers: `E_UNKNOWN_DOMAIN`,
//! `E_NOT_MOUNTED`, `E_NO_FACET`.
//!
//! §17.3 requires "every code maps to one `ContractErrorClass` and carries `is_retryable()`", but
//! the edition does not publish the mapping table itself. [`ErrorCode::class`] and
//! [`ErrorCode::is_retryable`] give a total, documented mapping; it is the one place to change
//! when the spec publishes its own.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

use crate::span::Span;

/// A stable error code (§17.3). The wire form is the `E_*` string ([`ErrorCode::as_str`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ErrorCode {
    /// No such cell (carries nearest siblings, edit distance ≤ 2).
    NotFound,
    /// Several cells match a name (carries up to 5 candidates).
    Ambiguous,
    /// Input does not parse (carries the byte span and `line:col`).
    Parse,
    /// No adapter / not writable for the format.
    UnsupportedFormat,
    /// Kind or ownership forbids the write.
    NotWritable,
    /// Owned by a package manager or system daemon.
    Managed,
    /// SIP, root-owned, device: refused by policy.
    Forbidden,
    /// Under a root we do not own.
    NeedsElevation,
    /// Outside the agent's grant.
    GrantDenied,
    /// Confirm-required write the client cannot ask for.
    NeedsConfirm,
    /// Base hash mismatch.
    Conflict,
    /// Value, type or untouched-region failure.
    Validation,
    /// Read of a secret without reveal.
    SecretMasked,
    /// Escapes root, symlink, hardlink or non-regular file.
    UnsafePath,
    /// A cap was exceeded.
    TooLarge,
    /// Resource or file busy.
    Busy,
    /// The operation timed out.
    Timeout,
    /// Post-write verification failed.
    Verify,
    /// Query model differs from the index model.
    IndexVersion,
    /// The epoch moved past the cursor.
    StaleCursor,
    /// A value has no usable type here (§7.11).
    Type,
    /// A regex needs PCRE features the engine does not support.
    RegexUnsupported,
    /// An argument has the wrong type.
    ArgType,
    /// The callee has no such switch.
    NoSuchSwitch,
    /// Not permitted (a declaration refuses it, §7.8).
    NotAllowed,
    /// A budget was exhausted.
    Budget,
    /// The structural anchor of a patch no longer exists.
    AnchorGone,
    /// Text could not be decoded in the expected encoding.
    Encoding,
    /// No provider or implementation supports the operation.
    Unsupported,
    /// Too many items for the operation.
    TooMany,
    /// A required service or resource is unavailable.
    Unavailable,
    /// macOS TCC denied the access (§18.3).
    TccDenied,
    /// The directory itself is not writable.
    DirNotWritable,
    /// The keyring is locked.
    KeyringLocked,
    /// M0: the root is not a registered domain (M0-DoR D2; §7.12 open root).
    UnknownDomain,
    /// M0: the domain has no provider on this machine (R1).
    NotMounted,
    /// M0: the node has no such facet (M0-DoR D2).
    NoFacet,
}

impl ErrorCode {
    /// Every code, in taxonomy order. No duplicates.
    pub const ALL: &'static [ErrorCode] = &[
        ErrorCode::NotFound,
        ErrorCode::Ambiguous,
        ErrorCode::Parse,
        ErrorCode::UnsupportedFormat,
        ErrorCode::NotWritable,
        ErrorCode::Managed,
        ErrorCode::Forbidden,
        ErrorCode::NeedsElevation,
        ErrorCode::GrantDenied,
        ErrorCode::NeedsConfirm,
        ErrorCode::Conflict,
        ErrorCode::Validation,
        ErrorCode::SecretMasked,
        ErrorCode::UnsafePath,
        ErrorCode::TooLarge,
        ErrorCode::Busy,
        ErrorCode::Timeout,
        ErrorCode::Verify,
        ErrorCode::IndexVersion,
        ErrorCode::StaleCursor,
        ErrorCode::Type,
        ErrorCode::RegexUnsupported,
        ErrorCode::ArgType,
        ErrorCode::NoSuchSwitch,
        ErrorCode::NotAllowed,
        ErrorCode::Budget,
        ErrorCode::AnchorGone,
        ErrorCode::Encoding,
        ErrorCode::Unsupported,
        ErrorCode::TooMany,
        ErrorCode::Unavailable,
        ErrorCode::TccDenied,
        ErrorCode::DirNotWritable,
        ErrorCode::KeyringLocked,
        ErrorCode::UnknownDomain,
        ErrorCode::NotMounted,
        ErrorCode::NoFacet,
    ];

    /// The stable wire string (`E_NOT_FOUND`, …).
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorCode::NotFound => "E_NOT_FOUND",
            ErrorCode::Ambiguous => "E_AMBIGUOUS",
            ErrorCode::Parse => "E_PARSE",
            ErrorCode::UnsupportedFormat => "E_UNSUPPORTED_FORMAT",
            ErrorCode::NotWritable => "E_NOT_WRITABLE",
            ErrorCode::Managed => "E_MANAGED",
            ErrorCode::Forbidden => "E_FORBIDDEN",
            ErrorCode::NeedsElevation => "E_NEEDS_ELEVATION",
            ErrorCode::GrantDenied => "E_GRANT_DENIED",
            ErrorCode::NeedsConfirm => "E_NEEDS_CONFIRM",
            ErrorCode::Conflict => "E_CONFLICT",
            ErrorCode::Validation => "E_VALIDATION",
            ErrorCode::SecretMasked => "E_SECRET_MASKED",
            ErrorCode::UnsafePath => "E_UNSAFE_PATH",
            ErrorCode::TooLarge => "E_TOO_LARGE",
            ErrorCode::Busy => "E_BUSY",
            ErrorCode::Timeout => "E_TIMEOUT",
            ErrorCode::Verify => "E_VERIFY",
            ErrorCode::IndexVersion => "E_INDEX_VERSION",
            ErrorCode::StaleCursor => "E_STALE_CURSOR",
            ErrorCode::Type => "E_TYPE",
            ErrorCode::RegexUnsupported => "E_REGEX_UNSUPPORTED",
            ErrorCode::ArgType => "E_ARG_TYPE",
            ErrorCode::NoSuchSwitch => "E_NO_SUCH_SWITCH",
            ErrorCode::NotAllowed => "E_NOT_ALLOWED",
            ErrorCode::Budget => "E_BUDGET",
            ErrorCode::AnchorGone => "E_ANCHOR_GONE",
            ErrorCode::Encoding => "E_ENCODING",
            ErrorCode::Unsupported => "E_UNSUPPORTED",
            ErrorCode::TooMany => "E_TOO_MANY",
            ErrorCode::Unavailable => "E_UNAVAILABLE",
            ErrorCode::TccDenied => "E_TCC_DENIED",
            ErrorCode::DirNotWritable => "E_DIR_NOT_WRITABLE",
            ErrorCode::KeyringLocked => "E_KEYRING_LOCKED",
            ErrorCode::UnknownDomain => "E_UNKNOWN_DOMAIN",
            ErrorCode::NotMounted => "E_NOT_MOUNTED",
            ErrorCode::NoFacet => "E_NO_FACET",
        }
    }

    /// Parse a wire string back to a code.
    pub fn from_code(s: &str) -> Option<ErrorCode> {
        ErrorCode::ALL.iter().copied().find(|c| c.as_str() == s)
    }

    /// The one `ContractErrorClass` this code maps to (§16.9, total over [`ErrorCode::ALL`]).
    ///
    /// The mapping follows what the class decides — the retry and the message:
    /// - `Invalid` — the input is malformed or mistyped (parse, validation, type, argument).
    /// - `Unresolved` — an address or slot does not resolve (not found, ambiguous, no facet, no
    ///   such domain, domain not mounted).
    /// - `Missing` — a capability or format is not available and can be `ensure`d.
    /// - `Denied` — a grant, scope, ownership or policy refuses it.
    /// - `Blocked` — a conflict or a busy resource.
    /// - `Stale` — the graph or index moved (cursor, index model, patch anchor).
    /// - `Failed` — the operation ran and failed (verify, caps, budget, unavailable keyring).
    /// - `Timeout` — it ran out of time.
    pub const fn class(self) -> ContractErrorClass {
        match self {
            ErrorCode::Parse
            | ErrorCode::Validation
            | ErrorCode::Type
            | ErrorCode::ArgType
            | ErrorCode::NoSuchSwitch
            | ErrorCode::Encoding => ContractErrorClass::Invalid,
            ErrorCode::NotFound
            | ErrorCode::Ambiguous
            | ErrorCode::NoFacet
            | ErrorCode::UnknownDomain
            | ErrorCode::NotMounted => ContractErrorClass::Unresolved,
            ErrorCode::Unsupported | ErrorCode::UnsupportedFormat | ErrorCode::RegexUnsupported => {
                ContractErrorClass::Missing
            }
            ErrorCode::Forbidden
            | ErrorCode::GrantDenied
            | ErrorCode::NeedsElevation
            | ErrorCode::NeedsConfirm
            | ErrorCode::TccDenied
            | ErrorCode::SecretMasked
            | ErrorCode::NotWritable
            | ErrorCode::Managed
            | ErrorCode::NotAllowed
            | ErrorCode::DirNotWritable
            | ErrorCode::UnsafePath => ContractErrorClass::Denied,
            ErrorCode::Conflict | ErrorCode::Busy => ContractErrorClass::Blocked,
            ErrorCode::StaleCursor | ErrorCode::IndexVersion | ErrorCode::AnchorGone => {
                ContractErrorClass::Stale
            }
            ErrorCode::Verify
            | ErrorCode::Unavailable
            | ErrorCode::TooLarge
            | ErrorCode::TooMany
            | ErrorCode::Budget
            | ErrorCode::KeyringLocked => ContractErrorClass::Failed,
            ErrorCode::Timeout => ContractErrorClass::Timeout,
        }
    }

    /// Whether retrying the same request can succeed without the caller changing anything.
    ///
    /// Retryable: transient conditions ([`ErrorCode::Busy`], [`ErrorCode::Timeout`],
    /// [`ErrorCode::Unavailable`]), a conflict that clears after a re-plan
    /// ([`ErrorCode::Conflict`]), a stale cursor the client restarts ([`ErrorCode::StaleCursor`])
    /// and a locked keyring that unlocks ([`ErrorCode::KeyringLocked`]). Everything else needs a
    /// different request, a fix, or a human.
    pub const fn is_retryable(self) -> bool {
        matches!(
            self,
            ErrorCode::Busy
                | ErrorCode::Timeout
                | ErrorCode::Unavailable
                | ErrorCode::Conflict
                | ErrorCode::StaleCursor
                | ErrorCode::KeyringLocked
        )
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ErrorCode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        ErrorCode::from_code(s).ok_or_else(|| format!("unknown error code `{s}`"))
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        ErrorCode::from_code(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown error code `{s}`")))
    }
}

/// The classes an error is classified into (§16.9) — the class decides the retry and the
/// message the client shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractErrorClass {
    /// Invalid input: schema, syntax, type or argument.
    Invalid,
    /// An address or slot did not resolve.
    Unresolved,
    /// A binary, capability or format is missing (with an `ensure` option).
    Missing,
    /// A grant, scope, ownership or policy refusal.
    Denied,
    /// A conflict or a busy resource blocks the request.
    Blocked,
    /// The graph or index moved under the request.
    Stale,
    /// The tool ran and failed.
    Failed,
    /// The operation timed out.
    Timeout,
    /// The client cancelled it.
    Cancelled,
}

impl ContractErrorClass {
    /// Every class, in §16.9 order.
    pub const ALL: &'static [ContractErrorClass] = &[
        ContractErrorClass::Invalid,
        ContractErrorClass::Unresolved,
        ContractErrorClass::Missing,
        ContractErrorClass::Denied,
        ContractErrorClass::Blocked,
        ContractErrorClass::Stale,
        ContractErrorClass::Failed,
        ContractErrorClass::Timeout,
        ContractErrorClass::Cancelled,
    ];

    /// The §16.9 name (`invalid`, `unresolved`, …).
    pub const fn as_str(self) -> &'static str {
        match self {
            ContractErrorClass::Invalid => "invalid",
            ContractErrorClass::Unresolved => "unresolved",
            ContractErrorClass::Missing => "missing",
            ContractErrorClass::Denied => "denied",
            ContractErrorClass::Blocked => "blocked",
            ContractErrorClass::Stale => "stale",
            ContractErrorClass::Failed => "failed",
            ContractErrorClass::Timeout => "timeout",
            ContractErrorClass::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for ContractErrorClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A per-node error: what `Value::Error` carries (§7.1) and what the envelope's `error` field
/// is (§17.3). `path` is the cell path or file path, as text, so the payload stays flat JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorPayload {
    /// The stable code.
    pub code: ErrorCode,
    /// Human-readable message (never the only field a client keys on).
    pub message: String,
    /// The cell path or file path the error is about, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The byte span (and `line:col`) inside the parsed input, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// A suggested fix or where to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Up to-either-5 candidates for `E_AMBIGUOUS`, or nearest siblings for `E_NOT_FOUND`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<String>,
}

/// §7.1 calls the per-node error `NodeError`; it is the same payload.
pub type NodeError = ErrorPayload;

impl ErrorPayload {
    /// A payload with only a code and a message.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            path: None,
            span: None,
            hint: None,
            candidates: Vec::new(),
        }
    }

    /// Attach the path the error is about.
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Attach a byte span.
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Attach a hint.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Attach candidates.
    pub fn with_candidates<I, S>(mut self, candidates: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.candidates = candidates.into_iter().map(Into::into).collect();
        self
    }

    /// The class this error's code maps to.
    pub const fn class(&self) -> ContractErrorClass {
        self.code.class()
    }

    /// Whether retrying can succeed without a change (from the code).
    pub const fn is_retryable(&self) -> bool {
        self.code.is_retryable()
    }
}

impl fmt::Display for ErrorPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.span {
            Some(span) => write!(f, "{} at {}", self.message, span),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for ErrorPayload {}

/// A parse failure: a message and the byte span (with `line:col`) where it was found. Always
/// carries [`ErrorCode::Parse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// What went wrong.
    pub message: String,
    /// Where in the input it went wrong.
    pub span: Span,
}

impl ParseError {
    /// Build a parse error.
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }

    /// The code of a parse failure: [`ErrorCode::Parse`].
    pub const fn code(&self) -> ErrorCode {
        ErrorCode::Parse
    }

    /// The 1-based line of the failure.
    pub const fn line(&self) -> u32 {
        self.span.line
    }

    /// The 1-based column of the failure.
    pub const fn col(&self) -> u32 {
        self.span.col
    }

    /// The failure as an [`ErrorPayload`] (`path` is filled by the caller when it has one).
    pub fn to_payload(&self) -> ErrorPayload {
        ErrorPayload::new(ErrorCode::Parse, self.message.clone()).with_span(self.span)
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.message, self.span)
    }
}

impl std::error::Error for ParseError {}

/// The typed error enum of T2: the failures codex-proto itself produces, plus the shared shape
/// every later code converts to. Variants named after the §17.3 codes; a variant that needs
/// fields the payload has (`candidates`, `hint`, `span`) keeps them.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CodexError {
    /// `E_PARSE`: the input does not parse.
    #[error("{0}")]
    Parse(ParseError),
    /// `E_NOT_FOUND`: no such cell.
    #[error("no such cell `{path}`")]
    NotFound {
        /// The cell path that did not resolve.
        path: String,
        /// Nearest siblings (edit distance ≤ 2).
        candidates: Vec<String>,
    },
    /// `E_AMBIGUOUS`: several cells match.
    #[error("ambiguous cell `{path}`")]
    Ambiguous {
        /// The name that matched several cells.
        path: String,
        /// Up to five candidates.
        candidates: Vec<String>,
    },
    /// `E_UNKNOWN_DOMAIN`: the root is not a registered domain.
    #[error("unknown domain `{domain}`")]
    UnknownDomain {
        /// The root segment as written.
        domain: String,
    },
    /// `E_NOT_MOUNTED`: the domain exists but has no provider here (R1).
    #[error("domain `{domain}` is not mounted on this machine")]
    NotMounted {
        /// The domain name.
        domain: String,
    },
    /// `E_NO_FACET`: the node has no such facet.
    #[error("no facet `@{facet}`")]
    NoFacet {
        /// The facet name as written (or as requested).
        facet: String,
        /// The cell the facet was requested on, when there is one.
        path: Option<String>,
        /// A suggestion, when one is close enough.
        hint: Option<String>,
    },
    /// Any §17.3 code without its own variant above, carried as its wire payload.
    #[error("{0}")]
    Coded(ErrorPayload),
}

impl CodexError {
    /// The stable code of this error.
    pub const fn code(&self) -> ErrorCode {
        match self {
            CodexError::Parse(_) => ErrorCode::Parse,
            CodexError::NotFound { .. } => ErrorCode::NotFound,
            CodexError::Ambiguous { .. } => ErrorCode::Ambiguous,
            CodexError::UnknownDomain { .. } => ErrorCode::UnknownDomain,
            CodexError::NotMounted { .. } => ErrorCode::NotMounted,
            CodexError::NoFacet { .. } => ErrorCode::NoFacet,
            CodexError::Coded(payload) => payload.code,
        }
    }

    /// The §16.9 class of this error.
    pub const fn class(&self) -> ContractErrorClass {
        self.code().class()
    }

    /// Whether retrying can succeed without a change.
    pub const fn is_retryable(&self) -> bool {
        self.code().is_retryable()
    }

    /// The wire payload for the result envelope (§17.3).
    pub fn to_payload(&self) -> ErrorPayload {
        match self {
            CodexError::Parse(e) => e.to_payload(),
            CodexError::NotFound { path, candidates } => {
                ErrorPayload::new(ErrorCode::NotFound, self.to_string())
                    .with_path(path.clone())
                    .with_candidates(candidates.clone())
            }
            CodexError::Ambiguous { path, candidates } => {
                ErrorPayload::new(ErrorCode::Ambiguous, self.to_string())
                    .with_path(path.clone())
                    .with_candidates(candidates.clone())
            }
            CodexError::UnknownDomain { domain } => {
                ErrorPayload::new(ErrorCode::UnknownDomain, self.to_string())
                    .with_path(domain.clone())
            }
            CodexError::NotMounted { domain } => {
                ErrorPayload::new(ErrorCode::NotMounted, self.to_string()).with_path(domain.clone())
            }
            CodexError::NoFacet { path, hint, .. } => {
                let mut p = ErrorPayload::new(ErrorCode::NoFacet, self.to_string());
                if let Some(path) = path {
                    p = p.with_path(path.clone());
                }
                if let Some(hint) = hint {
                    p = p.with_hint(hint.clone());
                }
                p
            }
            CodexError::Coded(payload) => payload.clone(),
        }
    }
}

impl From<ParseError> for CodexError {
    fn from(e: ParseError) -> Self {
        CodexError::Parse(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_codes_are_unique_and_round_trip_their_wire_form() {
        let mut seen = std::collections::BTreeSet::new();
        for code in ErrorCode::ALL {
            let wire = code.as_str();
            assert!(wire.starts_with("E_"), "{wire} must be an E_* code");
            assert!(seen.insert(wire), "duplicate code {wire}");
            assert_eq!(ErrorCode::from_code(wire), Some(*code));
            assert_eq!(wire.parse::<ErrorCode>(), Ok(*code));
            assert_eq!(code.to_string(), wire);
        }
        assert_eq!(seen.len(), ErrorCode::ALL.len());
    }

    #[test]
    fn taxonomy_carries_the_17_3_table_and_the_round_14_additions() {
        // §17.3 table rows.
        for wire in [
            "E_NOT_FOUND",
            "E_AMBIGUOUS",
            "E_PARSE",
            "E_UNSUPPORTED_FORMAT",
            "E_NOT_WRITABLE",
            "E_MANAGED",
            "E_FORBIDDEN",
            "E_NEEDS_ELEVATION",
            "E_GRANT_DENIED",
            "E_NEEDS_CONFIRM",
            "E_CONFLICT",
            "E_VALIDATION",
            "E_SECRET_MASKED",
            "E_UNSAFE_PATH",
            "E_TOO_LARGE",
            "E_BUSY",
            "E_TIMEOUT",
            "E_VERIFY",
            "E_INDEX_VERSION",
            "E_STALE_CURSOR",
        ] {
            assert!(ErrorCode::from_code(wire).is_some(), "{wire} missing");
        }
        // C87-19 additions.
        for wire in [
            "E_TYPE",
            "E_REGEX_UNSUPPORTED",
            "E_ARG_TYPE",
            "E_NO_SUCH_SWITCH",
            "E_NOT_ALLOWED",
            "E_BUDGET",
            "E_ANCHOR_GONE",
            "E_ENCODING",
            "E_UNSUPPORTED",
            "E_TOO_MANY",
            "E_UNAVAILABLE",
            "E_TCC_DENIED",
            "E_DIR_NOT_WRITABLE",
            "E_KEYRING_LOCKED",
        ] {
            assert!(ErrorCode::from_code(wire).is_some(), "{wire} missing");
        }
        // The phantoms are gone (C87-19 removes E_LOCKED/E_GRANT).
        assert_eq!(ErrorCode::from_code("E_LOCKED"), None);
        assert_eq!(ErrorCode::from_code("E_GRANT"), None);
        // M0's own codes (M0-DoR D2).
        for wire in ["E_UNKNOWN_DOMAIN", "E_NOT_MOUNTED", "E_NO_FACET"] {
            assert!(ErrorCode::from_code(wire).is_some(), "{wire} missing");
        }
        assert_eq!(ErrorCode::ALL.len(), 37);
    }

    #[test]
    fn class_mapping_is_total_and_yields_a_known_class() {
        let classes: std::collections::BTreeSet<&str> =
            ContractErrorClass::ALL.iter().map(|c| c.as_str()).collect();
        for code in ErrorCode::ALL {
            let class = code.class();
            assert!(
                classes.contains(class.as_str()),
                "{} maps to an unknown class",
                code.as_str()
            );
            assert!(!class.as_str().is_empty());
        }
    }

    #[test]
    fn class_mapping_spot_checks() {
        assert_eq!(ErrorCode::Parse.class(), ContractErrorClass::Invalid);
        assert_eq!(ErrorCode::NotFound.class(), ContractErrorClass::Unresolved);
        assert_eq!(ErrorCode::NoFacet.class(), ContractErrorClass::Unresolved);
        assert_eq!(
            ErrorCode::UnsupportedFormat.class(),
            ContractErrorClass::Missing
        );
        assert_eq!(ErrorCode::Managed.class(), ContractErrorClass::Denied);
        assert_eq!(ErrorCode::Conflict.class(), ContractErrorClass::Blocked);
        assert_eq!(ErrorCode::StaleCursor.class(), ContractErrorClass::Stale);
        assert_eq!(ErrorCode::Timeout.class(), ContractErrorClass::Timeout);
        assert_eq!(ErrorCode::Verify.class(), ContractErrorClass::Failed);
    }

    #[test]
    fn retryable_is_only_the_transient_and_recoverable_codes() {
        for code in ErrorCode::ALL {
            let expected = matches!(
                code,
                ErrorCode::Busy
                    | ErrorCode::Timeout
                    | ErrorCode::Unavailable
                    | ErrorCode::Conflict
                    | ErrorCode::StaleCursor
                    | ErrorCode::KeyringLocked
            );
            assert_eq!(code.is_retryable(), expected, "{}", code.as_str());
        }
        assert!(!ErrorCode::Parse.is_retryable());
        assert!(!ErrorCode::NotFound.is_retryable());
        assert!(ErrorCode::Busy.is_retryable());
    }

    #[test]
    fn serde_wire_form_is_the_code_string() {
        let json = serde_json::to_string(&ErrorCode::NotFound).expect("serialise");
        assert_eq!(json, "\"E_NOT_FOUND\"");
        let back: ErrorCode = serde_json::from_str("\"E_NOT_FOUND\"").expect("deserialise");
        assert_eq!(back, ErrorCode::NotFound);
        assert!(serde_json::from_str::<ErrorCode>("\"E_NOPE\"").is_err());
    }

    #[test]
    fn error_payload_serialises_optional_fields_only_when_present() {
        let bare = ErrorPayload::new(ErrorCode::NotFound, "no such cell `x`");
        let json = serde_json::to_value(&bare).expect("serialise");
        assert_eq!(
            json,
            serde_json::json!({"code": "E_NOT_FOUND", "message": "no such cell `x`"})
        );

        let full = ErrorPayload::new(ErrorCode::Ambiguous, "two cells")
            .with_path("env.X")
            .with_span(Span::new(0, 3, 1, 1))
            .with_hint("quote the name")
            .with_candidates(["env.A", "env.B"]);
        let json = serde_json::to_value(&full).expect("serialise");
        assert_eq!(json["code"], "E_AMBIGUOUS");
        assert_eq!(json["path"], "env.X");
        assert_eq!(json["span"]["start"], 0);
        assert_eq!(json["span"]["line"], 1);
        assert_eq!(json["hint"], "quote the name");
        assert_eq!(json["candidates"], serde_json::json!(["env.A", "env.B"]));
        let back: ErrorPayload = serde_json::from_value(json).expect("deserialise");
        assert_eq!(back, full);
    }

    #[test]
    fn payload_carries_class_and_retry() {
        let p = ErrorPayload::new(ErrorCode::Timeout, "timed out");
        assert_eq!(p.class(), ContractErrorClass::Timeout);
        assert!(p.is_retryable());
        assert!(!ErrorPayload::new(ErrorCode::Parse, "bad").is_retryable());
    }

    #[test]
    fn parse_error_carries_span_line_col_and_code() {
        let e = ParseError::new("expected a segment after `.`", Span::new(4, 4, 1, 5));
        assert_eq!(e.code(), ErrorCode::Parse);
        assert_eq!(e.line(), 1);
        assert_eq!(e.col(), 5);
        assert_eq!(e.span.start, 4);
        assert_eq!(
            e.to_string(),
            "expected a segment after `.` 1:5 (bytes 4..4)"
        );
        let p = e.to_payload();
        assert_eq!(p.code, ErrorCode::Parse);
        assert_eq!(p.span, Some(Span::new(4, 4, 1, 5)));
        assert_eq!(CodexError::from(e.clone()).code(), ErrorCode::Parse);
    }

    #[test]
    fn codex_error_codes_and_payloads() {
        let e = CodexError::NotFound {
            path: "env.NOPE".into(),
            candidates: vec!["env.NOPE_".into()],
        };
        assert_eq!(e.code(), ErrorCode::NotFound);
        assert_eq!(e.class(), ContractErrorClass::Unresolved);
        let p = e.to_payload();
        assert_eq!(p.code, ErrorCode::NotFound);
        assert_eq!(p.path.as_deref(), Some("env.NOPE"));
        assert_eq!(p.candidates, vec!["env.NOPE_".to_string()]);

        let e = CodexError::NoFacet {
            facet: "colour".into(),
            path: Some("env.PATH".into()),
            hint: Some("did you mean @desc?".into()),
        };
        assert_eq!(e.code(), ErrorCode::NoFacet);
        let p = e.to_payload();
        assert_eq!(p.path.as_deref(), Some("env.PATH"));
        assert_eq!(p.hint.as_deref(), Some("did you mean @desc?"));

        assert_eq!(
            CodexError::UnknownDomain {
                domain: "nope".into()
            }
            .code(),
            ErrorCode::UnknownDomain
        );
        assert_eq!(
            CodexError::NotMounted {
                domain: "pkg".into()
            }
            .class(),
            ContractErrorClass::Unresolved
        );
        assert!(
            !CodexError::UnknownDomain {
                domain: "nope".into()
            }
            .is_retryable()
        );
    }

    #[test]
    fn coded_carries_every_error_code_with_its_payload() {
        for code in ErrorCode::ALL {
            let payload = ErrorPayload::new(*code, "coded failure");
            let err = CodexError::Coded(payload.clone());
            assert_eq!(err.code(), *code, "{}", code.as_str());
            assert_eq!(err.class(), code.class());
            assert_eq!(err.is_retryable(), code.is_retryable());
            assert_eq!(err.to_payload(), payload);
            assert_eq!(err.to_string(), "coded failure");
        }
    }

    #[test]
    fn coded_payload_fields_round_trip_through_the_error() {
        let payload = ErrorPayload::new(ErrorCode::Validation, "W3 untouched region")
            .with_path("settings.json#daemon.workers")
            .with_span(Span::new(10, 12, 2, 3))
            .with_hint("re-plan against the current file")
            .with_candidates(["daemon.worker", "daemon.work"]);
        let err = CodexError::Coded(payload.clone());
        assert_eq!(err.to_payload(), payload);
        let back = err.to_payload();
        assert_eq!(back.path.as_deref(), Some("settings.json#daemon.workers"));
        assert_eq!(back.span, Some(Span::new(10, 12, 2, 3)));
        assert_eq!(
            back.hint.as_deref(),
            Some("re-plan against the current file")
        );
        assert_eq!(
            back.candidates,
            vec!["daemon.worker".to_string(), "daemon.work".to_string()]
        );
        // Display mirrors ParseError ("message at line:col (bytes a..b)").
        assert_eq!(err.to_string(), "W3 untouched region at 2:3 (bytes 10..12)");
    }
}
