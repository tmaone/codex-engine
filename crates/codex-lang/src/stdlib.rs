//! T114 standard library (L0–L1 pure builtins): a single builtin table shared by function calls
//! `f(x, …)`, pipelines `x |> f(…)` and postfix `x.f(…)` (postfix passes the receiver as the
//! first positional argument). Decisions are recorded in ORD-114 RESULT.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use codex_proto::Span;
use toml_edit::{DocumentMut, Item, Value as TomlValue};

use crate::eval::{Ctx, estimate_heap};
use crate::semantics::{eq_values, is_truthy};
use crate::value::{DurationValue, EvalError, EvalErrorCode, EvalMap, EvalValue, SizeValue};

/// One builtin signature: ordered parameter names, the minimum number of arguments, and the
/// human signature used in arity errors.
struct BuiltinSpec {
    name: &'static str,
    params: &'static [&'static str],
    required: usize,
    signature: &'static str,
}

const BUILTINS: &[BuiltinSpec] = &[
    BuiltinSpec {
        name: "len",
        params: &["xs"],
        required: 1,
        signature: "len(xs)",
    },
    BuiltinSpec {
        name: "first",
        params: &["xs"],
        required: 1,
        signature: "first(xs)",
    },
    BuiltinSpec {
        name: "last",
        params: &["xs"],
        required: 1,
        signature: "last(xs)",
    },
    BuiltinSpec {
        name: "is_empty",
        params: &["x"],
        required: 1,
        signature: "is_empty(x)",
    },
    BuiltinSpec {
        name: "append",
        params: &["xs", "x"],
        required: 2,
        signature: "append(xs, x)",
    },
    BuiltinSpec {
        name: "prepend",
        params: &["xs", "x"],
        required: 2,
        signature: "prepend(xs, x)",
    },
    BuiltinSpec {
        name: "remove_at",
        params: &["xs", "i"],
        required: 2,
        signature: "remove_at(xs, i)",
    },
    BuiltinSpec {
        name: "insert_at",
        params: &["xs", "i", "x"],
        required: 3,
        signature: "insert_at(xs, i, x)",
    },
    BuiltinSpec {
        name: "reverse",
        params: &["xs"],
        required: 1,
        signature: "reverse(xs)",
    },
    BuiltinSpec {
        name: "flatten",
        params: &["xs"],
        required: 1,
        signature: "flatten(xs)",
    },
    BuiltinSpec {
        name: "zip",
        params: &["xs", "ys"],
        required: 2,
        signature: "zip(xs, ys)",
    },
    BuiltinSpec {
        name: "enumerate",
        params: &["xs"],
        required: 1,
        signature: "enumerate(xs)",
    },
    BuiltinSpec {
        name: "take",
        params: &["xs", "n"],
        required: 2,
        signature: "take(xs, n)",
    },
    BuiltinSpec {
        name: "drop",
        params: &["xs", "n"],
        required: 2,
        signature: "drop(xs, n)",
    },
    BuiltinSpec {
        name: "sort",
        params: &["xs", "by"],
        required: 1,
        signature: "sort(xs, by = …)",
    },
    BuiltinSpec {
        name: "unique",
        params: &["xs", "by"],
        required: 1,
        signature: "unique(xs, by = …)",
    },
    BuiltinSpec {
        name: "uniq",
        params: &["xs", "by"],
        required: 1,
        signature: "uniq(xs, by = …)",
    },
    BuiltinSpec {
        name: "group",
        params: &["xs", "by"],
        required: 1,
        signature: "group(xs, by = …)",
    },
    BuiltinSpec {
        name: "map",
        params: &["xs", "f"],
        required: 2,
        signature: "map(xs, f)",
    },
    BuiltinSpec {
        name: "filter",
        params: &["xs", "p"],
        required: 2,
        signature: "filter(xs, p)",
    },
    BuiltinSpec {
        name: "any",
        params: &["xs", "p"],
        required: 2,
        signature: "any(xs, p)",
    },
    BuiltinSpec {
        name: "all",
        params: &["xs", "p"],
        required: 2,
        signature: "all(xs, p)",
    },
    BuiltinSpec {
        name: "find",
        params: &["xs", "p"],
        required: 2,
        signature: "find(xs, p)",
    },
    BuiltinSpec {
        name: "count",
        params: &["xs", "p"],
        required: 1,
        signature: "count(xs, p = …)",
    },
    BuiltinSpec {
        name: "index_of",
        params: &["xs", "v"],
        required: 2,
        signature: "index_of(xs, v)",
    },
    BuiltinSpec {
        name: "intersect",
        params: &["xs", "ys"],
        required: 2,
        signature: "intersect(xs, ys)",
    },
    BuiltinSpec {
        name: "diff",
        params: &["xs", "ys"],
        required: 2,
        signature: "diff(xs, ys)",
    },
    BuiltinSpec {
        name: "union",
        params: &["xs", "ys"],
        required: 2,
        signature: "union(xs, ys)",
    },
    BuiltinSpec {
        name: "fold",
        params: &["xs", "init", "f"],
        required: 3,
        signature: "fold(xs, init, f)",
    },
    BuiltinSpec {
        name: "reduce",
        params: &["xs", "f"],
        required: 2,
        signature: "reduce(xs, f)",
    },
    BuiltinSpec {
        name: "sum",
        params: &["xs"],
        required: 1,
        signature: "sum(xs)",
    },
    BuiltinSpec {
        name: "avg",
        params: &["xs"],
        required: 1,
        signature: "avg(xs)",
    },
    BuiltinSpec {
        name: "min",
        params: &["xs"],
        required: 1,
        signature: "min(xs)",
    },
    BuiltinSpec {
        name: "max",
        params: &["xs"],
        required: 1,
        signature: "max(xs)",
    },
    BuiltinSpec {
        name: "join",
        params: &["xs", "sep"],
        required: 1,
        signature: "join(xs, sep = \":\")",
    },
    BuiltinSpec {
        name: "split",
        params: &["s", "sep"],
        required: 2,
        signature: "split(s, sep)",
    },
    BuiltinSpec {
        name: "lines",
        params: &["s"],
        required: 1,
        signature: "lines(s)",
    },
    BuiltinSpec {
        name: "replace",
        params: &["s", "pat", "rep", "literal"],
        required: 3,
        signature: "replace(s, pat, rep, literal = false)",
    },
    BuiltinSpec {
        name: "upper",
        params: &["s"],
        required: 1,
        signature: "upper(s)",
    },
    BuiltinSpec {
        name: "lower",
        params: &["s"],
        required: 1,
        signature: "lower(s)",
    },
    BuiltinSpec {
        name: "trim",
        params: &["s"],
        required: 1,
        signature: "trim(s)",
    },
    BuiltinSpec {
        name: "starts_with",
        params: &["s", "prefix"],
        required: 2,
        signature: "starts_with(s, prefix)",
    },
    BuiltinSpec {
        name: "ends_with",
        params: &["s", "suffix"],
        required: 2,
        signature: "ends_with(s, suffix)",
    },
    BuiltinSpec {
        name: "contains",
        params: &["haystack", "needle"],
        required: 2,
        signature: "contains(haystack, needle)",
    },
    BuiltinSpec {
        name: "re_match",
        params: &["s", "re"],
        required: 2,
        signature: "re_match(s, re)",
    },
    BuiltinSpec {
        name: "match",
        params: &["s", "re"],
        required: 2,
        signature: "match(s, re)",
    },
    BuiltinSpec {
        name: "intent.plan",
        params: &["s"],
        required: 1,
        signature: "intent.plan(s)",
    },
    BuiltinSpec {
        name: "intent.run",
        params: &["id"],
        required: 1,
        signature: "intent.run(id)",
    },
    BuiltinSpec {
        name: "intent.verify",
        params: &["id"],
        required: 1,
        signature: "intent.verify(id)",
    },
    BuiltinSpec {
        name: "parse.json",
        params: &["s"],
        required: 1,
        signature: "parse.json(s)",
    },
    BuiltinSpec {
        name: "parse_json",
        params: &["s"],
        required: 1,
        signature: "parse_json(s)",
    },
    BuiltinSpec {
        name: "render.json",
        params: &["v"],
        required: 1,
        signature: "render.json(v)",
    },
    BuiltinSpec {
        name: "render_json",
        params: &["v"],
        required: 1,
        signature: "render_json(v)",
    },
    BuiltinSpec {
        name: "parse.toml",
        params: &["s"],
        required: 1,
        signature: "parse.toml(s)",
    },
    BuiltinSpec {
        name: "parse_toml",
        params: &["s"],
        required: 1,
        signature: "parse_toml(s)",
    },
    BuiltinSpec {
        name: "render.toml",
        params: &["v"],
        required: 1,
        signature: "render.toml(v)",
    },
    BuiltinSpec {
        name: "render_toml",
        params: &["v"],
        required: 1,
        signature: "render_toml(v)",
    },
    BuiltinSpec {
        name: "glob",
        params: &["pattern", "s"],
        required: 2,
        signature: "glob(pattern, s)",
    },
    BuiltinSpec {
        name: "exists",
        params: &["path"],
        required: 1,
        signature: "exists(path)",
    },
    BuiltinSpec {
        name: "read",
        params: &["path"],
        required: 1,
        signature: "read(path)",
    },
    BuiltinSpec {
        name: "which",
        params: &["name"],
        required: 1,
        signature: "which(name)",
    },
    BuiltinSpec {
        name: "get",
        params: &["cell"],
        required: 1,
        signature: "get(cell)",
    },
];

fn spec(name: &str) -> Option<&'static BuiltinSpec> {
    BUILTINS.iter().find(|spec| spec.name == name)
}

/// Whether `name` is a standard-library builtin.
pub(crate) fn is_builtin(name: &str) -> bool {
    spec(name).is_some()
}

fn error(code: EvalErrorCode, message: impl Into<String>, span: Span) -> EvalValue {
    EvalValue::Error(EvalError::new(code, message).with_span(span))
}

fn arity_error(spec: &BuiltinSpec, got: usize, span: Span) -> EvalValue {
    error(
        EvalErrorCode::Type,
        format!(
            "arity mismatch: {} expects {}..={} arguments, got {got}",
            spec.signature,
            spec.required,
            spec.params.len()
        ),
        span,
    )
}

fn bind(
    spec: &BuiltinSpec,
    positional: Vec<EvalValue>,
    named: Vec<(String, EvalValue)>,
    span: Span,
) -> Result<Vec<Option<EvalValue>>, EvalValue> {
    let got = positional.len() + named.len();
    if positional.len() > spec.params.len() {
        return Err(arity_error(spec, got, span));
    }
    let mut slots: Vec<Option<EvalValue>> = vec![None; spec.params.len()];
    for (index, value) in positional.into_iter().enumerate() {
        slots[index] = Some(value);
    }
    for (name, value) in named {
        let Some(index) = spec.params.iter().position(|param| *param == name) else {
            return Err(error(
                EvalErrorCode::Type,
                format!(
                    "unknown named argument `{name}` for {} (parameters: {})",
                    spec.signature,
                    spec.params.join(", ")
                ),
                span,
            ));
        };
        if slots[index].is_some() {
            return Err(error(
                EvalErrorCode::Type,
                format!("duplicate argument `{name}` for {}", spec.signature),
                span,
            ));
        }
        slots[index] = Some(value);
    }
    if slots.iter().take(spec.required).any(|slot| slot.is_none()) {
        return Err(arity_error(spec, got, span));
    }
    Ok(slots)
}

fn take(
    slots: &mut [Option<EvalValue>],
    index: usize,
    spec: &BuiltinSpec,
    span: Span,
) -> Result<EvalValue, EvalValue> {
    slots[index].take().ok_or_else(|| {
        error(
            EvalErrorCode::Validation,
            format!("internal: missing argument for {}", spec.signature),
            span,
        )
    })
}

fn take_list(
    slots: &mut [Option<EvalValue>],
    index: usize,
    spec: &BuiltinSpec,
    span: Span,
) -> Result<Vec<EvalValue>, EvalValue> {
    match take(slots, index, spec, span)? {
        EvalValue::List(items) => Ok(items),
        other => Err(error(
            EvalErrorCode::Type,
            format!(
                "{} expects a List, got {}",
                spec.signature,
                other.type_name()
            ),
            span,
        )),
    }
}

fn take_str(
    slots: &mut [Option<EvalValue>],
    index: usize,
    spec: &BuiltinSpec,
    span: Span,
) -> Result<String, EvalValue> {
    match take(slots, index, spec, span)? {
        EvalValue::Str(text) => Ok(text),
        other => Err(error(
            EvalErrorCode::Type,
            format!(
                "{} expects a Str, got {}",
                spec.signature,
                other.type_name()
            ),
            span,
        )),
    }
}

fn take_int(
    slots: &mut [Option<EvalValue>],
    index: usize,
    spec: &BuiltinSpec,
    span: Span,
) -> Result<i64, EvalValue> {
    match take(slots, index, spec, span)? {
        EvalValue::Int(value) => Ok(value),
        other => Err(error(
            EvalErrorCode::Type,
            format!(
                "{} expects an Int, got {}",
                spec.signature,
                other.type_name()
            ),
            span,
        )),
    }
}

fn as_closure(value: EvalValue, spec: &BuiltinSpec, span: Span) -> Result<EvalValue, EvalValue> {
    match value {
        value @ EvalValue::Closure(_) => Ok(value),
        other => Err(error(
            EvalErrorCode::Type,
            format!(
                "{} expects a closure, got {}",
                spec.signature,
                other.type_name()
            ),
            span,
        )),
    }
}

fn call_fn(
    ctx: &mut Ctx,
    callee: &EvalValue,
    args: Vec<EvalValue>,
    span: Span,
) -> Result<EvalValue, EvalValue> {
    match crate::eval::call_closure_value(callee, args, span, ctx)? {
        EvalValue::Error(error) => Err(EvalValue::Error(error)),
        value => Ok(value),
    }
}

fn closure_accepts_two(callee: &EvalValue) -> bool {
    match callee {
        EvalValue::Closure(closure) => {
            let required = closure
                .params
                .iter()
                .filter(|param| param.default.is_none())
                .count();
            required <= 2 && closure.params.len() >= 2
        }
        _ => false,
    }
}

/// Call a predicate/key closure with `(element, index)` when it declares two parameters,
/// otherwise with the element alone.
fn call_with_index(
    ctx: &mut Ctx,
    callee: &EvalValue,
    element: &EvalValue,
    index: usize,
    span: Span,
) -> Result<EvalValue, EvalValue> {
    let args = if closure_accepts_two(callee) {
        vec![element.clone(), EvalValue::Int(index as i64)]
    } else {
        vec![element.clone()]
    };
    call_fn(ctx, callee, args, span)
}

/// Call a fold/reduce closure with `(acc, element)`, adding the index as a third argument when
/// the closure declares three parameters.
fn call_fold(
    ctx: &mut Ctx,
    callee: &EvalValue,
    acc: &EvalValue,
    element: &EvalValue,
    index: usize,
    span: Span,
) -> Result<EvalValue, EvalValue> {
    let accepts_three = match callee {
        EvalValue::Closure(closure) => {
            let required = closure
                .params
                .iter()
                .filter(|param| param.default.is_none())
                .count();
            required <= 3 && closure.params.len() >= 3
        }
        _ => false,
    };
    let args = if accepts_three {
        vec![acc.clone(), element.clone(), EvalValue::Int(index as i64)]
    } else {
        vec![acc.clone(), element.clone()]
    };
    call_fn(ctx, callee, args, span)
}

fn charge(ctx: &mut Ctx, bytes: usize, span: Span) -> Result<(), EvalValue> {
    ctx.builtin_charge(bytes, span)
}

fn step(ctx: &mut Ctx, span: Span) -> Result<(), EvalValue> {
    ctx.builtin_step(span)
}

fn charge_list(ctx: &mut Ctx, len: usize, span: Span) -> Result<(), EvalValue> {
    charge(ctx, len.saturating_mul(24).saturating_add(24), span)
}

fn bound_index(index: i64, len: usize, what: &str, span: Span) -> Result<usize, EvalValue> {
    if index < 0 {
        return Err(error(
            EvalErrorCode::Shape,
            format!("{what}: negative index {index} (length {len})"),
            span,
        ));
    }
    let index = index as usize;
    if index > len {
        return Err(error(
            EvalErrorCode::Shape,
            format!("{what}: index {index} is out of bounds for length {len}"),
            span,
        ));
    }
    Ok(index)
}

fn eq_or_error(left: &EvalValue, right: &EvalValue, span: Span) -> Result<bool, EvalValue> {
    eq_values(left, right).map_err(|error| EvalValue::Error(error.with_span(span)))
}

fn contains_value(list: &[EvalValue], value: &EvalValue, span: Span) -> Result<bool, EvalValue> {
    for item in list {
        if eq_or_error(item, value, span)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn compare_values(left: &EvalValue, right: &EvalValue, span: Span) -> Result<Ordering, EvalValue> {
    let ordering = match (left, right) {
        (EvalValue::Int(a), EvalValue::Int(b)) => a.cmp(b),
        (EvalValue::Float(a), EvalValue::Float(b)) => {
            if a.is_nan() || b.is_nan() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                    span,
                ));
            }
            a.partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        (EvalValue::Int(a), EvalValue::Float(b)) => {
            if b.is_nan() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                    span,
                ));
            }
            (*a as f64).partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        (EvalValue::Float(a), EvalValue::Int(b)) => {
            if a.is_nan() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                    span,
                ));
            }
            a.partial_cmp(&(*b as f64)).unwrap_or(Ordering::Equal)
        }
        (EvalValue::Str(a), EvalValue::Str(b)) => a.cmp(b),
        (EvalValue::Size(a), EvalValue::Size(b)) => a.bytes.cmp(&b.bytes),
        (EvalValue::Duration(a), EvalValue::Duration(b)) => a.nanos.cmp(&b.nanos),
        (EvalValue::Percent(a), EvalValue::Percent(b)) => {
            if a.is_nan() || b.is_nan() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                    span,
                ));
            }
            a.partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        _ => {
            return Err(error(
                EvalErrorCode::Type,
                format!(
                    "cannot order {} with {}",
                    left.type_name(),
                    right.type_name()
                ),
                span,
            ));
        }
    };
    Ok(ordering)
}

fn merge_sort_pairs(
    pairs: &mut [(EvalValue, EvalValue)],
    scratch: &mut [(EvalValue, EvalValue)],
    span: Span,
) -> Result<(), EvalValue> {
    let len = pairs.len();
    if len <= 1 {
        return Ok(());
    }
    let mid = len / 2;
    merge_sort_pairs(&mut pairs[..mid], scratch, span)?;
    merge_sort_pairs(&mut pairs[mid..], scratch, span)?;
    let mut left = 0;
    let mut right = mid;
    let mut out = 0;
    while left < mid && right < len {
        let ordering = compare_values(&pairs[left].0, &pairs[right].0, span)?;
        if ordering != Ordering::Greater {
            scratch[out] = pairs[left].clone();
            left += 1;
        } else {
            scratch[out] = pairs[right].clone();
            right += 1;
        }
        out += 1;
    }
    while left < mid {
        scratch[out] = pairs[left].clone();
        left += 1;
        out += 1;
    }
    while right < len {
        scratch[out] = pairs[right].clone();
        right += 1;
        out += 1;
    }
    pairs.clone_from_slice(&scratch[..len]);
    Ok(())
}

fn sort_list(
    items: Vec<EvalValue>,
    by: Option<EvalValue>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<Vec<EvalValue>, EvalValue> {
    let mut pairs: Vec<(EvalValue, EvalValue)> = Vec::with_capacity(items.len());
    for (index, item) in items.into_iter().enumerate() {
        step(ctx, span)?;
        let key = match &by {
            Some(callee) => call_with_index(ctx, callee, &item, index, span)?,
            None => item.clone(),
        };
        pairs.push((key, item));
    }
    let mut scratch = vec![(EvalValue::Null, EvalValue::Null); pairs.len()];
    merge_sort_pairs(&mut pairs, &mut scratch, span)?;
    Ok(pairs.into_iter().map(|(_, value)| value).collect())
}

fn json_to_value(value: &serde_json::Value, span: Span) -> Result<EvalValue, EvalValue> {
    Ok(match value {
        serde_json::Value::Null => EvalValue::Null,
        serde_json::Value::Bool(flag) => EvalValue::Bool(*flag),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                EvalValue::Int(int)
            } else if let Some(float) = number.as_f64() {
                EvalValue::Float(float)
            } else {
                return Err(error(
                    EvalErrorCode::Validation,
                    "JSON number is out of range",
                    span,
                ));
            }
        }
        serde_json::Value::String(text) => EvalValue::Str(text.clone()),
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(json_to_value(item, span)?);
            }
            EvalValue::List(out)
        }
        serde_json::Value::Object(object) => {
            let mut out = EvalMap::new();
            for (key, item) in object {
                out.insert(key.clone(), json_to_value(item, span)?);
            }
            EvalValue::Map(out)
        }
    })
}

fn value_to_json(value: &EvalValue, span: Span) -> Result<serde_json::Value, EvalValue> {
    Ok(match value {
        EvalValue::Null => serde_json::Value::Null,
        EvalValue::Bool(flag) => serde_json::Value::Bool(*flag),
        EvalValue::Int(int) => serde_json::Value::Number((*int).into()),
        EvalValue::Float(float) => {
            let Some(number) = serde_json::Number::from_f64(*float) else {
                return Err(error(
                    EvalErrorCode::Validation,
                    "non-finite Float cannot be rendered as JSON",
                    span,
                ));
            };
            serde_json::Value::Number(number)
        }
        EvalValue::Str(text) => serde_json::Value::String(text.clone()),
        EvalValue::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(value_to_json(item, span)?);
            }
            serde_json::Value::Array(out)
        }
        EvalValue::Map(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map.iter() {
                out.insert(key.to_string(), value_to_json(item, span)?);
            }
            serde_json::Value::Object(out)
        }
        other => {
            return Err(error(
                EvalErrorCode::Type,
                format!("{} cannot be rendered as JSON", other.type_name()),
                span,
            ));
        }
    })
}

fn toml_value_to_value(value: &TomlValue, span: Span) -> Result<EvalValue, EvalValue> {
    Ok(match value {
        TomlValue::String(text) => EvalValue::Str(text.value().clone()),
        TomlValue::Integer(int) => EvalValue::Int(*int.value()),
        TomlValue::Float(float) => EvalValue::Float(*float.value()),
        TomlValue::Boolean(flag) => EvalValue::Bool(*flag.value()),
        TomlValue::Datetime(_) => {
            return Err(error(
                EvalErrorCode::Type,
                "TOML datetimes are not supported by the evaluator",
                span,
            ));
        }
        TomlValue::Array(array) => {
            let mut out = Vec::with_capacity(array.len());
            for item in array.iter() {
                out.push(toml_value_to_value(item, span)?);
            }
            EvalValue::List(out)
        }
        TomlValue::InlineTable(table) => {
            let mut out = EvalMap::new();
            for (key, item) in table.iter() {
                out.insert(key.to_string(), toml_value_to_value(item, span)?);
            }
            EvalValue::Map(out)
        }
    })
}

fn toml_item_to_value(value: &Item, span: Span) -> Result<EvalValue, EvalValue> {
    match value {
        Item::None => Ok(EvalValue::Null),
        Item::Value(value) => toml_value_to_value(value, span),
        Item::Table(table) => {
            let mut out = EvalMap::new();
            for (key, item) in table.iter() {
                out.insert(key.to_string(), toml_item_to_value(item, span)?);
            }
            Ok(EvalValue::Map(out))
        }
        Item::ArrayOfTables(array) => {
            let mut out = Vec::with_capacity(array.len());
            for table in array.iter() {
                let mut map = EvalMap::new();
                for (key, item) in table.iter() {
                    map.insert(key.to_string(), toml_item_to_value(item, span)?);
                }
                out.push(EvalValue::Map(map));
            }
            Ok(EvalValue::List(out))
        }
    }
}

fn value_to_toml(value: &EvalValue, span: Span) -> Result<TomlValue, EvalValue> {
    Ok(match value {
        EvalValue::Bool(flag) => TomlValue::from(*flag),
        EvalValue::Int(int) => TomlValue::from(*int),
        EvalValue::Float(float) => {
            if !float.is_finite() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "non-finite Float cannot be rendered as TOML",
                    span,
                ));
            }
            TomlValue::from(*float)
        }
        EvalValue::Str(text) => TomlValue::from(text.clone()),
        EvalValue::List(items) => {
            let mut array = toml_edit::Array::new();
            for item in items {
                array.push(value_to_toml(item, span)?);
            }
            TomlValue::Array(array)
        }
        EvalValue::Map(map) => {
            let mut table = toml_edit::InlineTable::new();
            for (key, item) in map.iter() {
                table.insert(key, value_to_toml(item, span)?);
            }
            TomlValue::InlineTable(table)
        }
        other => {
            return Err(error(
                EvalErrorCode::Type,
                format!("{} cannot be rendered as TOML", other.type_name()),
                span,
            ));
        }
    })
}

fn glob_regex(pattern: &str) -> Result<regex::Regex, String> {
    let mut out = String::from("(?s)^");
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '[' => {
                out.push('[');
                if let Some('!') = chars.peek() {
                    chars.next();
                    out.push('^');
                }
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == ']' {
                        closed = true;
                        break;
                    }
                    if inner == '\\' || inner == '^' {
                        out.push('\\');
                    }
                    out.push(inner);
                }
                if !closed {
                    return Err("unclosed `[` in glob pattern".to_string());
                }
                out.push(']');
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push_str(&regex::escape(&next.to_string()));
                }
            }
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    out.push('$');
    regex::Regex::new(&out).map_err(|err| err.to_string())
}

fn host_exists(path: &str) -> bool {
    Path::new(path).exists()
}

fn host_read(path: &str, span: Span) -> Result<String, EvalValue> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(error_code(
                EvalErrorCode::NotFound,
                format!("cannot read `{path}`: {error}"),
                span,
            ));
        }
        Err(error) => {
            return Err(error_code(
                EvalErrorCode::Validation,
                format!("cannot read `{path}`: {error}"),
                span,
            ));
        }
    };
    String::from_utf8(bytes).map_err(|_| {
        error_code(
            EvalErrorCode::Encoding,
            format!("`{path}` is not valid UTF-8 (E_ENCODING)"),
            span,
        )
    })
}

fn error_code(code: EvalErrorCode, message: impl Into<String>, span: Span) -> EvalValue {
    error(code, message, span)
}

fn host_which(name: &str) -> Option<PathBuf> {
    if name.contains('/') || name.contains('\\') {
        let path = PathBuf::from(name);
        return if is_executable(&path) {
            Some(path)
        } else {
            None
        };
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Call a builtin with already-evaluated arguments. The caller must have checked
/// [`is_builtin`].
pub(crate) fn call_builtin(
    name: &str,
    positional: Vec<EvalValue>,
    named: Vec<(String, EvalValue)>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    let Some(spec) = spec(name) else {
        return Err(error(
            EvalErrorCode::NotFound,
            format!("unknown builtin `{name}`"),
            span,
        ));
    };
    let mut slots = bind(spec, positional, named, span)?;
    match name {
        "len" => {
            let value = take(&mut slots, 0, spec, span)?;
            let len = match &value {
                EvalValue::List(items) => items.len(),
                EvalValue::Str(text) => text.chars().count(),
                EvalValue::Map(map) => map.len(),
                other => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "len(xs) expects a List, Str or Map, got {}",
                            other.type_name()
                        ),
                        span,
                    ));
                }
            };
            Ok(EvalValue::Int(len as i64))
        }
        "first" | "last" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let item = if name == "first" {
                items.first().cloned()
            } else {
                items.last().cloned()
            };
            item.ok_or_else(|| {
                error(
                    EvalErrorCode::NotFound,
                    format!("{name} of an empty list"),
                    span,
                )
            })
        }
        "is_empty" => {
            let value = take(&mut slots, 0, spec, span)?;
            let empty = match &value {
                EvalValue::List(items) => items.is_empty(),
                EvalValue::Str(text) => text.is_empty(),
                EvalValue::Map(map) => map.is_empty(),
                other => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "is_empty(x) expects a List, Str or Map, got {}",
                            other.type_name()
                        ),
                        span,
                    ));
                }
            };
            Ok(EvalValue::Bool(empty))
        }
        "append" | "prepend" => {
            let mut items = take_list(&mut slots, 0, spec, span)?;
            let value = take(&mut slots, 1, spec, span)?;
            charge_list(ctx, items.len() + 1, span)?;
            if name == "append" {
                items.push(value);
            } else {
                items.insert(0, value);
            }
            Ok(EvalValue::List(items))
        }
        "remove_at" => {
            let mut items = take_list(&mut slots, 0, spec, span)?;
            let index = take_int(&mut slots, 1, spec, span)?;
            let len = items.len();
            if index < 0 || index as usize >= len {
                return Err(error(
                    EvalErrorCode::Shape,
                    format!("remove_at: index {index} is out of bounds for length {len}"),
                    span,
                ));
            }
            charge_list(ctx, len.saturating_sub(1), span)?;
            items.remove(index as usize);
            Ok(EvalValue::List(items))
        }
        "insert_at" => {
            let mut items = take_list(&mut slots, 0, spec, span)?;
            let index = take_int(&mut slots, 1, spec, span)?;
            let value = take(&mut slots, 2, spec, span)?;
            let index = bound_index(index, items.len(), "insert_at", span)?;
            charge_list(ctx, items.len() + 1, span)?;
            items.insert(index, value);
            Ok(EvalValue::List(items))
        }
        "reverse" => {
            let mut items = take_list(&mut slots, 0, spec, span)?;
            charge_list(ctx, items.len(), span)?;
            items.reverse();
            Ok(EvalValue::List(items))
        }
        "flatten" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let mut out = Vec::new();
            let mut bytes = 24usize;
            for item in items {
                step(ctx, span)?;
                match item {
                    EvalValue::List(inner) => {
                        for value in inner {
                            bytes = bytes
                                .saturating_add(16)
                                .saturating_add(estimate_heap(&value));
                            out.push(value);
                        }
                    }
                    value => {
                        bytes = bytes
                            .saturating_add(16)
                            .saturating_add(estimate_heap(&value));
                        out.push(value);
                    }
                }
            }
            charge(ctx, bytes, span)?;
            Ok(EvalValue::List(out))
        }
        "zip" => {
            let left = take_list(&mut slots, 0, spec, span)?;
            let right = take_list(&mut slots, 1, spec, span)?;
            let len = left.len().min(right.len());
            charge_list(ctx, len, span)?;
            charge(ctx, len.saturating_mul(48), span)?;
            let mut out = Vec::with_capacity(len);
            for (l, r) in left.into_iter().zip(right).take(len) {
                step(ctx, span)?;
                out.push(EvalValue::List(vec![l, r]));
            }
            Ok(EvalValue::List(out))
        }
        "enumerate" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            charge_list(ctx, items.len(), span)?;
            charge(ctx, items.len().saturating_mul(48), span)?;
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                out.push(EvalValue::List(vec![EvalValue::Int(index as i64), item]));
            }
            Ok(EvalValue::List(out))
        }
        "take" | "drop" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let count = take_int(&mut slots, 1, spec, span)?;
            if count < 0 {
                return Err(error(
                    EvalErrorCode::Validation,
                    format!("{name} expects a non-negative count, got {count}"),
                    span,
                ));
            }
            let count = (count as usize).min(items.len());
            if name == "take" {
                charge_list(ctx, count, span)?;
                Ok(EvalValue::List(items.into_iter().take(count).collect()))
            } else {
                charge_list(ctx, items.len() - count, span)?;
                Ok(EvalValue::List(items.into_iter().skip(count).collect()))
            }
        }
        "sort" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let by = slots[1]
                .take()
                .map(|value| as_closure(value, spec, span))
                .transpose()?;
            charge_list(ctx, items.len(), span)?;
            charge(ctx, items.len().saturating_mul(16), span)?;
            let sorted = sort_list(items, by, span, ctx)?;
            Ok(EvalValue::List(sorted))
        }
        "unique" | "uniq" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let by = slots[1]
                .take()
                .map(|value| as_closure(value, spec, span))
                .transpose()?;
            let mut keys: Vec<EvalValue> = Vec::new();
            let mut out: Vec<EvalValue> = Vec::new();
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                let key = match &by {
                    Some(callee) => call_with_index(ctx, callee, &item, index, span)?,
                    None => item.clone(),
                };
                let mut seen = false;
                for existing in &keys {
                    if eq_or_error(&key, existing, span)? {
                        seen = true;
                        break;
                    }
                }
                if !seen {
                    charge(ctx, 24usize.saturating_add(estimate_heap(&item)), span)?;
                    keys.push(key);
                    out.push(item);
                }
            }
            Ok(EvalValue::List(out))
        }
        "group" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let by = slots[1]
                .take()
                .map(|value| as_closure(value, spec, span))
                .transpose()?;
            let mut map = EvalMap::new();
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                let key_value = match &by {
                    Some(callee) => call_with_index(ctx, callee, &item, index, span)?,
                    None => item.clone(),
                };
                let EvalValue::Str(key) = key_value else {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "group key must be a Str (a valid Map key), got {}",
                            key_value.type_name()
                        ),
                        span,
                    ));
                };
                charge(
                    ctx,
                    key.len()
                        .saturating_add(estimate_heap(&item))
                        .saturating_add(24),
                    span,
                )?;
                if let Some(EvalValue::List(bucket)) = map.get(&key) {
                    let mut bucket = bucket.clone();
                    bucket.push(item);
                    map.insert(key, EvalValue::List(bucket));
                } else {
                    map.insert(key, EvalValue::List(vec![item]));
                }
            }
            Ok(EvalValue::Map(map))
        }
        "map" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let callee = as_closure(take(&mut slots, 1, spec, span)?, spec, span)?;
            charge_list(ctx, items.len(), span)?;
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                let mapped = call_with_index(ctx, &callee, &item, index, span)?;
                charge(ctx, estimate_heap(&mapped), span)?;
                out.push(mapped);
            }
            Ok(EvalValue::List(out))
        }
        "filter" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let callee = as_closure(take(&mut slots, 1, spec, span)?, spec, span)?;
            let mut out = Vec::new();
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                let keep = call_with_index(ctx, &callee, &item, index, span)?;
                if is_truthy(&keep) {
                    charge(ctx, 24usize.saturating_add(estimate_heap(&item)), span)?;
                    out.push(item);
                }
            }
            Ok(EvalValue::List(out))
        }
        "any" | "all" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let callee = as_closure(take(&mut slots, 1, spec, span)?, spec, span)?;
            let want_all = name == "all";
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                let holds = is_truthy(&call_with_index(ctx, &callee, &item, index, span)?);
                if want_all && !holds {
                    return Ok(EvalValue::Bool(false));
                }
                if !want_all && holds {
                    return Ok(EvalValue::Bool(true));
                }
            }
            Ok(EvalValue::Bool(want_all))
        }
        "find" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let callee = as_closure(take(&mut slots, 1, spec, span)?, spec, span)?;
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                if is_truthy(&call_with_index(ctx, &callee, &item, index, span)?) {
                    charge(ctx, 24usize.saturating_add(estimate_heap(&item)), span)?;
                    return Ok(item);
                }
            }
            Ok(EvalValue::Null)
        }
        "count" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let Some(predicate) = slots[1].take() else {
                return Ok(EvalValue::Int(items.len() as i64));
            };
            let callee = as_closure(predicate, spec, span)?;
            let mut count = 0i64;
            for (index, item) in items.into_iter().enumerate() {
                step(ctx, span)?;
                if is_truthy(&call_with_index(ctx, &callee, &item, index, span)?) {
                    count += 1;
                }
            }
            Ok(EvalValue::Int(count))
        }
        "index_of" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let target = take(&mut slots, 1, spec, span)?;
            for (index, item) in items.iter().enumerate() {
                step(ctx, span)?;
                if eq_or_error(item, &target, span)? {
                    return Ok(EvalValue::Int(index as i64));
                }
            }
            Ok(EvalValue::Int(-1))
        }
        "intersect" | "diff" | "union" => {
            let left = take_list(&mut slots, 0, spec, span)?;
            let right = take_list(&mut slots, 1, spec, span)?;
            let mut out: Vec<EvalValue> = Vec::new();
            match name {
                "intersect" => {
                    for item in left {
                        step(ctx, span)?;
                        if contains_value(&right, &item, span)?
                            && !contains_value(&out, &item, span)?
                        {
                            charge(ctx, estimate_heap(&item), span)?;
                            out.push(item);
                        }
                    }
                }
                "diff" => {
                    for item in left {
                        step(ctx, span)?;
                        if !contains_value(&right, &item, span)?
                            && !contains_value(&out, &item, span)?
                        {
                            charge(ctx, estimate_heap(&item), span)?;
                            out.push(item);
                        }
                    }
                }
                _ => {
                    for item in left.into_iter().chain(right) {
                        step(ctx, span)?;
                        if !contains_value(&out, &item, span)? {
                            charge(ctx, estimate_heap(&item), span)?;
                            out.push(item);
                        }
                    }
                }
            }
            Ok(EvalValue::List(out))
        }
        "fold" | "reduce" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            if name == "fold" {
                let mut acc = take(&mut slots, 1, spec, span)?;
                let callee = as_closure(take(&mut slots, 2, spec, span)?, spec, span)?;
                for (index, item) in items.iter().enumerate() {
                    step(ctx, span)?;
                    acc = call_fold(ctx, &callee, &acc, item, index, span)?;
                }
                Ok(acc)
            } else {
                let callee = as_closure(take(&mut slots, 1, spec, span)?, spec, span)?;
                let mut iter = items.into_iter();
                let Some(mut acc) = iter.next() else {
                    return Err(error(
                        EvalErrorCode::Validation,
                        "reduce of an empty list",
                        span,
                    ));
                };
                for (offset, item) in iter.enumerate() {
                    step(ctx, span)?;
                    acc = call_fold(ctx, &callee, &acc, &item, offset + 1, span)?;
                }
                Ok(acc)
            }
        }
        "sum" | "avg" | "min" | "max" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            if items.is_empty() {
                return match name {
                    "sum" => Ok(EvalValue::Int(0)),
                    _ => Err(error(
                        EvalErrorCode::Validation,
                        format!("{name} of an empty list"),
                        span,
                    )),
                };
            }
            if name == "min" || name == "max" {
                let mut best = items[0].clone();
                for item in &items[1..] {
                    step(ctx, span)?;
                    let ordering = compare_values(item, &best, span)?;
                    let better = if name == "min" {
                        ordering == Ordering::Less
                    } else {
                        ordering == Ordering::Greater
                    };
                    if better {
                        best = item.clone();
                    }
                }
                return Ok(best);
            }
            match &items[0] {
                EvalValue::Size(first) => {
                    let mut total: u128 = 0;
                    for item in &items {
                        step(ctx, span)?;
                        let EvalValue::Size(size) = item else {
                            return Err(error(
                                EvalErrorCode::Type,
                                "sum/avg need a homogeneous Size list",
                                span,
                            ));
                        };
                        total = total.saturating_add(size.bytes as u128);
                    }
                    if name == "sum" {
                        let bytes = u64::try_from(total).map_err(|_| {
                            error(
                                EvalErrorCode::Validation,
                                "Size sum overflows u64 bytes",
                                span,
                            )
                        })?;
                        Ok(EvalValue::Size(SizeValue::new(bytes, first.unit)))
                    } else {
                        let mean = total as f64 / items.len() as f64;
                        let bytes = mean.round() as u64;
                        Ok(EvalValue::Size(SizeValue::new(bytes, first.unit)))
                    }
                }
                EvalValue::Duration(first) => {
                    let mut total: i128 = 0;
                    for item in &items {
                        step(ctx, span)?;
                        let EvalValue::Duration(duration) = item else {
                            return Err(error(
                                EvalErrorCode::Type,
                                "sum/avg need a homogeneous Duration list",
                                span,
                            ));
                        };
                        total = total.saturating_add(duration.nanos);
                    }
                    let nanos = if name == "sum" {
                        total
                    } else {
                        (total as f64 / items.len() as f64).round() as i128
                    };
                    Ok(EvalValue::Duration(DurationValue {
                        nanos,
                        display: first.display,
                    }))
                }
                _ => {
                    let mut int_sum: i128 = 0;
                    let mut float_sum: f64 = 0.0;
                    let mut any_float = false;
                    for item in &items {
                        step(ctx, span)?;
                        match item {
                            EvalValue::Int(value) => {
                                int_sum = int_sum.saturating_add(*value as i128);
                                float_sum += *value as f64;
                            }
                            EvalValue::Float(value) => {
                                any_float = true;
                                float_sum += value;
                            }
                            other => {
                                return Err(error(
                                    EvalErrorCode::Type,
                                    format!(
                                        "{name} expects Int/Float/Size/Duration elements, got {}",
                                        other.type_name()
                                    ),
                                    span,
                                ));
                            }
                        }
                    }
                    if name == "sum" {
                        if any_float {
                            Ok(EvalValue::Float(float_sum))
                        } else {
                            let value = i64::try_from(int_sum).map_err(|_| {
                                error(EvalErrorCode::Validation, "integer sum overflows Int", span)
                            })?;
                            Ok(EvalValue::Int(value))
                        }
                    } else {
                        Ok(EvalValue::Float(float_sum / items.len() as f64))
                    }
                }
            }
        }
        "join" => {
            let items = take_list(&mut slots, 0, spec, span)?;
            let sep = match slots[1].take() {
                Some(EvalValue::Str(sep)) => sep,
                Some(other) => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!("join expects a Str separator, got {}", other.type_name()),
                        span,
                    ));
                }
                None => ":".to_string(),
            };
            let mut out = String::new();
            for (index, item) in items.iter().enumerate() {
                step(ctx, span)?;
                let EvalValue::Str(text) = item else {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "join expects a List of Str, got {} element",
                            item.type_name()
                        ),
                        span,
                    ));
                };
                if index > 0 {
                    out.push_str(&sep);
                }
                out.push_str(text);
            }
            charge(ctx, out.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(out))
        }
        "split" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let sep = take_str(&mut slots, 1, spec, span)?;
            if sep.is_empty() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "split separator must not be empty",
                    span,
                ));
            }
            let parts: Vec<EvalValue> = text
                .split(&sep)
                .map(|part| EvalValue::Str(part.to_string()))
                .collect();
            charge_list(ctx, parts.len(), span)?;
            let bytes: usize = parts
                .iter()
                .map(|part| match part {
                    EvalValue::Str(text) => text.len().saturating_add(24),
                    _ => 24,
                })
                .sum();
            charge(ctx, bytes, span)?;
            Ok(EvalValue::List(parts))
        }
        "lines" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let parts: Vec<EvalValue> = text
                .lines()
                .map(|line| EvalValue::Str(line.to_string()))
                .collect();
            charge_list(ctx, parts.len(), span)?;
            let bytes: usize = parts
                .iter()
                .map(|part| match part {
                    EvalValue::Str(text) => text.len().saturating_add(24),
                    _ => 24,
                })
                .sum();
            charge(ctx, bytes, span)?;
            Ok(EvalValue::List(parts))
        }
        "replace" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let pattern = take(&mut slots, 1, spec, span)?;
            let rep = take_str(&mut slots, 2, spec, span)?;
            let literal = match slots[3].take() {
                Some(EvalValue::Bool(flag)) => flag,
                Some(other) => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "replace literal flag expects a Bool, got {}",
                            other.type_name()
                        ),
                        span,
                    ));
                }
                None => false,
            };
            let out = match pattern {
                EvalValue::Str(pat) => text.replace(&pat, &rep),
                EvalValue::Regex(regex) => {
                    if literal {
                        text.replace(&regex.pattern, &rep)
                    } else {
                        regex.compiled.replace_all(&text, rep.as_str()).into_owned()
                    }
                }
                other => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "replace pattern must be Str or Regex, got {}",
                            other.type_name()
                        ),
                        span,
                    ));
                }
            };
            charge(ctx, out.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(out))
        }
        "re_match" | "match" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let pattern = take(&mut slots, 1, spec, span)?;
            let EvalValue::Regex(regex) = pattern else {
                return Err(error(
                    EvalErrorCode::Type,
                    format!("{name} expects a Regex, got {}", pattern.type_name()),
                    span,
                ));
            };
            let Some(captures) = regex.compiled.captures(&text) else {
                return Ok(EvalValue::Null);
            };
            let mut out = Vec::with_capacity(captures.len());
            for index in 0..captures.len() {
                out.push(match captures.get(index) {
                    Some(matched) => EvalValue::Str(matched.as_str().to_string()),
                    None => EvalValue::Null,
                });
            }
            charge_list(ctx, out.len(), span)?;
            let bytes: usize = out
                .iter()
                .map(|item| match item {
                    EvalValue::Str(text) => text.len().saturating_add(24),
                    _ => 24,
                })
                .sum();
            charge(ctx, bytes, span)?;
            Ok(EvalValue::List(out))
        }
        "upper" | "lower" | "trim" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let out = match name {
                "upper" => text.to_uppercase(),
                "lower" => text.to_lowercase(),
                _ => text.trim().to_string(),
            };
            charge(ctx, out.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(out))
        }
        "starts_with" | "ends_with" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let affix = take_str(&mut slots, 1, spec, span)?;
            Ok(EvalValue::Bool(if name == "starts_with" {
                text.starts_with(&affix)
            } else {
                text.ends_with(&affix)
            }))
        }
        "contains" => {
            let haystack = take(&mut slots, 0, spec, span)?;
            let needle = take(&mut slots, 1, spec, span)?;
            let found = match (&haystack, &needle) {
                (EvalValue::Str(text), EvalValue::Str(part)) => text.contains(part.as_str()),
                (EvalValue::List(items), value) => contains_value(items, value, span)?,
                (EvalValue::Map(map), EvalValue::Str(key)) => map.contains_key(key),
                (EvalValue::Map(_), other) => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!("Map keys are Str; contains got {}", other.type_name()),
                        span,
                    ));
                }
                (other, _) => {
                    return Err(error(
                        EvalErrorCode::Type,
                        format!(
                            "contains expects Str, List or Map, got {}",
                            other.type_name()
                        ),
                        span,
                    ));
                }
            };
            Ok(EvalValue::Bool(found))
        }
        "intent.plan" | "intent.run" | "intent.verify" => {
            // the §8 intent verbs: plan a sentence, run or verify an intent (T170). `intent.run`
            // executes through the contract executor, so it needs the host's write grant
            let arg = take_str(&mut slots, 0, spec, span)?;
            let verb = name.strip_prefix("intent.").unwrap_or(name);
            if verb == "run" && !ctx.write_granted() {
                return Err(error(
                    EvalErrorCode::Validation,
                    "intent.run needs the write grant: this host is read-only",
                    span,
                ));
            }
            let reply = match ctx.intent_call(verb, &arg) {
                Ok(reply) => reply,
                Err(mut failure) => {
                    failure.span = Some(span);
                    return Err(EvalValue::Error(failure));
                }
            };
            let parsed: serde_json::Value = serde_json::from_str(&reply.json).map_err(|err| {
                error(
                    EvalErrorCode::Validation,
                    format!("intent.{verb} returned invalid JSON: {err}"),
                    span,
                )
            })?;
            let value = json_to_value(&parsed, span)?;
            charge(ctx, reply.json.len().saturating_add(64), span)?;
            Ok(value)
        }
        "get" => {
            // the graph-read builtin (T184): read a cell through the host's graph — `get("env.PATH")`
            // returns the value, an absent cell is the typed absence (`null`), never a crash
            let path = take_str(&mut slots, 0, spec, span)?;
            let value = match ctx.read_cell(&path) {
                Ok(value) => value,
                Err(mut failure) => {
                    failure.span = Some(span);
                    return Err(EvalValue::Error(failure));
                }
            };
            charge(ctx, path.len().saturating_add(64), span)?;
            let converted = match value {
                Some(data) => json_to_value(&data.to_json(), span)?,
                None => EvalValue::Null,
            };
            Ok(converted)
        }
        "parse.json" | "parse_json" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
                error(
                    EvalErrorCode::Validation,
                    format!("invalid JSON: {err}"),
                    span,
                )
            })?;
            let value = json_to_value(&parsed, span)?;
            charge(ctx, estimate_heap(&value), span)?;
            Ok(value)
        }
        "render.json" | "render_json" => {
            let value = take(&mut slots, 0, spec, span)?;
            let json = value_to_json(&value, span)?;
            let text = serde_json::to_string(&json).map_err(|err| {
                error(
                    EvalErrorCode::Validation,
                    format!("cannot render JSON: {err}"),
                    span,
                )
            })?;
            charge(ctx, text.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(text))
        }
        "parse.toml" | "parse_toml" => {
            let text = take_str(&mut slots, 0, spec, span)?;
            let document: DocumentMut = text.parse().map_err(|err: toml_edit::TomlError| {
                error(
                    EvalErrorCode::Validation,
                    format!("invalid TOML: {err}"),
                    span,
                )
            })?;
            let mut map = EvalMap::new();
            for (key, item) in document.iter() {
                map.insert(key.to_string(), toml_item_to_value(item, span)?);
            }
            let value = EvalValue::Map(map);
            charge(ctx, estimate_heap(&value), span)?;
            Ok(value)
        }
        "render.toml" | "render_toml" => {
            let value = take(&mut slots, 0, spec, span)?;
            let EvalValue::Map(map) = value else {
                return Err(error(
                    EvalErrorCode::Type,
                    format!(
                        "render.toml expects a Map at the document root, got {}",
                        value.type_name()
                    ),
                    span,
                ));
            };
            let mut document = DocumentMut::new();
            for (key, item) in map.iter() {
                document.insert(key, Item::Value(value_to_toml(item, span)?));
            }
            let text = document.to_string();
            charge(ctx, text.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(text))
        }
        "glob" => {
            let mut pattern = take_str(&mut slots, 0, spec, span)?;
            let mut candidate = take_str(&mut slots, 1, spec, span)?;
            // `glob(pattern, s)` is the documented order; postfix `s.glob(pattern)` passes
            // the receiver first, so swap when only the second argument carries glob syntax.
            if !pattern.contains(['*', '?', '[']) && candidate.contains(['*', '?', '[']) {
                std::mem::swap(&mut pattern, &mut candidate);
            }
            let regex = glob_regex(&pattern).map_err(|message| {
                error(
                    EvalErrorCode::Validation,
                    format!("invalid glob pattern `{pattern}`: {message}"),
                    span,
                )
            })?;
            Ok(EvalValue::Bool(regex.is_match(&candidate)))
        }
        "exists" => {
            let path = take_str(&mut slots, 0, spec, span)?;
            Ok(EvalValue::Bool(host_exists(&path)))
        }
        "read" => {
            let path = take_str(&mut slots, 0, spec, span)?;
            let text = host_read(&path, span)?;
            charge(ctx, text.len().saturating_add(24), span)?;
            Ok(EvalValue::Str(text))
        }
        "which" => {
            let name = take_str(&mut slots, 0, spec, span)?;
            match host_which(&name) {
                Some(path) => {
                    let text = path.to_string_lossy().into_owned();
                    charge(ctx, text.len().saturating_add(24), span)?;
                    Ok(EvalValue::Str(text))
                }
                None => Ok(EvalValue::Null),
            }
        }
        _ => Err(error(
            EvalErrorCode::NotFound,
            format!("unknown builtin `{name}`"),
            span,
        )),
    }
}
