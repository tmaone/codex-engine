//! T112 evaluator: statements, control flow, closures, pipelines and the `EvalBudget`
//! (INV11). Built on T111's value layer (`EvalValue` + `semantics`).
//!
//! Decisions (recorded in ORD-112 RESULT):
//! * lexical environment — a persistent, immutable reference-counted chain (`Rc<Env>`); every
//!   `let`/param/loop/match binding pushes one node; closures capture the chain by `Rc`;
//!   closures capture by value/immutably as §8.3 requires. Recursion binds the closure's own
//!   name in the call frame, so `fn f() { f() }` works without a reference cycle.
//! * `let` yields `null`; a block's value is the value of its last statement — expression
//!   statements yield their value, `if`/`match` yield the selected branch/arm value, and
//!   `let`/`fn`/`for`/`while` yield `null`; an empty block yields `null`.
//! * `for` iterates a `List` (elements) or a `Map` (keys, insertion order); anything else is
//!   `E_TYPE`.
//! * arity mismatch is `E_TYPE` with the signature in the message; defaults are evaluated at
//!   call time in the callee scope, after earlier parameters are bound.
//! * unresolved names are `E_NOT_FOUND`; a postfix `.name` is a Map lookup, and `.name(args)`
//!   calls a closure stored under `name` in the Map. Any other method call is `E_TYPE` saying
//!   that builtins arrive in T114 (no builtins are faked).
//! * errors are values: a failing statement/expression yields `EvalValue::Error` and stops the
//!   block/program; `evaluate_program` returns `ProgramOutcome { value, error }`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use codex_proto::Span;

use crate::ast::{
    Arg, ArgKind, BinOp, Block, BlockOrExpr, ElseBranch, Expr, ExprKind, Literal, MapKey, MatchArm,
    Param, PatternKind, Postfix, Program, Redirect, RedirectKind, Stmt, StmtKind, StrPart,
};
use crate::budget::{BudgetMeter, ENV_BINDING_BYTES, EvalBudget};
use crate::fn_store::{
    FnDiagnostic, FnEntry, FnNode, FnRegistry, config_home_from_env, export_def, reserved_root,
};
use crate::host::{ExternalOutput, Host, SwitchSpec, SwitchType};
use crate::semantics::{self, Scope};
use crate::value::{EvalError, EvalErrorCode, EvalMap, EvalValue};

/// A lexical environment frame: a mutable binding list plus an optional enclosing frame.
/// Blocks/loops/arms push a child frame; `let` appends to the current frame; assignment
/// updates the nearest existing binding in the chain. Closures capture a flattened snapshot of
/// the visible bindings by value (so later assignments do not change a closure), which is the
/// §8.3 "closures capture by value" rule without reference cycles.
#[derive(Debug)]
pub struct Env {
    parent: Option<Rc<RefCell<Env>>>,
    bindings: Vec<(String, EvalValue)>,
}

fn lookup(env: &Option<Rc<RefCell<Env>>>, name: &str) -> Option<EvalValue> {
    let mut cursor = env.clone();
    while let Some(frame) = cursor {
        let (found, parent) = {
            let borrowed = frame.borrow();
            let found = borrowed
                .bindings
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone());
            (found, borrowed.parent.clone())
        };
        if let Some(value) = found {
            return Some(value);
        }
        cursor = parent;
    }
    None
}

fn flatten_bindings(env: &Option<Rc<RefCell<Env>>>) -> Vec<(String, EvalValue)> {
    let mut out: Vec<(String, EvalValue)> = Vec::new();
    let mut cursor = env.clone();
    while let Some(frame) = cursor {
        let (bindings, parent) = {
            let borrowed = frame.borrow();
            (borrowed.bindings.clone(), borrowed.parent.clone())
        };
        for (key, value) in bindings.into_iter().rev() {
            if !out.iter().any(|(existing, _)| existing == &key) {
                out.push((key, value));
            }
        }
        cursor = parent;
    }
    out
}

fn assign_existing(env: &Option<Rc<RefCell<Env>>>, name: &str, value: &EvalValue) -> bool {
    let mut cursor = env.clone();
    while let Some(frame) = cursor {
        let parent = {
            let mut borrowed = frame.borrow_mut();
            let mut found = false;
            for (key, slot) in borrowed.bindings.iter_mut().rev() {
                if key == name {
                    *slot = value.clone();
                    found = true;
                    break;
                }
            }
            if found {
                return true;
            }
            borrowed.parent.clone()
        };
        cursor = parent;
    }
    false
}

/// The body of a closure: a `fn` body block or a lambda expression.
#[derive(Debug, Clone)]
pub enum ClosureBody {
    /// `fn name(params) { … }`.
    Block(Block),
    /// `x => expr`.
    Expr(Expr),
}

/// A closure or lambda value: parameters, body and captured lexical environment.
#[derive(Debug)]
pub struct ClosureValue {
    /// The function name for a `fn` binding (`None` for a lambda).
    pub name: Option<String>,
    /// Parameters with optional defaults.
    pub params: Vec<Param>,
    /// Body block or expression.
    pub body: ClosureBody,
    /// Captured lexical environment: a flattened snapshot of visible bindings (by value).
    pub captured: Rc<Vec<(String, EvalValue)>>,
}

/// The result of evaluating a whole program: the final value, or the uncaught error.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgramOutcome {
    /// The final value (`Null` when an uncaught error stopped the program).
    pub value: EvalValue,
    /// The uncaught error, when the program failed.
    pub error: Option<EvalError>,
}

/// A redirect prepared for the next external call (`target` already evaluated to a Str).
#[derive(Clone, Debug)]
struct PendingRedirect {
    kind: RedirectKind,
    target: String,
    span: Span,
}

/// Evaluation context: the current lexical environment, the budget meter, the lazily loaded
/// mounted-function registry (config home), the session's own mounts/exports, the optional
/// host (external commands/redirects; T115) and the pending statement redirects.
pub struct Ctx {
    env: Option<Rc<RefCell<Env>>>,
    meter: BudgetMeter,
    config_home: Option<PathBuf>,
    registry: FnRegistry,
    session_mounts: BTreeMap<String, EvalValue>,
    exported: Vec<FnNode>,
    host: Option<Box<dyn Host>>,
    pending_redirects: Vec<PendingRedirect>,
    source: Option<String>,
}

impl Ctx {
    /// Call one of the §8 intent verbs through the host (T170).
    pub(crate) fn intent_call(
        &mut self,
        verb: &str,
        arg: &str,
    ) -> Result<crate::host::IntentReply, EvalError> {
        let call = crate::host::IntentCall {
            verb: verb.to_string(),
            arg: arg.to_string(),
        };
        match self.host.as_mut() {
            Some(host) => host.intent_call(&call),
            None => Err(EvalError::new(
                EvalErrorCode::Validation,
                "intent verbs are not available in this host",
            )),
        }
    }

    /// Whether the host grants writes (`intent.run` needs the write grant, T170).
    pub(crate) fn write_granted(&self) -> bool {
        self.host
            .as_ref()
            .map(|host| host.write_grant())
            .unwrap_or(false)
    }

    /// Read a graph cell through the host (`get(cell)`, T184).
    pub(crate) fn read_cell(
        &mut self,
        path: &str,
    ) -> Result<Option<codex_proto::DataValue>, EvalError> {
        match self.host.as_mut() {
            Some(host) => host.read_cell(path),
            None => Err(EvalError::new(
                crate::value::EvalErrorCode::Validation,
                "graph reads are not available in this host",
            )),
        }
    }
}

impl fmt::Debug for Ctx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ctx")
            .field("meter", &self.meter)
            .field("config_home", &self.config_home)
            .field("registry", &self.registry)
            .field("session_mounts", &self.session_mounts)
            .field("exported", &self.exported)
            .field("host", &self.host.is_some())
            .finish()
    }
}

impl Ctx {
    /// A fresh context with the default budget; the config home is resolved from the
    /// environment (`CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`).
    pub fn new() -> Self {
        Self::with_budget(EvalBudget::default())
    }

    /// A fresh context with an explicit budget and the environment's config home.
    pub fn with_budget(budget: EvalBudget) -> Self {
        Self::with_budget_and_config(budget, config_home_from_env())
    }

    /// A fresh context with an explicit budget and config home; loads the registry from
    /// `<config_home>/fn`.
    pub fn with_budget_and_config(budget: EvalBudget, config_home: Option<PathBuf>) -> Self {
        let registry = match &config_home {
            Some(home) => FnRegistry::load(home),
            None => FnRegistry::empty(Path::new("")),
        };
        let root = Rc::new(RefCell::new(Env {
            parent: None,
            bindings: Vec::new(),
        }));
        Self {
            env: Some(root),
            meter: BudgetMeter::new(budget),
            config_home,
            registry,
            session_mounts: BTreeMap::new(),
            exported: Vec::new(),
            host: None,
            pending_redirects: Vec::new(),
            source: None,
        }
    }

    /// A fresh context with the default budget and an explicit config home (registry loaded).
    pub fn with_config_home(config_home: impl Into<PathBuf>) -> Self {
        Self::with_budget_and_config(EvalBudget::default(), Some(config_home.into()))
    }

    /// Switch the config home and reload the mounted-function registry.
    pub fn set_config_home(&mut self, config_home: &Path) {
        self.config_home = Some(config_home.to_path_buf());
        self.registry = FnRegistry::load(config_home);
    }

    /// The config home in use, if any.
    pub fn config_home(&self) -> Option<&Path> {
        self.config_home.as_deref()
    }

    /// The loaded mounted-function registry.
    pub fn registry(&self) -> &FnRegistry {
        &self.registry
    }

    /// The registry's skipped-file diagnostics.
    pub fn diagnostics(&self) -> &[FnDiagnostic] {
        self.registry.diagnostics()
    }

    /// Node records produced by `export fn` statements evaluated in this context.
    pub fn exported_nodes(&self) -> &[FnNode] {
        &self.exported
    }

    /// Look up a mounted function in the session mounts first, then the loaded registry.
    fn lookup_mounted(&self, path: &[String]) -> Option<EvalValue> {
        let key = path.join(".");
        if let Some(value) = self.session_mounts.get(&key) {
            return Some(value.clone());
        }
        self.registry
            .get(path)
            .and_then(|entry| closure_from_entry(path, entry))
    }

    fn has_mounted(&self, path: &[String]) -> bool {
        let key = path.join(".");
        self.session_mounts.contains_key(&key) || self.registry.get(path).is_some()
    }

    /// The budget meter (steps/depth/heap counters and limits).
    pub fn meter(&self) -> &BudgetMeter {
        &self.meter
    }

    /// Look up a name in the current lexical chain.
    pub fn get(&self, name: &str) -> Option<EvalValue> {
        lookup(&self.env, name)
    }

    /// Bind a name in the current scope (appends to the current frame).
    pub fn bind(&mut self, name: &str, value: EvalValue) {
        if let Some(frame) = &self.env {
            frame.borrow_mut().bindings.push((name.to_string(), value));
        }
    }

    /// Push a fresh child frame (block/arm/iteration scope); returns the previous frame.
    fn push_child(&mut self) -> Option<Rc<RefCell<Env>>> {
        let child = Rc::new(RefCell::new(Env {
            parent: self.env.clone(),
            bindings: Vec::new(),
        }));
        self.env.replace(child)
    }

    /// Assign to the nearest existing binding; returns false when no binding exists.
    fn assign(&mut self, name: &str, value: &EvalValue) -> bool {
        assign_existing(&self.env, name, value)
    }

    /// Install a host for external commands and redirects (T115). Without a host, `bin.*`
    /// calls fail with `E_NOT_FOUND` naming the binary.
    pub fn set_host(&mut self, host: Box<dyn Host>) {
        self.host = Some(host);
    }

    /// Record the original script source so `set` statement targets can be passed to the
    /// CLI's address parser as their exact source slice (T116); line/col spans are unaffected.
    pub fn set_source(&mut self, source: &str) {
        self.source = Some(source.to_string());
    }

    /// Bind the script arguments as `args` (`List<Str>`) at the current scope; used by
    /// `codex run <script> [args…]`.
    pub fn set_script_args(&mut self, args: &[String]) -> Result<(), EvalError> {
        let value = EvalValue::List(args.iter().map(|arg| EvalValue::Str(arg.clone())).collect());
        let bytes = args.iter().fold(24usize, |acc, arg| {
            acc.saturating_add(arg.len()).saturating_add(32)
        });
        let span = Span::new(0, 0, 1, 1);
        self.charge(bytes, span).map_err(|value| match value {
            EvalValue::Error(error) => error,
            _ => EvalError::new(EvalErrorCode::Validation, "cannot bind `args`"),
        })?;
        self.bind_charged("args", value, span)
            .map_err(|value| match value {
                EvalValue::Error(error) => error,
                _ => EvalError::new(EvalErrorCode::Validation, "cannot bind `args`"),
            })
    }

    fn take_redirects(&mut self) -> Vec<PendingRedirect> {
        std::mem::take(&mut self.pending_redirects)
    }

    fn bind_charged(&mut self, name: &str, value: EvalValue, span: Span) -> Result<(), EvalValue> {
        charge(self, ENV_BINDING_BYTES.saturating_add(name.len()), span)?;
        self.bind(name, value);
        Ok(())
    }

    fn step(&mut self, span: Span) -> Result<(), EvalValue> {
        self.meter
            .step()
            .map_err(|error| EvalValue::Error(attach_span(error, span)))
    }

    fn charge(&mut self, bytes: usize, span: Span) -> Result<(), EvalValue> {
        charge(self, bytes, span)
    }

    /// Builtin allocation charge (same budget as the evaluator; T114).
    pub(crate) fn builtin_charge(&mut self, bytes: usize, span: Span) -> Result<(), EvalValue> {
        self.charge(bytes, span)
    }

    /// Builtin work step (same step budget as the evaluator; T114).
    pub(crate) fn builtin_step(&mut self, span: Span) -> Result<(), EvalValue> {
        self.step(span)
    }
}

impl Default for Ctx {
    fn default() -> Self {
        Self::new()
    }
}

impl Scope for Ctx {
    fn get(&self, name: &str) -> Option<EvalValue> {
        lookup(&self.env, name)
    }
}

fn charge(ctx: &mut Ctx, bytes: usize, span: Span) -> Result<(), EvalValue> {
    ctx.meter
        .charge_heap(bytes)
        .map_err(|error| EvalValue::Error(attach_span(error, span)))
}

fn attach_span(mut error: EvalError, span: Span) -> EvalError {
    if error.span.is_none() {
        error.span = Some(span);
    }
    error
}

fn error(code: EvalErrorCode, message: impl Into<String>, span: Span) -> EvalValue {
    EvalValue::Error(EvalError::new(code, message).with_span(span))
}

fn check_error(value: EvalValue) -> Result<EvalValue, EvalValue> {
    match value {
        EvalValue::Error(_) => Err(value),
        value => Ok(value),
    }
}

/// Estimate the heap footprint of a value (documented approximate accounting table).
pub fn estimate_heap(value: &EvalValue) -> usize {
    match value {
        EvalValue::Null
        | EvalValue::Bool(_)
        | EvalValue::Int(_)
        | EvalValue::Float(_)
        | EvalValue::Size(_)
        | EvalValue::Duration(_)
        | EvalValue::Percent(_) => 16,
        EvalValue::Str(text) => 24usize.saturating_add(text.len()),
        EvalValue::Regex(regex) => 32usize
            .saturating_add(regex.pattern.len())
            .saturating_add(regex.flags.len()),
        EvalValue::List(items) => items.iter().fold(24usize, |acc, item| {
            acc.saturating_add(16).saturating_add(estimate_heap(item))
        }),
        EvalValue::Map(map) => map.iter().fold(24usize, |acc, (key, value)| {
            acc.saturating_add(24)
                .saturating_add(key.len())
                .saturating_add(estimate_heap(value))
        }),
        EvalValue::CellPath(path) | EvalValue::Opaque(path) => 24usize.saturating_add(path.len()),
        EvalValue::Closure(_) => 64,
        EvalValue::Error(error) => 32usize.saturating_add(error.message.len()),
    }
}

fn estimate_value_len(value: &EvalValue) -> usize {
    estimate_heap(value)
}

/// Evaluate a whole program.
pub fn evaluate_program(program: &Program, ctx: &mut Ctx) -> ProgramOutcome {
    let mut last = EvalValue::Null;
    for stmt in &program.stmts {
        let value = eval_stmt(stmt, ctx);
        match value {
            EvalValue::Error(error) => {
                return ProgramOutcome {
                    value: EvalValue::Null,
                    error: Some(error),
                };
            }
            value => last = value,
        }
    }
    match last {
        EvalValue::Error(error) => ProgramOutcome {
            value: EvalValue::Null,
            error: Some(error),
        },
        value => ProgramOutcome { value, error: None },
    }
}

/// Evaluate one expression in `ctx` (public for tests and for T112 callers).
pub fn evaluate_expr_in(expr: &Expr, ctx: &mut Ctx) -> EvalValue {
    eval_expr(expr, ctx).unwrap_or_else(|error| error)
}

fn eval_block(block: &Block, ctx: &mut Ctx) -> EvalValue {
    let saved = ctx.env.clone();
    let _ = ctx.push_child();
    let mut last = EvalValue::Null;
    for stmt in &block.stmts {
        let value = eval_stmt(stmt, ctx);
        if let EvalValue::Error(_) = value {
            ctx.env = saved;
            return value;
        }
        last = value;
    }
    ctx.env = saved;
    last
}

fn eval_stmt(stmt: &Stmt, ctx: &mut Ctx) -> EvalValue {
    if let Err(error) = ctx.step(stmt.span) {
        return error;
    }
    match &stmt.kind {
        StmtKind::Let { name, value } => {
            let value = match eval_expr(value, ctx) {
                Err(error) => return error,
                Ok(value) => value,
            };
            if let Err(error) = ctx.bind_charged(name, value, stmt.span) {
                return error;
            }
            EvalValue::Null
        }
        StmtKind::Fn {
            export,
            path,
            params,
            body,
            doc: _,
        } => {
            let is_mount = path.len() > 1;
            if (*export || is_mount)
                && let Some(root) = reserved_root(path)
            {
                return error(
                    EvalErrorCode::Validation,
                    format!(
                        "cannot mount under the reserved built-in root `{root}`: `{}`",
                        path.join(".")
                    ),
                    stmt.span,
                );
            }
            if *export {
                let Some(config_home) = ctx.config_home.clone() else {
                    return error(
                        EvalErrorCode::Validation,
                        "`export fn` needs a config home (CODEX_CONFIG_HOME, XDG_CONFIG_HOME or HOME)",
                        stmt.span,
                    );
                };
                match export_def(&config_home, stmt) {
                    Ok(node) => ctx.exported.push(node),
                    Err(mut failure) => {
                        if failure.span.is_none() {
                            failure.span = Some(stmt.span);
                        }
                        return EvalValue::Error(failure);
                    }
                }
            }
            let name = path.join(".");
            let captured = flatten_bindings(&ctx.env);
            let bytes = 64usize.saturating_add(params.len() * 24).saturating_add(
                captured
                    .iter()
                    .map(|(key, value)| key.len().saturating_add(estimate_heap(value)))
                    .sum::<usize>(),
            );
            if let Err(error) = ctx.charge(bytes, stmt.span) {
                return error;
            }
            let closure = ClosureValue {
                name: Some(name.clone()),
                params: params.clone(),
                body: ClosureBody::Block(body.clone()),
                captured: Rc::new(captured),
            };
            let value = EvalValue::Closure(Rc::new(closure));
            // Every definition is a `fn.<path>` node; mounted (dotted) definitions do not bind
            // a plain identifier. T3 session mounts are consulted before the loaded registry.
            ctx.session_mounts.insert(name.clone(), value.clone());
            if is_mount {
                EvalValue::Null
            } else {
                if let Err(error) = ctx.bind_charged(&name, value, stmt.span) {
                    return error;
                }
                EvalValue::Null
            }
        }
        StmtKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            let cond = match eval_expr(cond, ctx) {
                Err(error) => return error,
                Ok(value) => value,
            };
            if semantics::is_truthy(&cond) {
                eval_block(then_block, ctx)
            } else {
                match else_branch {
                    Some(ElseBranch::Block(block)) => eval_block(block, ctx),
                    Some(ElseBranch::If(inner)) => eval_stmt(inner, ctx),
                    None => EvalValue::Null,
                }
            }
        }
        StmtKind::For { var, iter, body } => eval_for(var, iter, body, stmt.span, ctx),
        StmtKind::While { cond, body } => eval_while(cond, body, stmt.span, ctx),
        StmtKind::Match { scrutinee, arms } => eval_match(scrutinee, arms, stmt.span, ctx),
        StmtKind::Assign {
            set,
            op,
            target,
            value,
        } => {
            if *set {
                let value = match eval_expr(value, ctx) {
                    Ok(value) => value,
                    Err(error) => return error,
                };
                let data = match value.to_data_value() {
                    Ok(data) => data,
                    Err(failure) => {
                        return error(failure.code, failure.message, stmt.span);
                    }
                };
                let address = match cell_address_text(target, ctx) {
                    Ok(address) => address,
                    Err(failure) => return failure,
                };
                let Some(host) = ctx.host.as_mut() else {
                    return error(
                        EvalErrorCode::Validation,
                        "writes are not available in this host",
                        stmt.span,
                    );
                };
                return match host.write_cell(&address, *op, &data) {
                    Ok(_) => EvalValue::Null,
                    Err(failure) => EvalValue::Error(attach_span(failure, stmt.span)),
                };
            }
            if *op != crate::ast::AssignOp::Set {
                return error(
                    EvalErrorCode::Validation,
                    "compound assignment (`+=`/`-=`) is not available in the evaluator (T116)",
                    stmt.span,
                );
            }
            let ExprKind::Ident(name) = &target.kind else {
                return error(
                    EvalErrorCode::Validation,
                    "assignment target must be a local binding; cell writes are T116",
                    stmt.span,
                );
            };
            let value = match eval_expr(value, ctx) {
                Err(error) => return error,
                Ok(value) => value,
            };
            if let Err(error) = ctx.charge(ENV_BINDING_BYTES.saturating_add(name.len()), stmt.span)
            {
                return error;
            }
            if ctx.assign(name, &value) {
                EvalValue::Null
            } else {
                error(
                    EvalErrorCode::NotFound,
                    format!("cannot assign to undefined binding `{name}`"),
                    stmt.span,
                )
            }
        }
        StmtKind::Expr { expr, redirects } => {
            if redirects.is_empty() {
                return eval_expr(expr, ctx).unwrap_or_else(|error| error);
            }
            let prepared = match eval_redirects(redirects, ctx) {
                Ok(prepared) => prepared,
                Err(error) => return error,
            };
            ctx.pending_redirects = prepared;
            let value = eval_expr(expr, ctx);
            let leftovers = ctx.take_redirects();
            match value {
                Err(error) => error,
                Ok(value) if leftovers.is_empty() => value,
                Ok(_) => error(
                    EvalErrorCode::Validation,
                    "redirects apply only to an external command (`bin.<name>` or a command statement)",
                    stmt.span,
                ),
            }
        }
        StmtKind::Cmd {
            verb,
            args,
            actions,
            redirects,
        } => {
            if !actions.is_empty() {
                return error(
                    EvalErrorCode::Validation,
                    "`~action` suffixes are not available in T115",
                    stmt.span,
                );
            }
            let prepared = match eval_redirects(redirects, ctx) {
                Ok(prepared) => prepared,
                Err(error) => return error,
            };
            let values = match eval_args(args, ctx) {
                Ok(values) => values,
                Err(error) => return error,
            };
            let argv = match argv_from_values(values, stmt.span) {
                Ok(argv) => argv,
                Err(error) => return error,
            };
            ctx.pending_redirects = prepared;
            match run_external_command(verb, argv, None, stmt.span, ctx, ExternalMode::Status) {
                Ok(value) => value,
                Err(error) => error,
            }
        }
    }
}

fn eval_redirects(
    redirects: &[Redirect],
    ctx: &mut Ctx,
) -> Result<Vec<PendingRedirect>, EvalValue> {
    let mut out = Vec::with_capacity(redirects.len());
    for redirect in redirects {
        let value = eval_expr(&redirect.target, ctx)?;
        let EvalValue::Str(target) = value else {
            return Err(error(
                EvalErrorCode::Type,
                format!(
                    "redirect target must be a Str path, got {}",
                    value.type_name()
                ),
                redirect.span,
            ));
        };
        out.push(PendingRedirect {
            kind: redirect.kind,
            target,
            span: redirect.span,
        });
    }
    Ok(out)
}

fn cell_address_text(target: &Expr, ctx: &Ctx) -> Result<String, EvalValue> {
    if let ExprKind::Ident(name) = &target.kind {
        return Err(error(
            EvalErrorCode::Validation,
            format!("`set` requires a cell address, not the local binding `{name}`"),
            target.span,
        ));
    }
    if let Some(source) = &ctx.source {
        let start = target.span.start as usize;
        let end = target.span.end as usize;
        if let Some(slice) = source.get(start..end)
            && !slice.trim().is_empty()
        {
            return Ok(slice.to_string());
        }
    }
    address_from_expr(target).ok_or_else(|| {
        error(
            EvalErrorCode::Validation,
            "`set` requires a cell address (`config.\"<file>\".<path>` or a `shell.fish.*` view)",
            target.span,
        )
    })
}

fn address_from_expr(target: &Expr) -> Option<String> {
    match &target.kind {
        ExprKind::Ident(name) => Some(name.clone()),
        ExprKind::Postfix { base, step } => {
            let Postfix::Member { name, args: None } = step else {
                return None;
            };
            let mut text = address_from_expr(base)?;
            text.push('.');
            address_segment(name, &mut text);
            Some(text)
        }
        _ => None,
    }
}

fn address_segment(name: &str, out: &mut String) {
    let plain = !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    if plain {
        out.push_str(name);
        return;
    }
    out.push('"');
    for c in name.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn eval_for(var: &str, iter: &Expr, body: &Block, span: Span, ctx: &mut Ctx) -> EvalValue {
    let iterable = match eval_expr(iter, ctx) {
        Err(error) => return error,
        Ok(value) => value,
    };
    if let Err(error) = ctx.charge(estimate_heap(&iterable), span) {
        return error;
    }
    let items: Vec<EvalValue> = match &iterable {
        EvalValue::List(items) => items.clone(),
        EvalValue::Map(map) => map
            .iter()
            .map(|(key, _)| EvalValue::Str(key.to_string()))
            .collect(),
        other => {
            return error(
                EvalErrorCode::Type,
                format!(
                    "`for` expects a List or Map to iterate, got {}",
                    other.type_name()
                ),
                span,
            );
        }
    };
    let saved = ctx.env.clone();
    for item in items {
        if let Err(error) = ctx.step(span) {
            ctx.env = saved;
            return error;
        }
        ctx.env = saved.clone();
        let _ = ctx.push_child();
        if let Err(error) = ctx.bind_charged(var, item, span) {
            ctx.env = saved.clone();
            return error;
        }
        let value = eval_block(body, ctx);
        if let EvalValue::Error(_) = value {
            ctx.env = saved;
            return value;
        }
        ctx.env = saved.clone();
    }
    ctx.env = saved;
    EvalValue::Null
}

fn eval_while(cond: &Expr, body: &Block, span: Span, ctx: &mut Ctx) -> EvalValue {
    loop {
        if let Err(error) = ctx.step(span) {
            return error;
        }
        let cond = match eval_expr(cond, ctx) {
            Err(error) => return error,
            Ok(value) => value,
        };
        if !semantics::is_truthy(&cond) {
            return EvalValue::Null;
        }
        let value = eval_block(body, ctx);
        if let EvalValue::Error(_) = value {
            return value;
        }
    }
}

fn eval_match(scrutinee: &Expr, arms: &[MatchArm], span: Span, ctx: &mut Ctx) -> EvalValue {
    let subject = match eval_expr(scrutinee, ctx) {
        Err(error) => return error,
        Ok(value) => value,
    };
    for arm in arms {
        let saved = ctx.env.clone();
        let _ = ctx.push_child();
        match pattern_matches(&arm.pattern.kind, &arm.pattern.span, &subject, ctx) {
            Err(error) => {
                ctx.env = saved;
                return error;
            }
            Ok(None) => {
                ctx.env = saved;
                continue;
            }
            Ok(Some(())) => {
                let value = match &arm.body {
                    BlockOrExpr::Expr(expr) => eval_expr(expr, ctx).unwrap_or_else(|error| error),
                    BlockOrExpr::Block(block) => eval_block(block, ctx),
                };
                ctx.env = saved;
                return value;
            }
        }
    }
    error(
        EvalErrorCode::Type,
        format!("no match arm for {}", subject.type_name()),
        span,
    )
}

fn pattern_matches(
    pattern: &PatternKind,
    span: &Span,
    subject: &EvalValue,
    ctx: &mut Ctx,
) -> Result<Option<()>, EvalValue> {
    match pattern {
        PatternKind::Literal(literal) => {
            let value = check_error(semantics::eval_literal_value(literal, *span))?;
            Ok(match semantics::eq_values(subject, &value) {
                Ok(true) => Some(()),
                Ok(false) | Err(_) => None,
            })
        }
        PatternKind::Str(lit) => {
            let value = eval_str(lit, *span, ctx)?;
            Ok(match semantics::eq_values(subject, &value) {
                Ok(true) => Some(()),
                Ok(false) | Err(_) => None,
            })
        }
        PatternKind::Bind(name) => {
            if name != "_" {
                ctx.charge(estimate_heap(subject), *span)?;
                ctx.bind_charged(name, subject.clone(), *span)?;
            }
            Ok(Some(()))
        }
        PatternKind::WildcardIf(guard) => {
            let guard = eval_expr(guard, ctx)?;
            if semantics::is_truthy(&guard) {
                Ok(Some(()))
            } else {
                Ok(None)
            }
        }
    }
}

fn eval_expr(expr: &Expr, ctx: &mut Ctx) -> Result<EvalValue, EvalValue> {
    match eval_expr_inner(expr, ctx) {
        Ok(EvalValue::Error(error)) => Err(EvalValue::Error(error)),
        other => other,
    }
}

fn eval_expr_inner(expr: &Expr, ctx: &mut Ctx) -> Result<EvalValue, EvalValue> {
    ctx.step(expr.span)?;
    match &expr.kind {
        ExprKind::Literal(literal) => {
            if let Literal::Regex(pattern) = literal {
                ctx.charge(pattern.len().saturating_add(64), expr.span)?;
            } else if let Literal::Glob(raw) = literal {
                ctx.charge(raw.len().saturating_add(24), expr.span)?;
            }
            check_error(semantics::eval_literal_value(literal, expr.span))
        }
        ExprKind::Str(lit) => eval_str(lit, expr.span, ctx),
        ExprKind::List(items) => {
            ctx.charge(items.len().saturating_mul(24), expr.span)?;
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(eval_expr(item, ctx)?);
            }
            Ok(EvalValue::List(out))
        }
        ExprKind::Map(entries) => {
            ctx.charge(entries.len().saturating_mul(40), expr.span)?;
            let mut out = EvalMap::new();
            for entry in entries {
                let value = eval_expr(&entry.value, ctx)?;
                let key = match &entry.key {
                    MapKey::Ident(key) | MapKey::Str(key) => key.clone(),
                };
                out.insert(key, value);
            }
            Ok(EvalValue::Map(out))
        }
        ExprKind::Ident(name) => lookup(&ctx.env, name).ok_or_else(|| {
            error(
                EvalErrorCode::NotFound,
                format!("unbound identifier `{name}`"),
                expr.span,
            )
        }),
        ExprKind::EnvRead(name) => {
            let qualified = format!("env.{name}");
            lookup(&ctx.env, &qualified)
                .or_else(|| lookup(&ctx.env, name))
                .ok_or_else(|| {
                    error(
                        EvalErrorCode::NotFound,
                        format!("unset environment variable `{name}`"),
                        expr.span,
                    )
                })
        }
        ExprKind::Call { name, args } => call_by_name(name, None, args, expr.span, ctx),
        ExprKind::Block(block) => Ok(eval_block(block, ctx)),
        ExprKind::Lambda { params, body } => {
            let captured = flatten_bindings(&ctx.env);
            let bytes = 64usize.saturating_add(params.len() * 24).saturating_add(
                captured
                    .iter()
                    .map(|(key, value)| key.len().saturating_add(estimate_heap(value)))
                    .sum::<usize>(),
            );
            ctx.charge(bytes, expr.span)?;
            Ok(EvalValue::Closure(Rc::new(ClosureValue {
                name: None,
                params: params.clone(),
                body: ClosureBody::Expr((**body).clone()),
                captured: Rc::new(captured),
            })))
        }
        ExprKind::Unary { op, expr: inner } => {
            if *op == crate::ast::UnaryOp::Not
                && let Some((bin, args)) = external_call_parts(inner)
            {
                let truth = eval_external_status(&bin, &args, expr.span, ctx)?;
                return Ok(EvalValue::Bool(!truth));
            }
            let value = eval_expr(inner, ctx)?;
            Ok(semantics::unary_value(*op, &value, expr.span))
        }
        ExprKind::Binary { op, lhs, rhs } => eval_binary(*op, lhs, rhs, expr.span, ctx),
        ExprKind::Range { .. } => Err(error(
            EvalErrorCode::Validation,
            "ranges are not available in the evaluator (T112)",
            expr.span,
        )),
        ExprKind::Postfix { base, step } => eval_postfix(base, step, expr.span, ctx),
    }
}

fn eval_str(lit: &crate::ast::StrLit, span: Span, ctx: &mut Ctx) -> Result<EvalValue, EvalValue> {
    let mut out = String::new();
    for part in &lit.parts {
        match part {
            StrPart::Lit(text) => {
                ctx.charge(text.len().saturating_add(24), span)?;
                out.push_str(text);
            }
            StrPart::Expr(expr) => {
                let value = eval_expr(expr, ctx)?;
                let text = value.to_text();
                ctx.charge(text.len().saturating_add(24), span)?;
                out.push_str(&text);
            }
        }
    }
    Ok(EvalValue::Str(out))
}

fn eval_binary(
    op: BinOp,
    lhs: &Expr,
    rhs: &Expr,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    match op {
        BinOp::AndAnd | BinOp::OrOr => {
            let left = eval_boolean_operand(lhs, ctx)?;
            match op {
                BinOp::AndAnd => {
                    if !left {
                        return Ok(EvalValue::Bool(false));
                    }
                    let right = eval_boolean_operand(rhs, ctx)?;
                    Ok(EvalValue::Bool(right))
                }
                BinOp::OrOr => {
                    if left {
                        return Ok(EvalValue::Bool(true));
                    }
                    let right = eval_boolean_operand(rhs, ctx)?;
                    Ok(EvalValue::Bool(right))
                }
                _ => Ok(EvalValue::Null),
            }
        }
        BinOp::And | BinOp::Or => {
            let left = eval_expr(lhs, ctx)?;
            let right = eval_expr(rhs, ctx)?;
            let result = if op == BinOp::And {
                semantics::is_truthy(&left) && semantics::is_truthy(&right)
            } else {
                semantics::is_truthy(&left) || semantics::is_truthy(&right)
            };
            Ok(EvalValue::Bool(result))
        }
        BinOp::Pipe => eval_pipe(lhs, rhs, span, ctx),
        _ => {
            let left = eval_expr(lhs, ctx)?;
            let right = eval_expr(rhs, ctx)?;
            charge_binary_result(op, &left, &right, span, ctx)?;
            Ok(semantics::binary_values(op, &left, &right, span))
        }
    }
}

fn charge_binary_result(
    op: BinOp,
    left: &EvalValue,
    right: &EvalValue,
    span: Span,
    ctx: &mut Ctx,
) -> Result<(), EvalValue> {
    if op == BinOp::Add {
        match (left, right) {
            (EvalValue::Str(a), EvalValue::Str(b)) => {
                ctx.charge(a.len().saturating_add(b.len()).saturating_add(24), span)?;
            }
            (EvalValue::List(a), EvalValue::List(b)) => {
                let bytes = a.iter().chain(b.iter()).fold(24usize, |acc, item| {
                    acc.saturating_add(16)
                        .saturating_add(estimate_value_len(item))
                });
                ctx.charge(bytes, span)?;
            }
            _ => {}
        }
    }
    if matches!(
        op,
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Match | BinOp::NotMatch
    ) {
        if let EvalValue::List(items) = left {
            ctx.charge(items.len().saturating_mul(24), span)?;
        } else if let EvalValue::List(items) = right {
            ctx.charge(items.len().saturating_mul(24), span)?;
        }
    }
    // Other arithmetic over lists broadcasts/pairs and allocates a result list of that length.
    if matches!(op, BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod) {
        let len = match (left, right) {
            (EvalValue::List(a), EvalValue::List(b)) if a.len() != b.len() => 0,
            (EvalValue::List(a), EvalValue::List(_)) => a.len(),
            (EvalValue::List(a), _) => a.len(),
            (_, EvalValue::List(b)) => b.len(),
            _ => 0,
        };
        if len > 0 {
            ctx.charge(len.saturating_mul(24), span)?;
        }
    }
    Ok(())
}

fn eval_pipe(lhs: &Expr, rhs: &Expr, span: Span, ctx: &mut Ctx) -> Result<EvalValue, EvalValue> {
    let left = eval_expr(lhs, ctx)?;
    match &rhs.kind {
        ExprKind::Ident(name) => call_by_name(name, Some(left), &[], span, ctx),
        ExprKind::Call { name, args } => call_by_name(name, Some(left), args, span, ctx),
        _ => {
            if let Some((path, args)) = call_path_parts(rhs) {
                if path.len() == 2 && path[0] == "bin" {
                    let stdin = pipeline_stdin(&left, span)?;
                    return eval_external_stream(&path[1], &args, Some(stdin), span, ctx);
                }
                if ctx.has_mounted(&path) {
                    let label = path.join(".");
                    return call_mounted_named(&path, Some(left), &args, span, ctx, &label);
                }
                let full = path.join(".");
                if crate::stdlib::is_builtin(&full) {
                    return call_builtin_named(&full, Some(left), &args, span, ctx);
                }
                if let Some(path) = path_chain(rhs)
                    && ctx.has_mounted(&path)
                {
                    let label = path.join(".");
                    return call_mounted_named(&path, Some(left), &[], span, ctx, &label);
                }
            }
            let value = eval_expr(rhs, ctx)?;
            if matches!(value, EvalValue::Closure(_)) {
                call_closure_value(&value, vec![left], span, ctx)
            } else {
                Err(error(
                    EvalErrorCode::Type,
                    format!(
                        "`|>` expects a callable on the right, got {}",
                        value.type_name()
                    ),
                    span,
                ))
            }
        }
    }
}

fn eval_args(args: &[Arg], ctx: &mut Ctx) -> Result<Vec<EvalValue>, EvalValue> {
    let mut out = Vec::with_capacity(args.len());
    for arg in args {
        match &arg.kind {
            ArgKind::Expr(expr) => out.push(eval_expr(expr, ctx)?),
            ArgKind::Flag(flag) => {
                ctx.charge(flag.len().saturating_add(24), arg.span)?;
                out.push(EvalValue::Str(flag.clone()));
            }
            ArgKind::Named { name, .. } => {
                return Err(error(
                    EvalErrorCode::Type,
                    format!(
                        "named argument `{name}` is only accepted by builtins, not user functions"
                    ),
                    arg.span,
                ));
            }
        }
    }
    Ok(out)
}

/// Evaluated call arguments, keeping named (`name = value`) arguments for builtin binding.
struct EvaluatedArgs {
    positional: Vec<EvalValue>,
    named: Vec<(String, EvalValue)>,
}

fn eval_args_full(args: &[Arg], ctx: &mut Ctx) -> Result<EvaluatedArgs, EvalValue> {
    let mut positional = Vec::with_capacity(args.len());
    let mut named = Vec::new();
    for arg in args {
        match &arg.kind {
            ArgKind::Expr(expr) => positional.push(eval_expr(expr, ctx)?),
            ArgKind::Flag(flag) => {
                ctx.charge(flag.len().saturating_add(24), arg.span)?;
                positional.push(EvalValue::Str(flag.clone()));
            }
            ArgKind::Named { name, value } => {
                named.push((name.clone(), eval_expr(value, ctx)?));
            }
        }
    }
    Ok(EvaluatedArgs { positional, named })
}

fn call_builtin_named(
    name: &str,
    first: Option<EvalValue>,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    let mut evaluated = eval_args_full(args, ctx)?;
    if let Some(first) = first {
        evaluated.positional.insert(0, first);
    }
    crate::stdlib::call_builtin(name, evaluated.positional, evaluated.named, span, ctx)
}

fn closure_from_entry(path: &[String], entry: &FnEntry) -> Option<EvalValue> {
    let StmtKind::Fn { params, body, .. } = &entry.stmt.kind else {
        return None;
    };
    Some(EvalValue::Closure(Rc::new(ClosureValue {
        name: Some(path.join(".")),
        params: params.clone(),
        body: ClosureBody::Block(body.clone()),
        captured: Rc::new(Vec::new()),
    })))
}

/// The dotted path of a call chain expression: `a` → `[a]`, `a.b` → `[a, b]` (member steps
/// without arguments only; an explicit `fn.*` qualifier is a Call, not a chain).
fn path_chain(expr: &Expr) -> Option<Vec<String>> {
    match &expr.kind {
        ExprKind::Ident(name) if !name.contains('.') => Some(vec![name.clone()]),
        ExprKind::Postfix {
            base,
            step: Postfix::Member { name, args: None },
        } => {
            let mut path = path_chain(base)?;
            path.push(name.clone());
            Some(path)
        }
        _ => None,
    }
}

fn call_by_name(
    name: &str,
    first: Option<EvalValue>,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    if let Some(rest) = name.strip_prefix("fn.") {
        let path: Vec<String> = rest.split('.').map(str::to_string).collect();
        return call_mounted_named(&path, first, args, span, ctx, name);
    }
    call_named(name, first, args, span, ctx)
}

fn call_named(
    name: &str,
    first: Option<EvalValue>,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    let Some(callee) = lookup(&ctx.env, name) else {
        let path = vec![name.to_string()];
        if ctx.has_mounted(&path) {
            return call_mounted_named(&path, first, args, span, ctx, name);
        }
        if crate::stdlib::is_builtin(name) {
            return call_builtin_named(name, first, args, span, ctx);
        }
        return Err(error(
            EvalErrorCode::NotFound,
            format!("unknown function `{name}`"),
            span,
        ));
    };
    let EvalValue::Closure(closure) = &callee else {
        return Err(error(
            EvalErrorCode::Type,
            format!("`{name}` is not callable (it is {})", callee.type_name()),
            span,
        ));
    };
    let total = args.len() + usize::from(first.is_some());
    check_arity(closure, total, span)?;
    let mut values = Vec::with_capacity(total);
    if let Some(first) = first {
        values.push(first);
    }
    values.extend(eval_args(args, ctx)?);
    call_closure_value(&callee, values, span, ctx)
}

fn call_mounted_named(
    path: &[String],
    first: Option<EvalValue>,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
    label: &str,
) -> Result<EvalValue, EvalValue> {
    let Some(callee) = ctx.lookup_mounted(path) else {
        return Err(error(
            EvalErrorCode::NotFound,
            format!("unknown function `{label}`"),
            span,
        ));
    };
    let EvalValue::Closure(closure) = &callee else {
        return Err(error(
            EvalErrorCode::Type,
            format!("`{label}` is not callable (it is {})", callee.type_name()),
            span,
        ));
    };
    let total = args.len() + usize::from(first.is_some());
    check_arity(closure, total, span)?;
    let mut values = Vec::with_capacity(total);
    if let Some(first) = first {
        values.push(first);
    }
    values.extend(eval_args(args, ctx)?);
    call_closure_mounted(&callee, values, span, ctx)
}

fn signature(closure: &ClosureValue) -> String {
    let name = closure.name.as_deref().unwrap_or("lambda");
    let params: Vec<String> = closure
        .params
        .iter()
        .map(|param| {
            if param.default.is_some() {
                format!("{} = …", param.name)
            } else {
                param.name.clone()
            }
        })
        .collect();
    format!("{name}({})", params.join(", "))
}

fn check_arity(closure: &ClosureValue, count: usize, span: Span) -> Result<(), EvalValue> {
    let required = closure
        .params
        .iter()
        .filter(|param| param.default.is_none())
        .count();
    let maximum = closure.params.len();
    if count < required || count > maximum {
        return Err(error(
            EvalErrorCode::Type,
            format!(
                "arity mismatch: {} expects {required}..={maximum} arguments, got {count}",
                signature(closure)
            ),
            span,
        ));
    }
    Ok(())
}

pub(crate) fn call_closure_value(
    callee: &EvalValue,
    args: Vec<EvalValue>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    call_closure(callee, args, span, ctx, false)
}

/// A mounted function has no ambient authority: its call frame's read parent is a fresh
/// flattened snapshot of the caller's visible bindings (merged under the definition's captured
/// bindings), so it can read caller values but assignments mutate only the snapshot copy.
fn call_closure_mounted(
    callee: &EvalValue,
    args: Vec<EvalValue>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    call_closure(callee, args, span, ctx, true)
}

fn call_closure(
    callee: &EvalValue,
    args: Vec<EvalValue>,
    span: Span,
    ctx: &mut Ctx,
    mounted: bool,
) -> Result<EvalValue, EvalValue> {
    let EvalValue::Closure(closure) = callee else {
        return Err(error(
            EvalErrorCode::Type,
            format!("value of type {} is not callable", callee.type_name()),
            span,
        ));
    };
    check_arity(closure, args.len(), span)?;
    ctx.meter
        .enter_call()
        .map_err(|error| EvalValue::Error(attach_span(error, span)))?;
    let saved = ctx.env.clone();
    let bindings: Vec<(String, EvalValue)> = if mounted {
        let mut merged = (*closure.captured).clone();
        for (key, value) in flatten_bindings(&ctx.env) {
            if let Some((_, slot)) = merged.iter_mut().find(|(name, _)| name == &key) {
                *slot = value;
            } else {
                merged.push((key, value));
            }
        }
        merged
    } else {
        (*closure.captured).clone()
    };
    let captured_bytes = bindings.iter().fold(0usize, |acc, (key, value)| {
        acc.saturating_add(ENV_BINDING_BYTES)
            .saturating_add(key.len())
            .saturating_add(estimate_heap(value))
    });
    if let Err(error) = ctx.charge(captured_bytes, span) {
        ctx.meter.leave_call();
        return Err(error);
    }
    let captured_frame = Rc::new(RefCell::new(Env {
        parent: None,
        bindings,
    }));
    let call_frame = Rc::new(RefCell::new(Env {
        parent: Some(captured_frame),
        bindings: Vec::new(),
    }));
    ctx.env = Some(call_frame);
    let result = (|| -> Result<EvalValue, EvalValue> {
        if let Some(name) = &closure.name {
            ctx.bind_charged(name, callee.clone(), span)?;
        }
        for (index, param) in closure.params.iter().enumerate() {
            let value = if let Some(value) = args.get(index) {
                value.clone()
            } else {
                match &param.default {
                    Some(default) => eval_expr(default, ctx)?,
                    None => {
                        return Err(error(
                            EvalErrorCode::Type,
                            format!(
                                "arity mismatch: {} is missing required argument `{}`",
                                signature(closure),
                                param.name
                            ),
                            span,
                        ));
                    }
                }
            };
            ctx.bind_charged(&param.name, value, param.span)?;
        }
        match &closure.body {
            ClosureBody::Expr(expr) => eval_expr(expr, ctx),
            ClosureBody::Block(block) => Ok(eval_block(block, ctx)),
        }
    })();
    ctx.env = saved;
    ctx.meter.leave_call();
    result
}

fn eval_member_call(
    base: &Expr,
    name: &str,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    let base_chain = path_chain(base);
    match eval_expr(base, ctx) {
        Ok(base_value) => {
            if let EvalValue::Map(map) = &base_value {
                if let Some(field) = map.get(name).cloned() {
                    return if let EvalValue::Closure(_) = &field {
                        let values = eval_args(args, ctx)?;
                        call_closure_value(&field, values, span, ctx)
                    } else {
                        Err(error(
                            EvalErrorCode::Type,
                            format!(
                                "field `{name}` is not callable (it is {}); builtins arrive in T114",
                                field.type_name()
                            ),
                            span,
                        ))
                    };
                }
                if let Some(mut path) = base_chain.clone() {
                    path.push(name.to_string());
                    if ctx.has_mounted(&path) {
                        let label = path.join(".");
                        return call_mounted_named(&path, None, args, span, ctx, &label);
                    }
                }
                if crate::stdlib::is_builtin(name) {
                    return call_builtin_named(name, Some(base_value), args, span, ctx);
                }
                if let Some(mut path) = base_chain {
                    path.push(name.to_string());
                    return Err(error(
                        EvalErrorCode::NotFound,
                        format!("unknown function `{}`", path.join(".")),
                        span,
                    ));
                }
                return Err(error(
                    EvalErrorCode::NotFound,
                    format!("no field `{name}` in map"),
                    span,
                ));
            }
            // A lexical value exists and is not a Map field: a builtin method `x.f(…)` is
            // `f(x, …)`; otherwise the T112 type error stands.
            if crate::stdlib::is_builtin(name) {
                return call_builtin_named(name, Some(base_value), args, span, ctx);
            }
            Err(error(
                EvalErrorCode::Type,
                format!(
                    "cannot call or read `.{}` on {}; builtins arrive in T114",
                    name,
                    base_value.type_name()
                ),
                span,
            ))
        }
        Err(value) => {
            let not_found = matches!(
                &value,
                EvalValue::Error(err) if err.code == EvalErrorCode::NotFound
            );
            if not_found && let Some(mut path) = base_chain {
                path.push(name.to_string());
                if path.first().map(String::as_str) == Some("bin") && path.len() == 2 {
                    return eval_external_command(
                        &path[1],
                        args,
                        None,
                        span,
                        ctx,
                        ExternalMode::Value,
                    );
                }
                if ctx.has_mounted(&path) {
                    let label = path.join(".");
                    return call_mounted_named(&path, None, args, span, ctx, &label);
                }
                let full = path.join(".");
                if crate::stdlib::is_builtin(&full) {
                    return call_builtin_named(&full, None, args, span, ctx);
                }
                return Err(error(
                    EvalErrorCode::NotFound,
                    format!("unknown function `{full}`"),
                    span,
                ));
            }
            Err(value)
        }
    }
}

fn eval_slice(
    base: &EvalValue,
    start: Option<&Expr>,
    end: Option<&Expr>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    let EvalValue::List(items) = base else {
        return Err(error(
            EvalErrorCode::Type,
            format!("slice `[a..b]` expects a List, got {}", base.type_name()),
            span,
        ));
    };
    let len = items.len();
    let lower = match start {
        Some(expr) => match eval_expr(expr, ctx)? {
            EvalValue::Int(value) => value,
            other => {
                return Err(error(
                    EvalErrorCode::Type,
                    format!("slice start must be an Int, got {}", other.type_name()),
                    span,
                ));
            }
        },
        None => 0,
    };
    let upper = match end {
        Some(expr) => match eval_expr(expr, ctx)? {
            EvalValue::Int(value) => value,
            other => {
                return Err(error(
                    EvalErrorCode::Type,
                    format!("slice end must be an Int, got {}", other.type_name()),
                    span,
                ));
            }
        },
        None => len as i64,
    };
    if lower < 0 || upper < 0 || lower > upper || upper > len as i64 {
        return Err(error(
            EvalErrorCode::Shape,
            format!("slice {lower}..{upper} is out of bounds for length {len} (E_SHAPE)"),
            span,
        ));
    }
    let lower = lower as usize;
    let upper = upper as usize;
    ctx.charge((upper - lower).saturating_mul(24).saturating_add(24), span)?;
    Ok(EvalValue::List(items[lower..upper].to_vec()))
}

fn eval_postfix(
    base: &Expr,
    step: &Postfix,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    if let Postfix::Member {
        name,
        args: Some(args),
    } = step
    {
        return eval_member_call(base, name, args, span, ctx);
    }
    if let Postfix::Member { name, args: None } = step {
        return match eval_expr(base, ctx) {
            Ok(EvalValue::Map(map)) => map.get(name).cloned().ok_or_else(|| {
                error(
                    EvalErrorCode::NotFound,
                    format!("no field `{name}` in map"),
                    span,
                )
            }),
            Ok(other) => Err(error(
                EvalErrorCode::Type,
                format!(
                    "cannot call or read `.{}` on {}; builtins arrive in T114",
                    name,
                    other.type_name()
                ),
                span,
            )),
            Err(value) => {
                let not_found = matches!(
                    &value,
                    EvalValue::Error(err) if err.code == EvalErrorCode::NotFound
                );
                let bin_root = matches!(
                    path_chain(base).as_deref(),
                    Some([root]) if root == "bin"
                );
                if not_found && bin_root {
                    eval_external_command(name, &[], None, span, ctx, ExternalMode::Value)
                } else {
                    Err(value)
                }
            }
        };
    }
    let base_value = eval_expr(base, ctx)?;
    match step {
        Postfix::Member { .. } => Err(error(
            EvalErrorCode::Validation,
            "internal: member step was not handled",
            span,
        )),
        Postfix::Apply(args) => {
            let values = eval_args(args, ctx)?;
            if let EvalValue::Closure(_) = &base_value {
                call_closure_value(&base_value, values, span, ctx)
            } else {
                Err(error(
                    EvalErrorCode::Type,
                    format!(
                        "`.(args)` expects a callable base, got {}; builtins arrive in T114",
                        base_value.type_name()
                    ),
                    span,
                ))
            }
        }
        Postfix::Index(index_expr) => {
            if let ExprKind::Range { start, end } = &index_expr.kind {
                return eval_slice(&base_value, start.as_deref(), end.as_deref(), span, ctx);
            }
            let index = eval_expr(index_expr, ctx)?;
            match (&base_value, &index) {
                (EvalValue::List(items), EvalValue::Int(index)) => {
                    if *index < 0 || (*index as usize) >= items.len() {
                        Err(error(
                            EvalErrorCode::NotFound,
                            format!(
                                "list index {index} is out of range (length {})",
                                items.len()
                            ),
                            span,
                        ))
                    } else {
                        Ok(items[*index as usize].clone())
                    }
                }
                (EvalValue::Map(map), EvalValue::Str(key)) => {
                    map.get(key).cloned().ok_or_else(|| {
                        error(
                            EvalErrorCode::NotFound,
                            format!("no key `{key}` in map"),
                            span,
                        )
                    })
                }
                (base_value, index) => Err(error(
                    EvalErrorCode::Type,
                    format!(
                        "cannot index {} with {}",
                        base_value.type_name(),
                        index.type_name()
                    ),
                    span,
                )),
            }
        }
        Postfix::Facet(_) => Err(error(
            EvalErrorCode::Validation,
            "facets are not available in the evaluator (T114/T116)",
            span,
        )),
        Postfix::Action { .. } => Err(error(
            EvalErrorCode::Validation,
            "actions are not available in the evaluator (T114/T116)",
            span,
        )),
        Postfix::Overlay(_) => Err(error(
            EvalErrorCode::Validation,
            "environment overlays are not available in the evaluator (T116)",
            span,
        )),
    }
}

/// How an external command's result is presented to the script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExternalMode {
    /// L0 value context: stdout as a `Str`; non-zero is an error.
    Value,
    /// Cmd statement / boolean chain: status 0 → `true`, non-zero → `false`.
    Status,
    /// L1 pipeline stage: stdout as `List<Str>` lines; non-zero is an error.
    Stream,
}

/// `bin.<name>` / `bin.<name>(args)` → `(name, args)`.
fn external_call_parts(expr: &Expr) -> Option<(String, Vec<Arg>)> {
    let ExprKind::Postfix { base, step } = &expr.kind else {
        return None;
    };
    let Postfix::Member { name, args } = step else {
        return None;
    };
    let path = path_chain(base)?;
    if path.len() == 1 && path[0] == "bin" {
        Some((name.clone(), args.clone().unwrap_or_default()))
    } else {
        None
    }
}

/// A postfix call path `a.b.c(args)` → `([a,b,c], args)` (args empty when no parentheses).
fn call_path_parts(expr: &Expr) -> Option<(Vec<String>, Vec<Arg>)> {
    let ExprKind::Postfix { base, step } = &expr.kind else {
        return None;
    };
    let Postfix::Member { name, args } = step else {
        return None;
    };
    let mut path = path_chain(base)?;
    path.push(name.clone());
    Some((path, args.clone().unwrap_or_default()))
}

fn eval_boolean_operand(expr: &Expr, ctx: &mut Ctx) -> Result<bool, EvalValue> {
    if let Some((bin, args)) = external_call_parts(expr) {
        return eval_external_status(&bin, &args, expr.span, ctx);
    }
    let value = eval_expr(expr, ctx)?;
    Ok(semantics::is_truthy(&value))
}

fn eval_external_status(
    bin: &str,
    args: &[Arg],
    span: Span,
    ctx: &mut Ctx,
) -> Result<bool, EvalValue> {
    let value = eval_external_command(bin, args, None, span, ctx, ExternalMode::Status)?;
    match value {
        EvalValue::Bool(flag) => Ok(flag),
        _ => Ok(false),
    }
}

fn eval_external_command(
    bin: &str,
    args: &[Arg],
    stdin: Option<Vec<u8>>,
    span: Span,
    ctx: &mut Ctx,
    mode: ExternalMode,
) -> Result<EvalValue, EvalValue> {
    let argv = eval_external_args(bin, args, ctx)?;
    run_external_command(bin, argv, stdin, span, ctx, mode)
}

fn eval_external_stream(
    bin: &str,
    args: &[Arg],
    stdin: Option<Vec<u8>>,
    span: Span,
    ctx: &mut Ctx,
) -> Result<EvalValue, EvalValue> {
    eval_external_command(bin, args, stdin, span, ctx, ExternalMode::Stream)
}

fn eval_external_args(bin: &str, args: &[Arg], ctx: &mut Ctx) -> Result<Vec<String>, EvalValue> {
    let mut out = Vec::new();
    let mut named: Vec<(String, EvalValue, Span)> = Vec::new();
    for arg in args {
        match &arg.kind {
            ArgKind::Expr(expr) => {
                let value = eval_expr(expr, ctx)?;
                append_argv_value(value, arg.span, &mut out)?;
            }
            ArgKind::Flag(flag) => {
                ctx.charge(flag.len().saturating_add(24), arg.span)?;
                out.push(flag.clone());
            }
            ArgKind::Named { name, value } => {
                let evaluated = eval_expr(value, ctx)?;
                named.push((name.clone(), evaluated, arg.span));
            }
        }
    }
    if named.is_empty() {
        return Ok(out);
    }
    let table = ctx.host.as_ref().and_then(|host| host.switch_table(bin));
    let Some(table) = table else {
        // Behaviour unchanged for a binary with no derived table: named arguments are refused
        // with the pre-T136 E_TYPE, and nothing is spawned.
        let (name, _, arg_span) = &named[0];
        return Err(error(
            EvalErrorCode::Type,
            format!("external commands do not accept named argument `{name}`"),
            *arg_span,
        ));
    };
    for (name, value, arg_span) in named {
        let Some(spec) = table.lookup(&name) else {
            let spelling = name.trim_start_matches('-');
            return Err(error(
                EvalErrorCode::Validation,
                format!("bin.`{bin}` has no switch `{name}` (unknown long switch `--{spelling}`)"),
                arg_span,
            ));
        };
        let pieces = validate_switch_argument(bin, spec, &value, arg_span)?;
        out.extend(pieces);
    }
    Ok(out)
}

fn validate_switch_argument(
    bin: &str,
    spec: &SwitchSpec,
    value: &EvalValue,
    span: Span,
) -> Result<Vec<String>, EvalValue> {
    let expected = spec.value_type.label();
    let flag = long_flag(spec);
    let type_error = |got: &str| {
        error(
            EvalErrorCode::Type,
            format!(
                "bin.`{bin}`: switch `{}` expects {expected}, got {got}",
                spec.display_name()
            ),
            span,
        )
    };
    match &spec.value_type {
        SwitchType::Bool => {
            let EvalValue::Bool(flag_value) = value else {
                return Err(type_error(value.type_name()));
            };
            if spec.takes_value {
                Ok(vec![format!("{flag}={flag_value}")])
            } else if *flag_value {
                Ok(vec![flag])
            } else if spec.negatable {
                let name = spec.display_name();
                Ok(vec![format!("--no-{name}")])
            } else {
                Ok(Vec::new())
            }
        }
        SwitchType::Int => match value {
            EvalValue::Int(number) => Ok(value_argument(spec, &flag, &number.to_string())),
            other => Err(type_error(other.type_name())),
        },
        SwitchType::Path => match value {
            EvalValue::Str(text) => Ok(value_argument(spec, &flag, text)),
            EvalValue::CellPath(path) => Ok(value_argument(spec, &flag, path)),
            other => Err(type_error(other.type_name())),
        },
        SwitchType::Glob => match value {
            EvalValue::Str(text) => Ok(value_argument(spec, &flag, text)),
            EvalValue::CellPath(path) => Ok(value_argument(spec, &flag, path)),
            EvalValue::Opaque(raw) => {
                let text = raw.strip_prefix("glob:").unwrap_or(raw);
                Ok(value_argument(spec, &flag, text))
            }
            other => Err(type_error(other.type_name())),
        },
        SwitchType::Regex => match value {
            EvalValue::Str(text) => Ok(value_argument(spec, &flag, text)),
            EvalValue::CellPath(path) => Ok(value_argument(spec, &flag, path)),
            EvalValue::Regex(regex) => {
                let text = if regex.flags.is_empty() {
                    regex.pattern.clone()
                } else {
                    format!("(?{}){}", regex.flags, regex.pattern)
                };
                Ok(value_argument(spec, &flag, &text))
            }
            other => Err(type_error(other.type_name())),
        },
        SwitchType::Enum { values } => match value {
            EvalValue::Str(text) if values.iter().any(|allowed| allowed == text) => {
                Ok(value_argument(spec, &flag, text))
            }
            EvalValue::Str(text) => Err(error(
                EvalErrorCode::Type,
                format!(
                    "bin.`{bin}`: switch `{}` expects {expected}, got `{text}`",
                    spec.display_name()
                ),
                span,
            )),
            other => Err(type_error(other.type_name())),
        },
        SwitchType::Any => {
            let text = switch_value_text(value);
            Ok(value_argument(spec, &flag, &text))
        }
    }
}

fn value_argument(spec: &SwitchSpec, flag: &str, text: &str) -> Vec<String> {
    if spec.takes_value {
        vec![format!("{flag}={text}")]
    } else {
        vec![flag.to_string(), text.to_string()]
    }
}

fn long_flag(spec: &SwitchSpec) -> String {
    if spec.long.starts_with('-') {
        spec.long.clone()
    } else {
        format!("--{}", spec.long)
    }
}

fn switch_value_text(value: &EvalValue) -> String {
    match value {
        EvalValue::Str(text) => text.clone(),
        EvalValue::CellPath(path) => path.clone(),
        EvalValue::Opaque(raw) => raw.strip_prefix("glob:").unwrap_or(raw).to_string(),
        EvalValue::Null => "null".to_string(),
        other => other.to_text(),
    }
}

fn argv_from_values(values: Vec<EvalValue>, span: Span) -> Result<Vec<String>, EvalValue> {
    let mut out = Vec::new();
    for value in values {
        append_argv_value(value, span, &mut out)?;
    }
    Ok(out)
}

fn append_argv_value(value: EvalValue, span: Span, out: &mut Vec<String>) -> Result<(), EvalValue> {
    match value {
        EvalValue::Str(text) => out.push(text),
        EvalValue::Int(number) => out.push(number.to_string()),
        EvalValue::Float(number) => out.push(EvalValue::Float(number).to_text()),
        EvalValue::Size(size) => out.push(size.to_string()),
        EvalValue::Duration(duration) => out.push(duration.to_string()),
        EvalValue::CellPath(path) => out.push(path),
        EvalValue::List(items) => {
            for item in items {
                match item {
                    EvalValue::Str(text) => out.push(text),
                    other => {
                        return Err(error(
                            EvalErrorCode::Type,
                            format!(
                                "an external command List argument must contain only Str, got {}",
                                other.type_name()
                            ),
                            span,
                        ));
                    }
                }
            }
        }
        other => {
            return Err(error(
                EvalErrorCode::Type,
                format!(
                    "an external command argument cannot be {} (argv entries are text; Bool is refused)",
                    other.type_name()
                ),
                span,
            ));
        }
    }
    Ok(())
}

fn pipeline_stdin(value: &EvalValue, span: Span) -> Result<Vec<u8>, EvalValue> {
    match value {
        EvalValue::Str(text) => Ok(text.as_bytes().to_vec()),
        EvalValue::List(items) => {
            let mut text = String::new();
            for item in items {
                match item {
                    EvalValue::Str(line) => {
                        text.push_str(line);
                        text.push('\n');
                    }
                    other => {
                        return Err(error(
                            EvalErrorCode::Type,
                            format!(
                                "pipeline stdin to an external command expects Str or List<Str>, got List containing {}",
                                other.type_name()
                            ),
                            span,
                        ));
                    }
                }
            }
            Ok(text.into_bytes())
        }
        other => Err(error(
            EvalErrorCode::Type,
            format!(
                "pipeline stdin to an external command expects Str or List<Str>, got {}",
                other.type_name()
            ),
            span,
        )),
    }
}

fn stderr_tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim_end();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4096 {
        trimmed.to_string()
    } else {
        chars[chars.len() - 4096..].iter().collect()
    }
}

fn command_failure(bin: &str, status: i32, stderr: &[u8], span: Span) -> EvalValue {
    let tail = stderr_tail(stderr);
    let mut message = format!("command `{bin}` exited with status {status}");
    if !tail.is_empty() {
        message.push_str("; stderr: ");
        message.push_str(&tail);
    }
    error(EvalErrorCode::Validation, message, span)
}

fn run_external_command(
    bin: &str,
    argv: Vec<String>,
    stdin: Option<Vec<u8>>,
    span: Span,
    ctx: &mut Ctx,
    mode: ExternalMode,
) -> Result<EvalValue, EvalValue> {
    let redirects = ctx.take_redirects();
    let mut stdin_redirect: Option<(String, Span)> = None;
    let mut stdout_redirect: Option<(bool, String, Span)> = None;
    for redirect in redirects {
        match redirect.kind {
            RedirectKind::Stdin => {
                stdin_redirect = Some((redirect.target, redirect.span));
            }
            RedirectKind::Stdout => {
                stdout_redirect = Some((false, redirect.target, redirect.span));
            }
            RedirectKind::StdoutAppend => {
                stdout_redirect = Some((true, redirect.target, redirect.span));
            }
            RedirectKind::Stderr
            | RedirectKind::StderrAppend
            | RedirectKind::Both
            | RedirectKind::BothAppend => {
                return Err(error(
                    EvalErrorCode::Validation,
                    "only `<`, `>` and `>>` redirects are implemented in T115",
                    redirect.span,
                ));
            }
        }
    }
    let mut stdin_bytes = stdin;
    if let Some((path, redirect_span)) = stdin_redirect {
        let Some(host) = ctx.host.as_mut() else {
            return Err(error(
                EvalErrorCode::NotFound,
                format!("external binary `{bin}` is not available (no host configured)"),
                span,
            ));
        };
        let bytes = host
            .read_redirect(&path)
            .map_err(|failure| EvalValue::Error(attach_span(failure, redirect_span)))?;
        stdin_bytes = Some(bytes);
    }
    let output: ExternalOutput = {
        let Some(host) = ctx.host.as_mut() else {
            return Err(error(
                EvalErrorCode::NotFound,
                format!("external binary `{bin}` is not available (no host configured)"),
                span,
            ));
        };
        host.run_external(bin, &argv, stdin_bytes.as_deref())
            .map_err(|failure| EvalValue::Error(attach_span(failure, span)))?
    };
    let stdout_redirected = stdout_redirect.is_some();
    if let Some((append, path, redirect_span)) = stdout_redirect {
        let Some(host) = ctx.host.as_mut() else {
            return Err(error(
                EvalErrorCode::NotFound,
                format!("external binary `{bin}` is not available (no host configured)"),
                span,
            ));
        };
        host.write_redirect(&path, append, &output.stdout)
            .map_err(|failure| EvalValue::Error(attach_span(failure, redirect_span)))?;
    }
    ctx.charge(output.stdout.len().saturating_add(24), span)?;
    match mode {
        ExternalMode::Status => Ok(EvalValue::Bool(output.status == 0)),
        ExternalMode::Value => {
            if output.status != 0 {
                return Err(command_failure(bin, output.status, &output.stderr, span));
            }
            if stdout_redirected {
                Ok(EvalValue::Str(String::new()))
            } else {
                Ok(EvalValue::Str(
                    String::from_utf8_lossy(&output.stdout).into_owned(),
                ))
            }
        }
        ExternalMode::Stream => {
            if output.status != 0 {
                return Err(command_failure(bin, output.status, &output.stderr, span));
            }
            if stdout_redirected {
                return Ok(EvalValue::List(Vec::new()));
            }
            let text = String::from_utf8_lossy(&output.stdout);
            let mut lines: Vec<EvalValue> = Vec::new();
            for line in text.lines() {
                ctx.charge(line.len().saturating_add(24), span)?;
                lines.push(EvalValue::Str(line.to_string()));
            }
            Ok(EvalValue::List(lines))
        }
    }
}
