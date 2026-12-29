---
id: "D226"
type: "dec"
title: "M1 error model: §17.3 ErrorCode is the only catalogue; CodexError gains a generic Coded(ErrorPayload) variant; no E_UNSUPPORTED_OP"
status: "agreed"
defined_in: "§17.3"
reason: "M1-RESULTS.md (ORD-101 answer, T101)"
refs: ["7.3", "24.8"]
---

`codex_proto::ErrorCode` (all 41 §17.3 codes, `ALL`, `class()`, `is_retryable()`) is the only code catalogue; codes are never invented and `ErrorCode` is never extended. `CodexError` stays the typed subset (Parse, NotFound, Ambiguous, UnknownDomain, NotMounted, NoFacet) plus **one generic payload-carrying variant `Coded(ErrorPayload)`** added in T101 with `Display` + `std::error::Error` for `ErrorPayload`, `code()/to_payload()/class()` following the payload, and tests over `ErrorCode::ALL`. Every M1 crate returns `Result<T, CodexError>`: `E_PARSE` via `CodexError::Parse`; every other code via `Coded(ErrorPayload::new(code, msg).with_span/…/path/hint/candidates)`. There is no `E_UNSUPPORTED_OP` in the spec: an op that does not apply carries `E_UNSUPPORTED` (message names the op and target). Rationale: the order text had invented a code; the dev's question was right.
