//! The §17.3 result envelope: `{ok: true, data, epoch, warnings: []}` on success and
//! `{ok: false, error: {code, message, path?, span?, hint?, candidates?}}` on failure.
//!
//! `Envelope` is the daemon-facing JSON object; the typed errors of [`crate::error::CodexError`]
//! convert into its failure form. The `warnings` list is a list of strings: §17.3 fixes the
//! field (`warnings: []`) but not the element shape, and M0 produces none yet.

use std::fmt;

use serde::de::{self, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use crate::epoch::Epoch;
use crate::error::{CodexError, ErrorPayload};
use crate::value::DataValue;

/// The success arm of the envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct Success {
    /// The result value.
    pub data: DataValue,
    /// The epoch the result was computed in (§9.2 rule 1).
    pub epoch: Epoch,
    /// Non-fatal notes; empty in M0.
    pub warnings: Vec<String>,
}

/// The failure arm of the envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The typed error payload.
    pub error: ErrorPayload,
}

/// A §17.3 result envelope.
#[derive(Debug, Clone, PartialEq)]
pub enum Envelope {
    /// `{ok: true, data, epoch, warnings}`.
    Ok(Success),
    /// `{ok: false, error}`.
    Err(Failure),
}

impl Envelope {
    /// A successful envelope.
    pub fn success(data: DataValue, epoch: Epoch) -> Self {
        Envelope::Ok(Success {
            data,
            epoch,
            warnings: Vec::new(),
        })
    }

    /// A successful envelope with warnings.
    pub fn success_with(
        data: DataValue,
        epoch: Epoch,
        warnings: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Envelope::Ok(Success {
            data,
            epoch,
            warnings: warnings.into_iter().map(Into::into).collect(),
        })
    }

    /// A failing envelope from a typed error.
    pub fn failure(error: &CodexError) -> Self {
        Envelope::Err(Failure {
            error: error.to_payload(),
        })
    }

    /// A failing envelope from a payload.
    pub fn from_payload(error: ErrorPayload) -> Self {
        Envelope::Err(Failure { error })
    }

    /// Wrap a computed result: `Ok` becomes a success at `epoch`, `Err` a failure.
    pub fn from_result(result: Result<DataValue, CodexError>, epoch: Epoch) -> Self {
        match result {
            Ok(data) => Envelope::success(data, epoch),
            Err(error) => Envelope::failure(&error),
        }
    }

    /// Whether this is the success arm.
    pub fn is_ok(&self) -> bool {
        matches!(self, Envelope::Ok(_))
    }

    /// Whether this is the failure arm.
    pub fn is_err(&self) -> bool {
        matches!(self, Envelope::Err(_))
    }

    /// The data, when successful.
    pub fn data(&self) -> Option<&DataValue> {
        match self {
            Envelope::Ok(s) => Some(&s.data),
            Envelope::Err(_) => None,
        }
    }

    /// The error payload, when failed.
    pub fn error(&self) -> Option<&ErrorPayload> {
        match self {
            Envelope::Ok(_) => None,
            Envelope::Err(f) => Some(&f.error),
        }
    }
}

impl From<CodexError> for Envelope {
    fn from(error: CodexError) -> Self {
        Envelope::failure(&error)
    }
}

impl fmt::Display for Envelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match serde_json::to_string(self) {
            Ok(text) => f.write_str(&text),
            Err(_) => match self {
                Envelope::Ok(_) => f.write_str("{\"ok\":true}"),
                Envelope::Err(failure) => write!(f, "{}", failure.error.code),
            },
        }
    }
}

impl Serialize for Envelope {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Envelope::Ok(s) => {
                let mut out = serializer.serialize_map(Some(4))?;
                out.serialize_entry("ok", &true)?;
                out.serialize_entry("data", &s.data)?;
                out.serialize_entry("epoch", &s.epoch)?;
                out.serialize_entry("warnings", &s.warnings)?;
                out.end()
            }
            Envelope::Err(f) => {
                let mut out = serializer.serialize_map(Some(2))?;
                out.serialize_entry("ok", &false)?;
                out.serialize_entry("error", &f.error)?;
                out.end()
            }
        }
    }
}

/// The shape read off the wire before it is validated into an [`Envelope`].
#[derive(Deserialize)]
struct RawEnvelope {
    ok: bool,
    #[serde(default)]
    data: Option<DataValue>,
    #[serde(default)]
    epoch: Option<Epoch>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    error: Option<ErrorPayload>,
}

impl<'de> Deserialize<'de> for Envelope {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawEnvelope::deserialize(deserializer)?;
        if raw.ok {
            if let Some(error) = raw.error {
                return Err(de::Error::custom(format!(
                    "an envelope with `ok: true` must not carry `error` (got {})",
                    error.code
                )));
            }
            let data = raw
                .data
                .ok_or_else(|| de::Error::custom("an envelope with `ok: true` needs `data`"))?;
            let epoch = raw
                .epoch
                .ok_or_else(|| de::Error::custom("an envelope with `ok: true` needs `epoch`"))?;
            Ok(Envelope::Ok(Success {
                data,
                epoch,
                warnings: raw.warnings,
            }))
        } else {
            if raw.data.is_some() {
                return Err(de::Error::custom(
                    "an envelope with `ok: false` must not carry `data`",
                ));
            }
            let error = raw
                .error
                .ok_or_else(|| de::Error::custom("an envelope with `ok: false` needs `error`"))?;
            Ok(Envelope::Err(Failure { error }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::span::Span;

    #[test]
    fn success_envelope_json_shape() {
        let env = Envelope::success(DataValue::Str("/bin:/usr/bin".into()), Epoch::new(3));
        let json = serde_json::to_value(&env).expect("json");
        assert_eq!(
            json,
            serde_json::json!({
                "ok": true,
                "data": "/bin:/usr/bin",
                "epoch": 3,
                "warnings": []
            })
        );
        assert!(env.is_ok());
        assert!(!env.is_err());
        assert_eq!(env.data(), Some(&DataValue::Str("/bin:/usr/bin".into())));
        assert_eq!(env.error(), None);
    }

    #[test]
    fn failure_envelope_json_shape() {
        let error = CodexError::Parse(crate::error::ParseError::new(
            "expected a segment after `.`",
            Span::new(4, 4, 1, 5),
        ));
        let env = Envelope::failure(&error);
        let json = serde_json::to_value(&env).expect("json");
        assert_eq!(
            json,
            serde_json::json!({
                "ok": false,
                "error": {
                    "code": "E_PARSE",
                    "message": "expected a segment after `.`",
                    "span": {"start": 4, "end": 4, "line": 1, "col": 5}
                }
            })
        );
        assert!(env.is_err());
        assert_eq!(env.data(), None);
        assert_eq!(env.error().map(|e| e.code), Some(ErrorCode::Parse));
    }

    #[test]
    fn from_result_wraps_both_arms() {
        let ok: Result<DataValue, CodexError> = Ok(DataValue::Int(1));
        let env = Envelope::from_result(ok, Epoch::new(9));
        assert!(env.is_ok());
        assert_eq!(env.data(), Some(&DataValue::Int(1)));

        let err: Result<DataValue, CodexError> = Err(CodexError::UnknownDomain {
            domain: "nope".into(),
        });
        let env = Envelope::from_result(err, Epoch::new(9));
        assert!(env.is_err());
        assert_eq!(env.error().map(|e| e.code), Some(ErrorCode::UnknownDomain));
        let json = serde_json::to_value(&env).expect("json");
        assert_eq!(json["error"]["code"], "E_UNKNOWN_DOMAIN");
        assert_eq!(json["error"]["path"], "nope");
    }

    #[test]
    fn envelope_round_trips_through_json() {
        let env = Envelope::success_with(DataValue::Int(5), Epoch::new(1), ["partial listing"]);
        let text = serde_json::to_string(&env).expect("json");
        let back: Envelope = serde_json::from_str(&text).expect("parse");
        assert_eq!(back, env);
        assert_eq!(back.to_string(), text);

        let failed = Envelope::from_payload(
            ErrorPayload::new(ErrorCode::NotFound, "no such cell `env.NOPE`")
                .with_path("env.NOPE")
                .with_candidates(["env.PATH", "env.PWD"]),
        );
        let text = serde_json::to_string(&failed).expect("json");
        let back: Envelope = serde_json::from_str(&text).expect("parse");
        assert_eq!(back, failed);
    }

    #[test]
    fn inconsistent_envelopes_are_rejected_not_panicked() {
        assert!(serde_json::from_str::<Envelope>(r#"{"ok": true}"#).is_err());
        assert!(
            serde_json::from_str::<Envelope>(r#"{"ok": true, "data": 1}"#).is_err(),
            "ok:true without epoch"
        );
        assert!(serde_json::from_str::<Envelope>(r#"{"ok": false}"#).is_err());
        assert!(
            serde_json::from_str::<Envelope>(
                r#"{"ok": true, "data": 1, "epoch": 1, "error": {"code": "E_PARSE", "message": "x"}}"#
            )
            .is_err(),
            "ok:true with an error"
        );
        assert!(
            serde_json::from_str::<Envelope>(
                r#"{"ok": false, "data": 1, "error": {"code": "E_PARSE", "message": "x"}}"#
            )
            .is_err(),
            "ok:false with data"
        );
        assert!(
            serde_json::from_str::<Envelope>(r#"{"data": 1, "epoch": 1}"#).is_err(),
            "missing ok"
        );
    }

    #[test]
    fn typed_error_converts_into_an_envelope() {
        let env: Envelope = CodexError::NoFacet {
            facet: "colour".into(),
            path: Some("env.PATH".into()),
            hint: Some("did you mean @desc?".into()),
        }
        .into();
        let json = serde_json::to_value(&env).expect("json");
        assert_eq!(json["ok"], false);
        assert_eq!(json["error"]["code"], "E_NO_FACET");
        assert_eq!(json["error"]["path"], "env.PATH");
        assert_eq!(json["error"]["hint"], "did you mean @desc?");
    }
}
