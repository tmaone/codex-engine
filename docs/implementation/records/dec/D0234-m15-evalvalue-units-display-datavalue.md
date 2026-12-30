---
id: "D234"
type: "dec"
title: "M1.5 value layer: EvalValue with display-unit Size/Duration/Percent, Regex, ordered Map, CellPath, Error, Opaque; Display rules; DataValue tagged mapping; regex 1"
status: "agreed"
defined_in: "§8.14"
reason: "M1.5-RESULTS.md (ORD-111)"
refs: ["8.14", "8.3", "17.3"]
---

`EvalValue` (T111): `Null, Bool, Int(i64), Float(f64), Str, Size{bytes, unit}, Duration{nanos, unit}, Percent(0–100), Regex{pattern, flags, compiled}, List, Map (ordered), CellPath, Error{code, message, span}, Opaque`. Units keep their display unit so `4MiB` prints back as written (decimal 10³, binary 2¹⁰; out-of-range percent → `E_VALIDATION`, no clamping). `Display`/`to_text` emits re-parseable source (numbers without trailing `.0`, floats shortest round-trip). `to_data_value`/`from_data_value` map units as a tagged representation and are lossless for the shared kinds; `Regex`/`Error`/`Opaque` are not DataValues. Semantics follow §8.3/§8.14: type-strict equality (Int↔Float compare after widening — the only coercion), NaN never equal/ordered, cross-dimension `E_TYPE` with both units printed, the unit arithmetic table row by row, vector broadcast/pairwise with `E_SHAPE` on length mismatch (Q124: mapped to `ErrorCode::Validation` with an `E_SHAPE:` prefix at the proto boundary). One new dependency: `regex = "1"`.
