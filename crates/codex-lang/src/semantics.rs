//! Pure expression semantics over [`EvalValue`]s (§8.3, §8.14).
//!
//! Errors are values: [`evaluate_expr`] returns an `EvalValue` and a failed step is
//! `EvalValue::Error{code, message, span}`; [`EvalValue::into_result`] converts it to the
//! crate-level `Result` when a caller wants `codex_proto::CodexError`. Operators evaluate the
//! left operand first and propagate its error without evaluating the right one; eager `&`/`|`
//! evaluate both (left error still wins). `&&`/`||` short-circuit (`false && …` → `false`,
//! `true || …` → `true`).
//!
//! Decisions (T111): truthiness treats `0` and `0.0` as false, `NaN` as true; equality is
//! type-strict with Int↔Float numeric widening only; `NaN` is never equal (`NaN == NaN` is
//! `false`, `NaN != NaN` is `true`) and ordering involving NaN is `E_VALIDATION`; cross-type
//! equality/order is `E_TYPE`; `Regex`, `Error`, `Opaque`, `CellPath` equality is `E_TYPE`.
//! Arithmetic follows the §8.14 table only plus the symmetric scalar forms noted in the
//! module tests; unsupported pairs are `E_TYPE` naming both operand types/units. Lists
//! broadcast against a scalar element-wise, two lists compare pairwise (length mismatch
//! `E_SHAPE` with both lengths), and `List + List` concatenates. Percent stays within 0–100
//! (`E_VALIDATION` otherwise); division by zero is `E_VALIDATION` and says which division.
//! Regex literals compile at evaluation time (not in the parser); an invalid pattern is
//! `E_VALIDATION` with the literal's span.

use std::fmt::Write as _;

use codex_proto::Span;

use crate::ast::{BinOp, Expr, ExprKind, Literal, MapKey, StrLit, StrPart, UnaryOp};
use crate::value::{
    DurationValue, EvalError, EvalErrorCode, EvalMap, EvalValue, RegexValue, SizeValue,
    parse_duration_literal, parse_percent_literal, parse_size_literal,
};

/// Name lookup for an expression evaluation (T112 supplies real bindings).
pub trait Scope {
    /// Look up a binding by name.
    fn get(&self, name: &str) -> Option<EvalValue>;
}

/// A scope with no bindings.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyScope;

impl Scope for EmptyScope {
    fn get(&self, _name: &str) -> Option<EvalValue> {
        None
    }
}

/// Evaluate an expression against `scope`; failures are [`EvalValue::Error`] values.
pub fn evaluate_expr(expr: &Expr, scope: &dyn Scope) -> EvalValue {
    match &expr.kind {
        ExprKind::Literal(literal) => eval_literal_value(literal, expr.span),
        ExprKind::Str(lit) => eval_str(lit, scope, expr.span),
        ExprKind::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let value = evaluate_expr(item, scope);
                if let EvalValue::Error(error) = value {
                    return EvalValue::Error(error);
                }
                out.push(value);
            }
            EvalValue::List(out)
        }
        ExprKind::Map(entries) => {
            let mut out = EvalMap::new();
            for entry in entries {
                let value = evaluate_expr(&entry.value, scope);
                if let EvalValue::Error(error) = value {
                    return EvalValue::Error(error);
                }
                let key = match &entry.key {
                    MapKey::Ident(key) | MapKey::Str(key) => key.clone(),
                };
                out.insert(key, value);
            }
            EvalValue::Map(out)
        }
        ExprKind::Ident(name) => match scope.get(name) {
            Some(value) => value,
            None => error(
                EvalErrorCode::Validation,
                format!("unbound identifier `{name}`"),
                expr.span,
            ),
        },
        ExprKind::EnvRead(name) => {
            let qualified = format!("env.{name}");
            if let Some(value) = scope.get(&qualified).or_else(|| scope.get(name)) {
                value
            } else {
                error(
                    EvalErrorCode::Validation,
                    format!("unset environment variable `{name}`"),
                    expr.span,
                )
            }
        }
        ExprKind::Unary { op, expr: inner } => eval_unary(*op, inner, scope, expr.span),
        ExprKind::Binary { op, lhs, rhs } => eval_binary(*op, lhs, rhs, scope, expr.span),
        ExprKind::Call { name, .. } => error(
            EvalErrorCode::Validation,
            format!("call `{name}(…)` is not available in the value layer (builtins are T114)"),
            expr.span,
        ),
        ExprKind::Block(_) => error(
            EvalErrorCode::Validation,
            "a block is not available in the value layer (statements are T112)",
            expr.span,
        ),
        ExprKind::Lambda { .. } => error(
            EvalErrorCode::Validation,
            "a lambda is not available in the value layer (closures are T112)",
            expr.span,
        ),
        ExprKind::Range { .. } => error(
            EvalErrorCode::Validation,
            "a range is not available in the value layer (T112/T114)",
            expr.span,
        ),
        ExprKind::Postfix { .. } => error(
            EvalErrorCode::Validation,
            "a postfix step is not available in the value layer (paths are T112, verbs T114)",
            expr.span,
        ),
    }
}

/// §8.3 truthiness: `null`, `false`, `0`, `0.0`, `""`, empty list/map are false; everything
/// else (including `NaN` and error values) is true.
pub fn is_truthy(value: &EvalValue) -> bool {
    match value {
        EvalValue::Null => false,
        EvalValue::Bool(value) => *value,
        EvalValue::Int(value) => *value != 0,
        EvalValue::Float(value) => *value != 0.0,
        EvalValue::Str(value) => !value.is_empty(),
        EvalValue::List(items) => !items.is_empty(),
        EvalValue::Map(map) => !map.is_empty(),
        _ => true,
    }
}

impl PartialEq for EvalValue {
    /// Rust equality mirrors the `==` operator for comparable kinds (type-strict, Int↔Float
    /// widening, structural List/Map, NaN never equal), and compares `Error`, `Regex`,
    /// `Opaque` and `CellPath` structurally so tests can assert error values. The language
    /// `==` operator itself still returns `E_TYPE` for those unorderable kinds.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (EvalValue::Error(a), EvalValue::Error(b)) => a == b,
            (EvalValue::Regex(a), EvalValue::Regex(b)) => {
                a.pattern == b.pattern && a.flags == b.flags
            }
            (EvalValue::Closure(a), EvalValue::Closure(b)) => std::rc::Rc::ptr_eq(a, b),
            (EvalValue::Opaque(a), EvalValue::Opaque(b)) => a == b,
            (EvalValue::CellPath(a), EvalValue::CellPath(b)) => a == b,
            _ => matches!(eq_values(self, other), Ok(true)),
        }
    }
}

fn error(code: EvalErrorCode, message: impl Into<String>, span: Span) -> EvalValue {
    EvalValue::Error(EvalError::new(code, message).with_span(span))
}

fn attach_span(mut error: EvalError, span: Span) -> EvalError {
    if error.span.is_none() {
        error.span = Some(span);
    }
    error
}

fn describe(value: &EvalValue) -> String {
    match value {
        EvalValue::Size(_) | EvalValue::Duration(_) | EvalValue::Percent(_) => {
            format!("{} ({})", value.type_name(), value.to_text())
        }
        _ => value.type_name().to_string(),
    }
}

/// Evaluate a literal to its value (errors for invalid units/patterns/overflow become error
/// values with the literal's span; T112 shares this).
pub(crate) fn eval_literal_value(literal: &Literal, span: Span) -> EvalValue {
    match literal {
        Literal::Number(raw) => {
            let cleaned = raw.replace('_', "");
            if cleaned.contains(['.', 'e', 'E']) {
                match cleaned.parse::<f64>() {
                    Ok(value) if value.is_finite() => EvalValue::Float(value),
                    Ok(_) => error(
                        EvalErrorCode::Validation,
                        format!("float literal `{raw}` is not finite"),
                        span,
                    ),
                    Err(_) => error(
                        EvalErrorCode::Validation,
                        format!("invalid float literal `{raw}`"),
                        span,
                    ),
                }
            } else {
                match cleaned.parse::<i64>() {
                    Ok(value) => EvalValue::Int(value),
                    Err(_) => error(
                        EvalErrorCode::Validation,
                        format!("integer literal `{raw}` is out of range"),
                        span,
                    ),
                }
            }
        }
        Literal::Size(raw) => match parse_size_literal(raw, Some(span)) {
            Ok(size) => EvalValue::Size(size),
            Err(error) => EvalValue::Error(error),
        },
        Literal::Duration(raw) => match parse_duration_literal(raw, Some(span)) {
            Ok(duration) => EvalValue::Duration(duration),
            Err(error) => EvalValue::Error(error),
        },
        Literal::Percent(raw) => match parse_percent_literal(raw, Some(span)) {
            Ok(percent) => EvalValue::Percent(percent),
            Err(error) => EvalValue::Error(error),
        },
        Literal::Bool(value) => EvalValue::Bool(*value),
        Literal::Null => EvalValue::Null,
        Literal::Regex(pattern) => match RegexValue::compile(pattern, "", Some(span)) {
            Ok(regex) => EvalValue::Regex(regex),
            Err(error) => EvalValue::Error(error),
        },
        Literal::Glob(raw) => EvalValue::Opaque(format!("glob:{raw}")),
    }
}

fn eval_str(lit: &StrLit, scope: &dyn Scope, span: Span) -> EvalValue {
    let mut out = String::new();
    for part in &lit.parts {
        match part {
            StrPart::Lit(text) => out.push_str(text),
            StrPart::Expr(expr) => {
                let value = evaluate_expr(expr, scope);
                if let EvalValue::Error(error) = value {
                    return EvalValue::Error(attach_span(error, span));
                }
                out.push_str(&value.to_text());
            }
        }
    }
    EvalValue::Str(out)
}

fn eval_unary(op: UnaryOp, inner: &Expr, scope: &dyn Scope, span: Span) -> EvalValue {
    let value = evaluate_expr(inner, scope);
    if let EvalValue::Error(error) = value {
        return EvalValue::Error(error);
    }
    unary_value(op, &value, span)
}

/// Apply a unary operator to an already-evaluated operand (T112 shares this).
pub(crate) fn unary_value(op: UnaryOp, value: &EvalValue, span: Span) -> EvalValue {
    match op {
        UnaryOp::Not => EvalValue::Bool(!is_truthy(value)),
        UnaryOp::Neg => match value {
            EvalValue::Int(value) => match value.checked_neg() {
                Some(result) => EvalValue::Int(result),
                None => error(
                    EvalErrorCode::Validation,
                    "integer overflow negating i64::MIN",
                    span,
                ),
            },
            EvalValue::Float(value) => EvalValue::Float(-value),
            EvalValue::Duration(duration) => {
                let Some(nanos) = duration.nanos.checked_neg() else {
                    return error(EvalErrorCode::Validation, "duration overflow", span);
                };
                EvalValue::Duration(DurationValue {
                    nanos,
                    display: duration.display,
                })
            }
            other => error(
                EvalErrorCode::Type,
                format!("cannot negate {}", describe(other)),
                span,
            ),
        },
    }
}

fn eval_binary(op: BinOp, lhs: &Expr, rhs: &Expr, scope: &dyn Scope, span: Span) -> EvalValue {
    match op {
        BinOp::AndAnd | BinOp::OrOr => {
            let left = evaluate_expr(lhs, scope);
            if let EvalValue::Error(error) = left {
                return EvalValue::Error(error);
            }
            match op {
                BinOp::AndAnd => {
                    if !is_truthy(&left) {
                        return EvalValue::Bool(false);
                    }
                    let right = evaluate_expr(rhs, scope);
                    if let EvalValue::Error(error) = right {
                        return EvalValue::Error(error);
                    }
                    EvalValue::Bool(is_truthy(&right))
                }
                BinOp::OrOr => {
                    if is_truthy(&left) {
                        return EvalValue::Bool(true);
                    }
                    let right = evaluate_expr(rhs, scope);
                    if let EvalValue::Error(error) = right {
                        return EvalValue::Error(error);
                    }
                    EvalValue::Bool(is_truthy(&right))
                }
                _ => unreachable!(),
            }
        }
        BinOp::And | BinOp::Or => {
            let left = evaluate_expr(lhs, scope);
            if let EvalValue::Error(error) = left {
                return EvalValue::Error(error);
            }
            let right = evaluate_expr(rhs, scope);
            if let EvalValue::Error(error) = right {
                return EvalValue::Error(error);
            }
            let result = if op == BinOp::And {
                is_truthy(&left) && is_truthy(&right)
            } else {
                is_truthy(&left) || is_truthy(&right)
            };
            EvalValue::Bool(result)
        }
        _ => {
            let left = evaluate_expr(lhs, scope);
            if let EvalValue::Error(error) = left {
                return EvalValue::Error(error);
            }
            let right = evaluate_expr(rhs, scope);
            if let EvalValue::Error(error) = right {
                return EvalValue::Error(error);
            }
            binary_values(op, &left, &right, span)
        }
    }
}

/// Apply a non-short-circuit binary operator to already-evaluated operands (T112 shares
/// this: Eq/Ne, ordering, match, `in`, arithmetic; `&&`/`||` and pipelines are handled by
/// the caller).
pub(crate) fn binary_values(
    op: BinOp,
    left: &EvalValue,
    right: &EvalValue,
    span: Span,
) -> EvalValue {
    match op {
        BinOp::Eq | BinOp::Ne => match eq_values(left, right) {
            Ok(equal) => EvalValue::Bool(if op == BinOp::Eq { equal } else { !equal }),
            Err(error) => EvalValue::Error(attach_span(error, span)),
        },
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            vector_binary(left, right, span, |l, r| compare_scalar(op, l, r))
        }
        BinOp::Match | BinOp::NotMatch => {
            let negate = op == BinOp::NotMatch;
            vector_binary(left, right, span, |l, r| match_scalar(l, r, negate))
        }
        BinOp::In => match in_values(left, right) {
            Ok(result) => EvalValue::Bool(result),
            Err(error) => EvalValue::Error(attach_span(error, span)),
        },
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
            arithmetic(op, left, right, span)
        }
        BinOp::Pipe => error(
            EvalErrorCode::Validation,
            "pipeline evaluation needs the evaluator (T112/T114)",
            span,
        ),
        BinOp::AndAnd | BinOp::OrOr | BinOp::And | BinOp::Or => unreachable!(),
    }
}

fn arithmetic(op: BinOp, left: &EvalValue, right: &EvalValue, span: Span) -> EvalValue {
    // `List + List` concatenates; scalar broadcast for other arithmetic.
    if op == BinOp::Add
        && let (EvalValue::List(a), EvalValue::List(b)) = (left, right)
    {
        let mut out = Vec::with_capacity(a.len() + b.len());
        out.extend(a.iter().cloned());
        out.extend(b.iter().cloned());
        return EvalValue::List(out);
    }
    vector_binary(left, right, span, |l, r| arith_scalar(op, l, r))
}

fn vector_binary(
    left: &EvalValue,
    right: &EvalValue,
    span: Span,
    scalar: impl Fn(&EvalValue, &EvalValue) -> Result<EvalValue, EvalError>,
) -> EvalValue {
    match (left, right) {
        (EvalValue::List(a), EvalValue::List(b)) => {
            if a.len() != b.len() {
                return error(
                    EvalErrorCode::Shape,
                    format!(
                        "list length mismatch: {} and {} elements (E_SHAPE)",
                        a.len(),
                        b.len()
                    ),
                    span,
                );
            }
            let mut out = Vec::with_capacity(a.len());
            for (l, r) in a.iter().zip(b.iter()) {
                match scalar(l, r) {
                    Ok(value) => out.push(value),
                    Err(error) => return EvalValue::Error(attach_span(error, span)),
                }
            }
            EvalValue::List(out)
        }
        (EvalValue::List(items), other) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match scalar(item, other) {
                    Ok(value) => out.push(value),
                    Err(error) => return EvalValue::Error(attach_span(error, span)),
                }
            }
            EvalValue::List(out)
        }
        (other, EvalValue::List(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match scalar(other, item) {
                    Ok(value) => out.push(value),
                    Err(error) => return EvalValue::Error(attach_span(error, span)),
                }
            }
            EvalValue::List(out)
        }
        _ => match scalar(left, right) {
            Ok(value) => value,
            Err(error) => EvalValue::Error(attach_span(error, span)),
        },
    }
}

/// The type-strict equality relation used by `==`/`!=` and `in`.
pub fn eq_values(left: &EvalValue, right: &EvalValue) -> Result<bool, EvalError> {
    match (left, right) {
        (EvalValue::Null, EvalValue::Null) => Ok(true),
        (EvalValue::Bool(a), EvalValue::Bool(b)) => Ok(a == b),
        (EvalValue::Int(a), EvalValue::Int(b)) => Ok(a == b),
        (EvalValue::Int(a), EvalValue::Float(b)) => Ok(!b.is_nan() && (*a as f64) == *b),
        (EvalValue::Float(a), EvalValue::Int(b)) => Ok(!a.is_nan() && *a == (*b as f64)),
        (EvalValue::Float(a), EvalValue::Float(b)) => {
            if a.is_nan() || b.is_nan() {
                Ok(false)
            } else {
                Ok(a == b)
            }
        }
        (EvalValue::Str(a), EvalValue::Str(b)) => Ok(a == b),
        (EvalValue::Size(a), EvalValue::Size(b)) => Ok(a.bytes == b.bytes),
        (EvalValue::Duration(a), EvalValue::Duration(b)) => Ok(a.nanos == b.nanos),
        (EvalValue::Percent(a), EvalValue::Percent(b)) => {
            if a.is_nan() || b.is_nan() {
                Ok(false)
            } else {
                Ok(a == b)
            }
        }
        (EvalValue::List(a), EvalValue::List(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for (l, r) in a.iter().zip(b.iter()) {
                if !eq_values(l, r)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (EvalValue::Map(a), EvalValue::Map(b)) => {
            if a.len() != b.len() {
                return Ok(false);
            }
            for (key, value) in a.iter() {
                let Some(other) = b.get(key) else {
                    return Ok(false);
                };
                if !eq_values(value, other)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (EvalValue::Regex(_), EvalValue::Regex(_))
        | (EvalValue::Closure(_), EvalValue::Closure(_))
        | (EvalValue::Error(_), EvalValue::Error(_))
        | (EvalValue::Opaque(_), EvalValue::Opaque(_))
        | (EvalValue::CellPath(_), EvalValue::CellPath(_)) => Err(EvalError::new(
            EvalErrorCode::Type,
            format!(
                "{} values are not comparably typed with `==`",
                left.type_name()
            ),
        )),
        _ => Err(EvalError::new(
            EvalErrorCode::Type,
            format!(
                "cannot compare {} with {} using `==` (type-strict equality)",
                describe(left),
                describe(right)
            ),
        )),
    }
}

fn numeric_cmp(left: &EvalValue, right: &EvalValue) -> Result<std::cmp::Ordering, EvalError> {
    match (left, right) {
        (EvalValue::Int(a), EvalValue::Int(b)) => Ok(a.cmp(b)),
        (EvalValue::Int(a), EvalValue::Float(b)) => {
            if b.is_nan() {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                ));
            }
            Ok((*a as f64)
                .partial_cmp(b)
                .unwrap_or(std::cmp::Ordering::Equal))
        }
        (EvalValue::Float(a), EvalValue::Int(b)) => {
            if a.is_nan() {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                ));
            }
            Ok(a.partial_cmp(&(*b as f64))
                .unwrap_or(std::cmp::Ordering::Equal))
        }
        (EvalValue::Float(a), EvalValue::Float(b)) => {
            if a.is_nan() || b.is_nan() {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "NaN cannot be ordered",
                ));
            }
            Ok(a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        }
        _ => Err(EvalError::new(
            EvalErrorCode::Type,
            format!("cannot order {} with {}", describe(left), describe(right)),
        )),
    }
}

fn compare_scalar(op: BinOp, left: &EvalValue, right: &EvalValue) -> Result<EvalValue, EvalError> {
    let ordering = match (left, right) {
        (EvalValue::Int(_) | EvalValue::Float(_), EvalValue::Int(_) | EvalValue::Float(_)) => {
            Some(numeric_cmp(left, right)?)
        }
        (EvalValue::Str(a), EvalValue::Str(b)) => Some(a.cmp(b)),
        (EvalValue::Size(a), EvalValue::Size(b)) => Some(a.bytes.cmp(&b.bytes)),
        (EvalValue::Duration(a), EvalValue::Duration(b)) => Some(a.nanos.cmp(&b.nanos)),
        (EvalValue::Percent(a), EvalValue::Percent(b)) => {
            if a.is_nan() || b.is_nan() {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "NaN percent cannot be ordered",
                ));
            }
            a.partial_cmp(b)
        }
        _ => None,
    }
    .ok_or_else(|| {
        EvalError::new(
            EvalErrorCode::Type,
            format!(
                "cannot order {} with {} using `{}`",
                describe(left),
                describe(right),
                op.as_str()
            ),
        )
    })?;
    let result = match op {
        BinOp::Lt => ordering.is_lt(),
        BinOp::Le => ordering.is_le(),
        BinOp::Gt => ordering.is_gt(),
        BinOp::Ge => ordering.is_ge(),
        _ => unreachable!(),
    };
    Ok(EvalValue::Bool(result))
}

fn match_scalar(left: &EvalValue, right: &EvalValue, negate: bool) -> Result<EvalValue, EvalError> {
    match (left, right) {
        (EvalValue::Str(text), EvalValue::Regex(regex)) => {
            let matched = regex.compiled.is_match(text);
            Ok(EvalValue::Bool(if negate { !matched } else { matched }))
        }
        _ => Err(EvalError::new(
            EvalErrorCode::Type,
            format!(
                "`~=`/`!~` expects Str ~= Regex, got {} and {}",
                describe(left),
                describe(right)
            ),
        )),
    }
}

fn in_values(left: &EvalValue, right: &EvalValue) -> Result<bool, EvalError> {
    match (left, right) {
        (EvalValue::Str(needle), EvalValue::Str(haystack)) => Ok(haystack.contains(needle)),
        (element, EvalValue::List(items)) => {
            for item in items {
                if eq_values(element, item)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        (EvalValue::Str(key), EvalValue::Map(map)) => Ok(map.contains_key(key)),
        (other, EvalValue::Map(_)) => Err(EvalError::new(
            EvalErrorCode::Type,
            format!("map keys are Str; `in` got {}", describe(other)),
        )),
        _ => Err(EvalError::new(
            EvalErrorCode::Type,
            format!(
                "`in` expects Str in Str, an element in a List, or a key in a Map; got {} and {}",
                describe(left),
                describe(right)
            ),
        )),
    }
}

fn type_mismatch(op: BinOp, left: &EvalValue, right: &EvalValue) -> EvalError {
    EvalError::new(
        EvalErrorCode::Type,
        format!(
            "cannot apply `{}` to {} and {}",
            op.as_str(),
            describe(left),
            describe(right)
        ),
    )
}

fn check_percent(value: f64) -> Result<f64, EvalError> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            format!("percent result {}% is outside 0–100", value),
        ));
    }
    Ok(value)
}

fn size_scaled(
    bytes: u64,
    factor: f64,
    op: BinOp,
    left: &EvalValue,
    right: &EvalValue,
) -> Result<u64, EvalError> {
    if !factor.is_finite() || factor < 0.0 {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            format!(
                "size result from `{}` would be negative or non-finite",
                op.as_str()
            ),
        ));
    }
    let result = bytes as f64 * factor;
    if !result.is_finite() || result > u64::MAX as f64 {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            "size result overflows u64 bytes",
        ));
    }
    let rounded = result.round();
    if rounded < 0.0 || rounded > u64::MAX as f64 {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            "size result overflows u64 bytes",
        ));
    }
    let _ = (left, right);
    Ok(rounded as u64)
}

fn duration_scaled(nanos: i128, factor: f64, op: BinOp) -> Result<i128, EvalError> {
    if !factor.is_finite() {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            format!("duration result from `{}` is non-finite", op.as_str()),
        ));
    }
    let result = nanos as f64 * factor;
    if !result.is_finite() || result > i128::MAX as f64 || result < i128::MIN as f64 {
        return Err(EvalError::new(
            EvalErrorCode::Validation,
            "duration result overflows i128 nanoseconds",
        ));
    }
    Ok(result.round() as i128)
}

fn arith_scalar(op: BinOp, left: &EvalValue, right: &EvalValue) -> Result<EvalValue, EvalError> {
    match (left, right) {
        // Numeric arithmetic: Int stays Int when both are Int; any Float widens.
        (EvalValue::Int(a), EvalValue::Int(b)) => match op {
            BinOp::Add => a
                .checked_add(*b)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new(EvalErrorCode::Validation, "integer overflow")),
            BinOp::Sub => a
                .checked_sub(*b)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new(EvalErrorCode::Validation, "integer overflow")),
            BinOp::Mul => a
                .checked_mul(*b)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new(EvalErrorCode::Validation, "integer overflow")),
            BinOp::Div => {
                if *b == 0 {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "division by zero (Int / Int)",
                    ));
                }
                a.checked_div(*b)
                    .map(EvalValue::Int)
                    .ok_or_else(|| EvalError::new(EvalErrorCode::Validation, "integer overflow"))
            }
            BinOp::Mod => {
                if *b == 0 {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "remainder by zero (Int % Int)",
                    ));
                }
                a.checked_rem(*b)
                    .map(EvalValue::Int)
                    .ok_or_else(|| EvalError::new(EvalErrorCode::Validation, "integer overflow"))
            }
            _ => Err(type_mismatch(op, left, right)),
        },
        (EvalValue::Int(_) | EvalValue::Float(_), EvalValue::Int(_) | EvalValue::Float(_)) => {
            let a = match left {
                EvalValue::Int(value) => *value as f64,
                EvalValue::Float(value) => *value,
                _ => unreachable!(),
            };
            let b = match right {
                EvalValue::Int(value) => *value as f64,
                EvalValue::Float(value) => *value,
                _ => unreachable!(),
            };
            let result = match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if b == 0.0 {
                        return Err(EvalError::new(
                            EvalErrorCode::Validation,
                            "division by zero (Float division)",
                        ));
                    }
                    a / b
                }
                BinOp::Mod => {
                    if b == 0.0 {
                        return Err(EvalError::new(
                            EvalErrorCode::Validation,
                            "remainder by zero (Float remainder)",
                        ));
                    }
                    a % b
                }
                _ => return Err(type_mismatch(op, left, right)),
            };
            Ok(EvalValue::Float(result))
        }
        (EvalValue::Str(a), EvalValue::Str(b)) if op == BinOp::Add => {
            Ok(EvalValue::Str(format!("{a}{b}")))
        }
        // Size arithmetic (§8.14 table).
        (EvalValue::Size(a), EvalValue::Size(b)) => match op {
            BinOp::Add => {
                let bytes = a.bytes.checked_add(b.bytes).ok_or_else(|| {
                    EvalError::new(EvalErrorCode::Validation, "size addition overflows u64")
                })?;
                Ok(EvalValue::Size(SizeValue::new(bytes, a.unit)))
            }
            BinOp::Sub => {
                let bytes = a.bytes.checked_sub(b.bytes).ok_or_else(|| {
                    EvalError::new(
                        EvalErrorCode::Validation,
                        format!("size subtraction {} - {} is negative", a, b),
                    )
                })?;
                Ok(EvalValue::Size(SizeValue::new(bytes, a.unit)))
            }
            BinOp::Div => {
                if b.bytes == 0 {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "division by zero (Size / Size)",
                    ));
                }
                Ok(EvalValue::Float(a.bytes as f64 / b.bytes as f64))
            }
            _ => Err(type_mismatch(op, left, right)),
        },
        (EvalValue::Size(size), EvalValue::Int(factor)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *factor as f64, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Size(size), EvalValue::Float(factor)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *factor, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Int(factor), EvalValue::Size(size)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *factor as f64, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Float(factor), EvalValue::Size(size)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *factor, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Size(size), EvalValue::Int(divisor)) if op == BinOp::Div => {
            if *divisor == 0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Size / Int)",
                ));
            }
            if *divisor < 0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "Size division by a negative Int would be negative",
                ));
            }
            let divisor = *divisor as u128;
            if divisor > u64::MAX as u128 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "Size / Int overflows",
                ));
            }
            let bytes = (size.bytes as u128 / divisor) as u64;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Size(size), EvalValue::Float(divisor)) if op == BinOp::Div => {
            if *divisor == 0.0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Size / Float)",
                ));
            }
            let bytes = size_scaled(size.bytes, 1.0 / *divisor, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Size(size), EvalValue::Percent(percent)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *percent / 100.0, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        (EvalValue::Percent(percent), EvalValue::Size(size)) if op == BinOp::Mul => {
            let bytes = size_scaled(size.bytes, *percent / 100.0, op, left, right)?;
            Ok(EvalValue::Size(SizeValue::new(bytes, size.unit)))
        }
        // Duration arithmetic (§8.14 table).
        (EvalValue::Duration(a), EvalValue::Duration(b)) => match op {
            BinOp::Add => {
                let nanos = a.nanos.checked_add(b.nanos).ok_or_else(|| {
                    EvalError::new(EvalErrorCode::Validation, "duration addition overflows")
                })?;
                Ok(EvalValue::Duration(DurationValue {
                    nanos,
                    display: a.display,
                }))
            }
            BinOp::Sub => {
                let nanos = a.nanos.checked_sub(b.nanos).ok_or_else(|| {
                    EvalError::new(EvalErrorCode::Validation, "duration subtraction overflows")
                })?;
                Ok(EvalValue::Duration(DurationValue {
                    nanos,
                    display: a.display,
                }))
            }
            BinOp::Div => {
                if b.nanos == 0 {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "division by zero (Duration / Duration)",
                    ));
                }
                Ok(EvalValue::Float(a.nanos as f64 / b.nanos as f64))
            }
            _ => Err(type_mismatch(op, left, right)),
        },
        (EvalValue::Duration(duration), EvalValue::Int(factor)) if op == BinOp::Mul => {
            let nanos = duration_scaled(duration.nanos, *factor as f64, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        (EvalValue::Duration(duration), EvalValue::Float(factor)) if op == BinOp::Mul => {
            let nanos = duration_scaled(duration.nanos, *factor, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        (EvalValue::Duration(duration), EvalValue::Int(divisor)) if op == BinOp::Div => {
            if *divisor == 0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Duration / Int)",
                ));
            }
            let nanos = duration_scaled(duration.nanos, 1.0 / *divisor as f64, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        (EvalValue::Duration(duration), EvalValue::Float(divisor)) if op == BinOp::Div => {
            if *divisor == 0.0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Duration / Float)",
                ));
            }
            let nanos = duration_scaled(duration.nanos, 1.0 / *divisor, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        (EvalValue::Int(factor), EvalValue::Duration(duration)) if op == BinOp::Mul => {
            let nanos = duration_scaled(duration.nanos, *factor as f64, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        (EvalValue::Float(factor), EvalValue::Duration(duration)) if op == BinOp::Mul => {
            let nanos = duration_scaled(duration.nanos, *factor, op)?;
            Ok(EvalValue::Duration(DurationValue {
                nanos,
                display: duration.display,
            }))
        }
        // Percent arithmetic.
        (EvalValue::Percent(a), EvalValue::Percent(b)) => match op {
            BinOp::Add => Ok(EvalValue::Percent(check_percent(a + b)?)),
            BinOp::Sub => Ok(EvalValue::Percent(check_percent(a - b)?)),
            BinOp::Div => {
                if *b == 0.0 {
                    return Err(EvalError::new(
                        EvalErrorCode::Validation,
                        "division by zero (Percent / Percent)",
                    ));
                }
                Ok(EvalValue::Float(a / b))
            }
            _ => Err(type_mismatch(op, left, right)),
        },
        (EvalValue::Percent(a), EvalValue::Int(b)) if matches!(op, BinOp::Mul | BinOp::Div) => {
            let factor = *b as f64;
            if op == BinOp::Div && factor == 0.0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Percent / Int)",
                ));
            }
            let result = if op == BinOp::Div {
                a / factor
            } else {
                a * factor
            };
            Ok(EvalValue::Percent(check_percent(result)?))
        }
        (EvalValue::Percent(a), EvalValue::Float(b)) if matches!(op, BinOp::Mul | BinOp::Div) => {
            if op == BinOp::Div && *b == 0.0 {
                return Err(EvalError::new(
                    EvalErrorCode::Validation,
                    "division by zero (Percent / Float)",
                ));
            }
            let result = if op == BinOp::Div { a / b } else { a * b };
            Ok(EvalValue::Percent(check_percent(result)?))
        }
        _ => Err(type_mismatch(op, left, right)),
    }
}

/// Render a value as a one-line summary (used in tests and diagnostics).
#[allow(dead_code)]
pub(crate) fn summary(value: &EvalValue) -> String {
    let mut out = String::new();
    let _ = write!(out, "{}", value.to_text());
    out
}
