//! The Codex language AST (§8.2 with the v3.9 additions). Every node carries a
//! [`Span`]; interpolation is AST (`StrPart::Expr`), not string surgery.

use codex_proto::Span;

/// A parsed program: a sequence of statements (possibly empty).
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The statements in source order.
    pub stmts: Vec<Stmt>,
    /// The whole source range.
    pub span: Span,
}

/// A statement with its span.
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    /// The statement kind.
    pub kind: StmtKind,
    /// The statement's span.
    pub span: Span,
}

/// Statement forms of §8.2 (and the v3.9 redirect additions on expression statements).
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// `let name = value`.
    Let {
        /// The bound name.
        name: String,
        /// The bound expression.
        value: Expr,
    },
    /// `[export] fn mount.path(params) block`, with an optional doc comment (`#: …`)
    /// directly above the definition.
    Fn {
        /// `export` was written.
        export: bool,
        /// The dotted mount path (§8.5/§8.13); one element for a plain function.
        path: Vec<String>,
        /// The parameters.
        params: Vec<Param>,
        /// The body block.
        body: Block,
        /// The `#:` doc comment lines directly above the `fn`, joined with spaces.
        doc: Option<String>,
    },
    /// `if cond block [else if | else block]`.
    If {
        /// The condition.
        cond: Expr,
        /// The then block.
        then_block: Block,
        /// The optional `else` branch.
        else_branch: Option<ElseBranch>,
    },
    /// `for var in iter block`.
    For {
        /// The loop variable.
        var: String,
        /// The iterated expression.
        iter: Expr,
        /// The loop body.
        body: Block,
    },
    /// `while cond block`.
    While {
        /// The condition.
        cond: Expr,
        /// The loop body.
        body: Block,
    },
    /// `match scrutinee { pattern => body … }`.
    Match {
        /// The matched expression.
        scrutinee: Expr,
        /// The arms in source order.
        arms: Vec<MatchArm>,
    },
    /// `[set] target (= | += | -=) value`.
    Assign {
        /// `set` was written.
        set: bool,
        /// The operator.
        op: AssignOp,
        /// The assignment target (a cell path expression).
        target: Expr,
        /// The assigned expression.
        value: Expr,
    },
    /// An expression statement, optionally with redirects (`expr > path`).
    Expr {
        /// The expression.
        expr: Expr,
        /// Trailing redirects (`>`, `>>`, `!>`, `!>>`, `:>`, `:>>`, `<`).
        redirects: Vec<Redirect>,
    },
    /// A command statement (`copy a b`, `wc -l`): statement-initial verb, argument atoms,
    /// optional actions.
    Cmd {
        /// The verb identifier.
        verb: String,
        /// The argument atoms (expressions or flag-like atoms).
        args: Vec<Arg>,
        /// The `~action` suffixes.
        actions: Vec<Action>,
        /// Trailing redirects.
        redirects: Vec<Redirect>,
    },
}

/// The `else` branch of an `if`: a block or another `if`.
#[derive(Clone, Debug, PartialEq)]
pub enum ElseBranch {
    /// `else if …` (a nested `Stmt::If`).
    If(Box<Stmt>),
    /// `else { … }`.
    Block(Block),
}

/// One parameter: `name` or `name = default`.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// The parameter name.
    pub name: String,
    /// The type annotation source text (`Str`, `ExistingPath{dir}`, …), when written.
    pub annotation: Option<String>,
    /// The default expression, when written.
    pub default: Option<Expr>,
    /// The parameter's span.
    pub span: Span,
}

/// A brace block: `{ stmt … }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// The statements.
    pub stmts: Vec<Stmt>,
    /// The block's span (including the braces).
    pub span: Span,
}

/// One `match` arm.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchArm {
    /// The pattern.
    pub pattern: Pattern,
    /// The arm body: an expression or a block.
    pub body: BlockOrExpr,
    /// The arm's span.
    pub span: Span,
}

/// A `match` arm body: an expression or a block.
#[derive(Clone, Debug, PartialEq)]
pub enum BlockOrExpr {
    /// An expression body.
    Expr(Expr),
    /// A block body.
    Block(Block),
}

/// A `match` pattern with its span.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// The pattern kind.
    pub kind: PatternKind,
    /// The pattern's span.
    pub span: Span,
}

/// Patterns: a literal, a binding identifier, `_`, or `_ if guard`.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternKind {
    /// A literal pattern.
    Literal(Literal),
    /// A string literal pattern (plain or with interpolation parts).
    Str(StrLit),
    /// A binding identifier (or `_` as a plain wildcard).
    Bind(String),
    /// `_ if guard`.
    WildcardIf(Box<Expr>),
}

/// The `=` / `+=` / `-=` of an assignment.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum AssignOp {
    /// `=`.
    Set,
    /// `+=`.
    Append,
    /// `-=`.
    Remove,
}

/// A redirect target: `> path` and friends (§8.3 SR-02).
#[derive(Clone, Debug, PartialEq)]
pub struct Redirect {
    /// Which stream(s).
    pub kind: RedirectKind,
    /// The path expression.
    pub target: Expr,
    /// The redirect's span.
    pub span: Span,
}

/// Redirect kinds.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum RedirectKind {
    /// `>` stdout.
    Stdout,
    /// `>>` append stdout.
    StdoutAppend,
    /// `!>` stderr.
    Stderr,
    /// `!>>` append stderr.
    StderrAppend,
    /// `:>` both streams.
    Both,
    /// `:>>` append both streams.
    BothAppend,
    /// `<` stdin.
    Stdin,
}

/// An expression with its span.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    /// The expression kind.
    pub kind: ExprKind,
    /// The expression's span.
    pub span: Span,
}

/// Expression forms.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// A literal (number, size, duration, percent, bool, null, regex, glob).
    Literal(Literal),
    /// A string literal: short/fenced/raw, with interpolation parts.
    Str(StrLit),
    /// A list literal `[…]`.
    List(Vec<Expr>),
    /// A map literal `{ key: expr }`.
    Map(Vec<MapEntry>),
    /// A bare identifier (a cell path head, `let`-bound name, pattern name, …).
    Ident(String),
    /// A bare `ENV_IDENT` read (§8.3 SR-06: exactly `env.<NAME>`).
    EnvRead(String),
    /// A call `name(args)`.
    Call {
        /// The called identifier.
        name: String,
        /// The arguments.
        args: Vec<Arg>,
    },
    /// A parenthesised expression `(expr)` (kept in the AST: the canonical writer keeps the
    /// author's parentheses).
    /// A block used as an expression: `{ … }`.
    Block(Block),
    /// A lambda: `x => expr` or `(params) => expr`.
    Lambda {
        /// The parameters.
        params: Vec<Param>,
        /// The body expression.
        body: Box<Expr>,
    },
    /// A unary operation (`!`, `not`, `-`).
    Unary {
        /// The operator.
        op: UnaryOp,
        /// The operand.
        expr: Box<Expr>,
    },
    /// A binary operation (boolean, comparison, pipeline, arithmetic).
    Binary {
        /// The operator.
        op: BinOp,
        /// The left operand.
        lhs: Box<Expr>,
        /// The right operand.
        rhs: Box<Expr>,
    },
    /// A range `start..end` (`start`/`end` may be omitted: `..b`, `a..`, `..`).
    Range {
        /// The optional start.
        start: Option<Box<Expr>>,
        /// The optional end.
        end: Option<Box<Expr>>,
    },
    /// A postfix step applied to a base expression.
    Postfix {
        /// The base expression.
        base: Box<Expr>,
        /// The postfix step.
        step: Postfix,
    },
}

/// One map-literal entry.
#[derive(Clone, Debug, PartialEq)]
pub struct MapEntry {
    /// The key.
    pub key: MapKey,
    /// The value expression.
    pub value: Expr,
    /// The entry's span.
    pub span: Span,
}

/// A map-literal key: an identifier or a string.
#[derive(Clone, Debug, PartialEq)]
pub enum MapKey {
    /// A bare identifier key.
    Ident(String),
    /// A string key.
    Str(String),
}

/// A string literal: raw (`r"…"`/`r```…```) or interpolating, as parts.
#[derive(Clone, Debug, PartialEq)]
pub struct StrLit {
    /// `true` for `r`-prefixed strings: no escapes, no interpolation.
    pub raw: bool,
    /// The parts in order.
    pub parts: Vec<StrPart>,
}

/// One part of a string literal.
#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    /// Literal text (after escape processing and, for fenced strings, dedent).
    Lit(String),
    /// An interpolated `{ expr }`.
    Expr(Expr),
}

/// Literal values.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// An integer or float literal; `raw` is the source lexeme (underscores kept).
    Number(String),
    /// A size literal (`4MiB`, `2GB`, …); the source lexeme.
    Size(String),
    /// A duration literal (`2s`, `1m30s`, …); the source lexeme.
    Duration(String),
    /// A percent literal (`50%`); the source lexeme.
    Percent(String),
    /// `true` / `false`.
    Bool(bool),
    /// `null`.
    Null,
    /// A regex literal `/…/`; the text between the slashes, escapes kept as written.
    Regex(String),
    /// A glob literal `'…'` (a Query, not a Str).
    Glob(String),
}

/// A postfix step.
#[derive(Clone, Debug, PartialEq)]
pub enum Postfix {
    /// `.name` or `.name(args)` (a member access / method call).
    Member {
        /// The segment name.
        name: String,
        /// The call arguments when `(` follows.
        args: Option<Vec<Arg>>,
    },
    /// `.(args)` — pipe-style application.
    Apply(Vec<Arg>),
    /// `@facet` (`@ident` or `@"str"`).
    Facet(FacetName),
    /// `~action[(args)]`.
    Action {
        /// The action name.
        name: String,
        /// The call arguments when `(` follows.
        args: Option<Vec<Arg>>,
    },
    /// `[expr]` — an index or slice.
    Index(Box<Expr>),
    /// `[ENV_IDENT, ENV_IDENT=expr, …]` — an environment overlay (§8.12).
    Overlay(Vec<EnvBind>),
}

/// A facet name in `@facet`.
#[derive(Clone, Debug, PartialEq)]
pub enum FacetName {
    /// `@ident`.
    Name(String),
    /// `@"str"`.
    Str(String),
}

/// One `ENV_IDENT [= expr]` binding of an environment overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvBind {
    /// The variable name.
    pub name: String,
    /// The value expression, when written.
    pub value: Option<Expr>,
    /// The binding's span.
    pub span: Span,
}

/// One call/command argument atom.
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    /// The atom kind.
    pub kind: ArgKind,
    /// The atom's span.
    pub span: Span,
}

/// Argument atoms: an expression, a flag-like atom (`-l`, `-la`, `--json`, `-n5`), or a named
/// argument (`by = f`, `sep = ":"`) in a call argument list.
#[derive(Clone, Debug, PartialEq)]
pub enum ArgKind {
    /// An expression argument.
    Expr(Expr),
    /// A flag-like atom (accepted only in call / command argument position).
    Flag(String),
    /// A named (keyword) argument `name = value`, accepted by builtins.
    Named {
        /// The parameter name.
        name: String,
        /// The argument value expression.
        value: Expr,
    },
}

/// A `~action` suffix of a command statement.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// The action name.
    pub name: String,
    /// The call arguments when `(` follows.
    pub args: Option<Vec<Arg>>,
    /// The action's span.
    pub span: Span,
}

/// Unary operators.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `!` / `not` / `¬`.
    Not,
    /// `-`.
    Neg,
}

/// Binary operators.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `||` / `∨` / `or`.
    OrOr,
    /// `|` / `⋎` (the eager pair).
    Or,
    /// `&&` / `∧` / `and`.
    AndAnd,
    /// `&` / `⋏` (the eager pair).
    And,
    /// `==` / `≡`.
    Eq,
    /// `!=` / `≠`.
    Ne,
    /// `<`.
    Lt,
    /// `<=` / `≤`.
    Le,
    /// `>` / `≥` is [`BinOp::Ge`]; plain `>`.
    Gt,
    /// `>=` / `≥`.
    Ge,
    /// `~=` / `≃`.
    Match,
    /// `!~` / `≄`.
    NotMatch,
    /// `in` / `∈`.
    In,
    /// `|>` / `->` / `▷`.
    Pipe,
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `*`.
    Mul,
    /// `/`.
    Div,
    /// `%`.
    Mod,
}

impl BinOp {
    /// Binding strength, low to high (used by the canonical writer to place parentheses).
    pub const fn precedence(self) -> u8 {
        match self {
            BinOp::OrOr | BinOp::Or => 1,
            BinOp::AndAnd | BinOp::And => 2,
            BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Le
            | BinOp::Gt
            | BinOp::Ge
            | BinOp::Match
            | BinOp::NotMatch
            | BinOp::In => 3,
            BinOp::Pipe => 5,
            BinOp::Add | BinOp::Sub => 6,
            BinOp::Mul | BinOp::Div | BinOp::Mod => 7,
        }
    }

    /// The canonical ASCII spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            BinOp::OrOr => "||",
            BinOp::Or => "|",
            BinOp::AndAnd => "&&",
            BinOp::And => "&",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Match => "~=",
            BinOp::NotMatch => "!~",
            BinOp::In => "in",
            BinOp::Pipe => "|>",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
        }
    }
}
