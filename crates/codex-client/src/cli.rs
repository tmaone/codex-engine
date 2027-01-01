//! The command-line surface of M0: `codex get` and `codex tree` (M0-DoR D4, ORD-004).

use clap::{Args, Parser, Subcommand, ValueEnum};

/// `codex` — the Codex Engine command line (M0: `get`, `tree`; M1: `set`, `rollback`).
#[derive(Debug, Parser)]
#[command(
    name = "codex",
    version,
    about = "Codex Engine — the addressable machine graph",
    long_about = None,
    disable_help_subcommand = true
)]
pub struct Cli {
    /// The verb to run.
    #[command(subcommand)]
    pub command: Command,
}

/// The M0 verbs.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Resolve a cell and print its value, or the requested facet(s)
    Get {
        /// Cell path, optionally with facet selectors: `env.PATH`, `env.PATH@type`, `env.PATH@type,@desc`
        cell: String,
        /// Print one JSON object (sorted keys) instead of text
        #[arg(long)]
        json: bool,
        /// Pretty-print the JSON object (use with --json)
        #[arg(long)]
        pretty: bool,
    },
    /// List the children of a cell
    Tree {
        /// Cell path: `fs.~`, `env`, `bin`
        cell: String,
        /// Levels of children to list (0 = only the cell itself)
        #[arg(long, default_value_t = 1)]
        depth: u32,
        /// Print the tree as JSON (sorted keys) instead of text
        #[arg(long)]
        json: bool,
        /// Pretty-print the JSON tree (use with --json)
        #[arg(long)]
        pretty: bool,
    },
    /// Look up a file type by extension, MIME type or path (`codex type x.ts`, `image/png`, `./photo.png`)
    Type {
        /// Extension (`x.ts`/`ts`), MIME (`image/png`) or path (`./photo.png`, `/tmp/x`)
        arg: String,
        /// Print the result as JSON (candidates array, merged record, or recognition object)
        #[arg(long)]
        json: bool,
    },
    /// Package catalogues: catalog, count, refresh
    Pkg {
        /// The package catalogue subcommand
        #[command(subcommand)]
        command: PkgCommand,
    },
    /// Job management: list, run, enable/disable, status
    Job {
        #[command(subcommand)]
        command: JobCommand,
    },
    /// Cron scheduler: list, next, run
    Cron {
        #[command(subcommand)]
        command: CronCommand,
    },
    /// Elevated (sudo) operations: list, check, exec, allow, deny
    Elevated {
        #[command(subcommand)]
        command: ElevatedCommand,
    },
    /// Seed build reproducibility: check the committed seeds reproduce
    Seed {
        #[command(subcommand)]
        command: SeedCommand,
    },
    /// Execution contracts: run, check, dry-run an envelope; show queue and leases (§16)
    Contract {
        #[command(subcommand)]
        command: ContractCommand,
    },
    /// Slot resolution: candidates with a counter and provenance, or unresolved with reasons
    Slot {
        #[command(subcommand)]
        command: SlotCommand,
    },
    /// Plan a sentence into a chain skeleton with typed slots (§14.2)
    Plan {
        /// The sentence
        sentence: String,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Intent compiler (§15): plan, run, verify, report, undo
    Intent {
        #[command(subcommand)]
        command: IntentCommand,
    },
    /// Toolchains and grounding (§11): use, show, ext, lock, gc, ground, cards
    Toolchain {
        #[command(subcommand)]
        command: ToolchainCommand,
    },
    /// The network-resident home (§37.9): attach, status, detach a workspace set
    Home {
        #[command(subcommand)]
        command: HomeCommand,
    },
    /// The network (§37.1–§37.4): identity, invites, join, serve, aliases, caps, grants, audit
    Net {
        #[command(subcommand)]
        command: NetCommand,
    },
    /// Mount a remote node's share, or a local source (graph, sessions, seed, models, claims),
    /// as a filesystem (macOS FSKit / FUSE-T; Linux fuse3)
    Mount {
        /// <alias>[:<prefix>] (omit with --list, --source or `status`)
        target: Option<String>,
        /// The mountpoint (default ~/codex-mounts/<name>)
        mountpoint: Option<String>,
        /// The mountpoint (the flag spelling: `codex mount <alias> --mountpoint <dir>`)
        #[arg(long = "mountpoint")]
        mountpoint_flag: Option<String>,
        /// The peer's share name (default: the alias)
        #[arg(long)]
        share: Option<String>,
        /// A local source: `graph` | `sessions` | `seed` | `models` | `claims`
        #[arg(long)]
        source: Option<String>,
        /// The graph domain (`--source graph --domain env`; omit for the whole graph)
        #[arg(long)]
        domain: Option<String>,
        /// A source root: the model store or the claim ledger directory
        #[arg(long)]
        root: Option<String>,
        /// Open the graph source writable (writes go through the `codex set` gate; default --ro)
        #[arg(long)]
        rw: bool,
        /// The adapter to mount with: `nfs` (alias `fuser-nfs`) | `macfuse` | `fuse-t-fskit` |
        /// `fuse-t` (macOS) | `fuse3` (Linux)
        /// (default: the first present, NFSv4.1 first on both OSes — ORD-203)
        #[arg(long)]
        driver: Option<String>,
        /// Mount read-only
        #[arg(long)]
        ro: bool,
        /// List this host's mounts
        #[arg(long)]
        list: bool,
        /// Print the mount plan instead of mounting
        #[arg(long)]
        plan: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Unmount a codex mount (by mountpoint or alias)
    Unmount {
        /// A mountpoint or alias
        target: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The configuration palette: sections, types, defaults, sources (§17)
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// The `.codex/.secrets` encrypted vault
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// Dispatch a script to a network node (`local` forwards `node.<alias>.*` through the backend)
    Dispatch {
        /// The peer alias (or node id, or `local`)
        peer: String,
        /// The script (statements: get / set / append / run / bundle)
        script: String,
        /// An overlay value `key=value` (read-only on the remote as `overlay.<key>`)
        #[arg(long = "overlay")]
        overlay: Vec<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The provider table (§7.7): operations mapped to modern utilities (routable, never replaced)
    Provider {
        #[command(subcommand)]
        command: ProviderCommand,
    },
    /// The dev domain (§12): tree, lang, lsp, edit, db, files
    Dev {
        #[command(subcommand)]
        command: DevCommand,
    },
    /// The container root domain (§12.7): ps, images, version, limits
    Container {
        #[command(subcommand)]
        command: ContainerCommand,
    },
    /// The models root domain (§30.13–§30.16): the roster, enlistment, bindings, coverage,
    /// the tuner and its explanation
    Models {
        #[command(subcommand)]
        command: ModelsCommand,
    },
    /// The `srv` registry — the node capability context (Plan 9 `/srv`; ORD-204): each entry
    /// `{ name, endpoint, idl, grants, status }` with its Varlink-shaped IDL
    Srv {
        #[command(subcommand)]
        command: SrvCommand,
    },
    /// The job digest, the action cache and placement (T209; 2-R102 §3.4): submit work, read a
    /// result, cancel a job, inspect the cache
    Jobs {
        #[command(subcommand)]
        command: JobsCommand,
    },
    /// The answer store (T210; ORD-206): same question → same answer, pinned — get, pin,
    /// unpin, list, prune, share, judge
    Answers {
        #[command(subcommand)]
        command: AnswersCommand,
    },
    /// A remote session on a peer (`srv/cpu`; T211): `codex cpu <node> [--cwd <dir>] [-- <command…>]`
    /// attaches a leased PTY session on the node; `codex cpu list <node>` lists its sessions
    #[command(args_conflicts_with_subcommands = true)]
    Cpu {
        #[command(subcommand)]
        command: Option<CpuCommand>,
        /// The peer alias to attach to
        target: Option<String>,
        /// The working directory on the peer (default: the grant's root)
        #[arg(long)]
        cwd: Option<String>,
        /// The lease of the session, in seconds
        #[arg(long, default_value_t = 300)]
        lease: u64,
        /// Print the session summary as JSON
        #[arg(long)]
        json: bool,
        /// The command of the session (after `--`; default: the peer's shell)
        #[arg(last = true)]
        command_line: Vec<String>,
    },
    /// Change the session location (`ctx.loc`; fs paths also set `ctx.cwd`)
    Cd {
        /// Location: an fs path (`/…`, `~…`, `.`, `..`, an existing dir) or a graph cell path
        /// (`sys.devices`); `-` goes to `ctx.prev`; omit for `$HOME`
        loc: Option<String>,
    },
    /// Push the current location onto `ctx.stack` and move to a new location
    Pushd {
        /// Location: fs path or graph cell path
        loc: String,
    },
    /// Pop the top location from `ctx.stack` and move there
    Popd,
    /// Bind a session alias (and record an import) for a cell path
    Import {
        /// The cell path to bind
        cell: String,
        /// The literal `as` keyword when an alias follows
        #[arg(value_name = "as")]
        as_kw: Option<String>,
        /// The alias name (dotted names are allowed)
        #[arg(value_name = "alias")]
        alias: Option<String>,
    },
    /// Print the session context (cwd, loc, prev, stack, aliases, imports, history)
    Context {
        /// Print one JSON object instead of the text summary
        #[arg(long)]
        json: bool,
    },
    /// Set a cell in a config file: `codex set <addr> (=|+=|-=) <value>`
    ///
    /// Addresses: `config."<file>".<path>` (e.g. `config."~/.config/fish/config.fish".PATH`,
    /// `config."~/app.toml".daemon.workers`) or a shell view: `shell.fish.config.<path>` (the
    /// first segment `paths` is the alias of `PATH`), `shell.fish.confd.<name>.<path>`,
    /// `shell.fish.functions.<name>`. Values are §7.2 literals: `"text"` (strings must be
    /// quoted), numbers, `true`/`false`/`null`, `[...]` lists, `{key: value}` maps.
    ///
    /// `rollback` re-applies the previous value; it does not undo side effects (a package
    /// install, a command run).
    #[command(
        long_about = "Set a cell in a config file: codex set <addr> (=|+=|-=) <value>.\n\n\
Addresses: config.\"<file>\".<path> or a shell view: shell.fish.config.<path> (paths is the \
alias of PATH), shell.fish.confd.<name>.<path>, shell.fish.functions.<name>.\n\n\
Values are §7.2 literals: \"text\" (a bare word must be quoted), numbers, true/false/null, \
[..] lists, {key: value} maps.\n\n\
rollback re-applies the previous value; it does not undo side effects (a package install, a \
command run)."
    )]
    Set {
        /// Write address: `config."<file>".<path>` or `shell.fish.…`
        addr: String,
        /// The operator: `=`, `+=` or `-=`
        #[arg(allow_hyphen_values = true)]
        op: String,
        /// The value literal (`"text"`, 42, true, `[a, b]`, `{k: v}`)
        #[arg(allow_hyphen_values = true)]
        value: String,
        /// Plan and print the dry-run (text or --json) without writing anything
        #[arg(long)]
        dry_run: bool,
        /// Print one JSON object (sorted keys, pretty) instead of text
        #[arg(long)]
        json: bool,
        /// Allow replacing a hard-linked target (`nlink > 1`)
        #[arg(long)]
        break_link: bool,
        /// Consent to a write outside the roots (`/etc/environment`, `environment.d/*.conf`)
        #[arg(long)]
        allow_outside_state: bool,
    },
    /// Roll a cell back to a previous value, or a file to a snapshot (`--file path@hash`)
    ///
    /// `codex rollback <addr> [-n N]` re-applies the value the cell had N commits back (default
    /// 1). `codex rollback --file <path>@<hash>` is a three-way restore: edits made by anyone
    /// else since that commit are kept, our change is reverted; a hunk conflict stops with
    /// E_CONFLICT.
    ///
    /// rollback re-applies the previous value; it does not undo side effects (a package
    /// install, a command run).
    #[command(
        long_about = "Roll a cell back to a previous value, or a file to a snapshot.\n\n\
codex rollback <addr> [-n N] re-applies the previous value (D20: a re-application intent, \
planned against the current file).\n\n\
codex rollback --file <path>@<hash> is a three-way restore: the pre-commit snapshot comes back, \
edits made by anyone else since that commit are kept, and a hunk conflict stops with \
E_CONFLICT.\n\n\
rollback re-applies the previous value; it does not undo side effects (a package install, a \
command run)."
    )]
    Rollback {
        /// Write address (`config."<file>".<path>` or `shell.fish.…`); omit with --file
        addr: Option<String>,
        /// Restore a whole file to a snapshot: `<path>@<hash>` (64-hex blake3, or a prefix)
        #[arg(long, value_name = "PATH@HASH")]
        file: Option<String>,
        /// How many commits back the cell value comes from (default 1)
        #[arg(short = 'n', long = "steps", default_value_t = 1)]
        steps: u32,
        /// Plan and print the rollback (text or --json) without writing anything
        #[arg(long)]
        dry_run: bool,
        /// Print one JSON object (sorted keys, pretty) instead of text
        #[arg(long)]
        json: bool,
    },
    /// Evaluate a codex-lang expression, run a script, read a program from stdin, or start the
    /// REPL: `codex e '1 + 1'`, `codex e`, `codex e -f file.codex [args…]`
    #[command(
        visible_alias = "e",
        long_about = "Evaluate a codex-lang expression, run a script, read a program from stdin, or \
start the REPL.\n\n\
Forms: `codex e '<expr>'`, `codex e -f file.codex [args…]`, `codex e` on a TTY starts the REPL.\n\
The root forms do the same: `codex -e '<expr>'`, `codex <file>`, `codex -` (stdin).\n\n\
REPL commands: :help, :type <expr>, :load <file>, :quit (aliases help, exit, quit).\n\
Startup file: ~/.config/codex/init.codex, else ~/.config/codex/startup.codex; --no-startup\n\
skips it, CODEX_STARTUP points elsewhere, a broken startup file is a typed error.\n\
History: CODEX_HISTORY, else <CODEX_HOME | state root>/history.codex.\n\
Env: CODEX_PATH (script search path), CODEX_STARTUP, CODEX_HISTORY, CODEX_COLOR (auto|always|\n\
never), CODEX_HOME.\n\
Exit: 0 ok, 1 the program failed, 2 usage, 130 SIGINT."
    )]
    Eval {
        /// One expression (or program) to evaluate; omit to read a program from stdin, or start
        /// the eval REPL when stdin and stdout are a TTY
        #[arg(allow_hyphen_values = true)]
        expr: Option<String>,
        /// Run a script file instead (`codex e -f file.codex [args…]`)
        #[arg(short = 'f', long = "file", value_name = "FILE")]
        file: Option<String>,
        /// Script arguments (with `-f`), exposed to the script as `args` and `codex.args`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
        /// Print every value as JSON instead of the CLI's text form
        #[arg(long)]
        json: bool,
        /// Grant writes: let `intent.run` execute through the write gate (without it the eval
        /// host is read-only and `intent.run` is refused)
        #[arg(long)]
        grant: bool,
        /// The REPL prompt symbol (`--prompt ''` empties it)
        #[arg(long, value_name = "STR")]
        prompt: Option<String>,
        /// Skip the startup file (`~/.config/codex/init.codex` or `startup.codex`)
        #[arg(long)]
        no_startup: bool,
        /// No banner on the REPL start
        #[arg(short = 'q', long)]
        quiet: bool,
        /// Run in this directory
        #[arg(long, value_name = "DIR")]
        workspace: Option<String>,
    },
    /// Run a codex script file: `codex s file.codex [args…]` (same output contract as `codex run`)
    #[command(visible_alias = "s")]
    Script {
        /// The script path (a `.codex` file, or any file with a `#!…` shebang)
        script: String,
        /// Script arguments, exposed to the script as `args` (`List<Str>`)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
        /// Print the final value as JSON instead of canonical text
        #[arg(long)]
        json: bool,
    },
    /// Run a Codex script: `codex run <script.codex> [args…]` (hidden alias of `script`)
    ///
    /// Evaluates the script with the stdlib and mounted registry; `bin.<name>` runs an external
    /// binary argv-only (never a shell); `--dry-run` prints the planned invocations instead.
    #[command(hide = true)]
    Run {
        /// The script path (`*.codex`)
        script: String,
        /// Script arguments, exposed to the script as `args` (`List<Str>`)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
        /// Print the final value as JSON instead of canonical text
        #[arg(long)]
        json: bool,
        /// Plan external invocations without executing them (T115; `set` plans arrive T116)
        #[arg(long)]
        dry_run: bool,
    },
    /// List mounted functions (`fn.user.*`) exported under the config home
    Fn {
        #[command(subcommand)]
        command: FnCommand,
    },
    /// Build or inspect the discovery index (`~/.cache/codex/index`)
    Index {
        #[command(subcommand)]
        command: IndexCommand,
    },
    /// Derive or list the `@switches` tables from the captured help/man corpus
    Switches {
        #[command(subcommand)]
        command: SwitchesCommand,
    },
    /// Search the discovery index (fuzzy + lexical; semantic is M3)
    Recall {
        /// The query text (cell path, name-ish word, typo or natural-language phrase)
        #[arg(allow_hyphen_values = true)]
        query: String,
        /// Print the §25.1 cards array as JSON instead of the table
        #[arg(long)]
        json: bool,
        /// Maximum number of cards to return
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Routing override: auto, fuzzy, lexical (semantic is not enabled in M2)
        #[arg(long, value_enum, default_value_t = RecallRouteArg::Auto)]
        route: RecallRouteArg,
        /// Search mode: auto (the router), lexical (BM25 only), hybrid (lexical + dense RRF),
        /// semantic (dense only). Without it the legacy route above applies
        #[arg(long, value_enum)]
        mode: Option<RecallModeArg>,
    },
    /// Embed text with the model runtime (`codex-models`; CPU only) — a T142 probe
    Embed {
        /// The texts to embed
        #[arg(required = true, allow_hyphen_values = true)]
        texts: Vec<String>,
        /// Print the result as JSON (contract, dims, norms, vector heads)
        #[arg(long)]
        json: bool,
        /// Use the hermetic hash embedder (`TinyEmbedder`) instead of the ONNX model
        #[arg(long)]
        tiny: bool,
    },
    /// Audit log view and chain verification (§19.6)
    Audit {
        /// Only records at or after this RFC 3339 UTC timestamp or duration (15m, 1h, 2d)
        #[arg(long)]
        since: Option<String>,
        /// Only records whose path starts with this prefix
        #[arg(long)]
        path: Option<String>,
        /// Print the selected records as JSONL instead of a table
        #[arg(long)]
        json: bool,
        /// Verify the BLAKE3 chain and report the first broken line
        #[arg(long)]
        verify: bool,
    },
    /// Manage agent configs and tokens (`~/.config/codex/agents/<id>.toml`)
    Agents {
        #[command(subcommand)]
        command: AgentsCommand,
    },
    /// Run the stdio MCP bridge (MCP 2026-07-28; read-only resolve/children/status)
    #[command(visible_alias = "m")]
    Mcp {
        /// Remove mutate/exec from tools/list and refuse their calls
        #[arg(long)]
        read_only: bool,
        /// Pin the expected agent id; the request token must match this agent
        #[arg(long)]
        agent: Option<String>,
    },
    /// Service attachment: shipped unit templates, install/control verbs and plans (§18)
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
    /// Daemon: foreground `run` loop and the pure daemon-segment renderer (§18.4, §21.7.2)
    Daemon {
        #[command(subcommand)]
        command: DaemonCommand,
    },
    /// Configuration planes, env chains and discovery cards (M5.9, §10)
    Env(EnvArgs),
    /// The theme set and the WCAG check (M5.5b, §21.8, §21.18.3)
    Theme {
        #[command(subcommand)]
        command: ThemeCommand,
    },
    /// The curated font set and `fonts install` (M5.5b, §21.18.1)
    Fonts {
        #[command(subcommand)]
        command: FontsCommand,
    },
    /// The session journal (M5.7, §22): new, append, close, list, find, show, check, reindex,
    /// preamble, export
    #[command(visible_alias = "j")]
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    /// The workspace front: panes, bars, graphs, find, themes (execs `codex-workspace`; §21)
    #[command(alias = "tui")]
    I {
        /// Arguments for `codex-workspace` (`--snapshot 90x24`, `--theme …`, `--init`, …)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

/// `codex env …` (M5.9, §10): the plane chain, env cells, discovery cards, the write-gate set.
#[derive(Debug, Args)]
pub struct EnvArgs {
    #[command(subcommand)]
    pub command: Option<EnvCommand>,
    /// `env.NAME`, `env.NAME@chain`, `env.NAME@<plane>`, `bin.<cmd>.env[.VAR]`, or a bare NAME
    /// with `--chain`
    pub expr: Option<String>,
    /// Print the precedence chain for NAME
    #[arg(long)]
    pub chain: bool,
    /// Only the row of this plane (`user-login`, `user-shell`, `program`, `daemon`, …)
    #[arg(long)]
    pub plane: Option<String>,
    /// List the planes of the set
    #[arg(long)]
    pub planes: bool,
    /// Load a plane set fixture (JSON) instead of the process environment
    #[arg(long)]
    pub fixture: Option<std::path::PathBuf>,
    /// Discovery card directory (JSON cards), added to the curated seed
    #[arg(long)]
    pub cards: Option<std::path::PathBuf>,
    /// ASCII marks in the chain output
    #[arg(long)]
    pub ascii: bool,
}

/// The `codex env` subcommands (M5.9).
#[derive(Debug, Subcommand)]
pub enum EnvCommand {
    /// Stage (and with --yes, save) NAME=VALUE on a plane through the write gate
    Set {
        /// `NAME=VALUE`
        assignment: String,
        /// The plane to edit (`program` by default)
        #[arg(long, default_value = "program")]
        plane: String,
        /// The config.toml to edit
        #[arg(long)]
        file: std::path::PathBuf,
        /// The write-gate root (must contain the file unless --allow-outside)
        #[arg(long)]
        root: std::path::PathBuf,
        /// Print the offer only
        #[arg(long)]
        dry_run: bool,
        /// Consent: commit through the write gate
        #[arg(long)]
        yes: bool,
        /// Consent to a target outside the root (`--allow-outside-state`)
        #[arg(long)]
        allow_outside: bool,
    },
    /// Remove a variable from a shell rc file or env surface through the write gate
    Unset {
        /// The variable name (`NAME`)
        name: String,
        /// The shell rc file or env surface (`~/.bashrc`, `environment.d/50-codex.conf`)
        #[arg(long)]
        file: std::path::PathBuf,
        /// The write-gate root (must contain the file unless --allow-outside)
        #[arg(long)]
        root: std::path::PathBuf,
        /// Print the plan only (no write)
        #[arg(long)]
        dry_run: bool,
        /// Consent: commit through the write gate
        #[arg(long)]
        yes: bool,
        /// Consent to a target outside the root (`--allow-outside-state`)
        #[arg(long)]
        allow_outside: bool,
    },
}

/// The `codex theme` subcommands (M5.5b).
#[derive(Debug, Subcommand)]
pub enum ThemeCommand {
    /// List the built-in themes (the six curated, terminal and mono)
    List {
        #[arg(long)]
        json: bool,
    },
    /// Run the WCAG AA/3:1 lint over every theme (or one named theme)
    Check {
        #[arg(long)]
        name: Option<String>,
    },
}

/// The `codex fonts` subcommands (M5.5b).
#[derive(Debug, Subcommand)]
pub enum FontsCommand {
    /// List the curated families with licences
    List {
        #[arg(long)]
        json: bool,
    },
    /// Offer the font install (nothing is copied without --yes)
    Install {
        /// The family to install (default: JetBrains Mono)
        #[arg(long)]
        family: Option<String>,
        /// The terminal to write a marker block for: kitty, ghostty, wezterm, foot, iterm2
        #[arg(long)]
        terminal: Option<String>,
        /// Consent: proceed with the install
        #[arg(long)]
        yes: bool,
        /// Install through the stub installer into this directory (tests/dry runs only)
        #[arg(long)]
        stub_root: Option<std::path::PathBuf>,
        /// Offer the nerd glyph tier's font requirement (metadata + offer; external fetch with
        /// consent, no payload bundled)
        #[arg(long)]
        nerd_tier: bool,
    },
}

/// The `codex session` subcommands (M5.7, §22).
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Open a new session file under the session root (prints id= and path=)
    New {
        /// The cwd recorded in the card (default: the current directory)
        #[arg(long)]
        cwd: Option<String>,
        /// The session root (default: $CODEX_SESSION_DIR, $CODEX_STATE_DIR/sessions, ~/.local/state/codex/sessions)
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Append a step to a session: `codex session append <id> <kind> [text]`
    Append {
        /// Session id (or a unique prefix)
        id: String,
        /// Record kind: prompt, eval, output, call, result, plan, refuse, confirm, commit, undo, exec, host_start, host_exit, note, annotate, error
        kind: String,
        /// The step's text
        text: Option<String>,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Close a session: rewrite the card and write the footer
    Close {
        id: String,
        /// ok, error, refused, incomplete
        #[arg(long, default_value = "ok")]
        outcome: String,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// List sessions from the catalog (newest first)
    List {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Find sessions by text over the cards (every term must match)
    Find {
        query: String,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Show a session: echo blocks, the card (--card), or JSON
    Show {
        id: String,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        card: bool,
        #[arg(long)]
        ascii: bool,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Check a session's integrity: footer, digest, corrupt lines, torn tail, seq gaps
    Check {
        id: String,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Rebuild catalog.jsonl from the session files
    Reindex {
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// The preamble query: recent sessions relevant to the cwd and a verb
    Preamble {
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        verb: Option<String>,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
    /// Export a session re-scrubbed by the single scrubber
    Export {
        id: String,
        out: std::path::PathBuf,
        #[arg(long)]
        root: Option<std::path::PathBuf>,
    },
}

/// The `codex daemon` subcommands.
#[derive(Debug, Subcommand)]
pub enum DaemonCommand {
    /// Run the foreground supervised daemon loop (socket, state file, signals, log)
    Run {
        /// Unix socket path (default: CODEX_SOCKET else the §18.3 rule)
        #[arg(long)]
        socket: Option<String>,
        /// State directory (default: CODEX_STATE_DIR / XDG / platform default)
        #[arg(long)]
        state_dir: Option<String>,
        /// Adopt checkpointed jobs from `<state>/handoff.json` (new generation after upgrade)
        #[arg(long)]
        adopt: bool,
        /// Background the loop (spawn the same command without `--detach` and return)
        #[arg(long)]
        detach: bool,
    },
    /// One-shot store check: print schema epoch and version JSON (prepare/verify)
    Check {
        /// Accepted for symmetry; `daemon check` always prints JSON
        #[arg(long)]
        json: bool,
    },
    /// Render the §21.7.2 daemon segment for this client
    Segment {
        /// Print one JSON object `{priority, glyph, text, motion_active}`
        #[arg(long)]
        json: bool,
        /// Available column width (collapses below 100 and drops below 70)
        #[arg(long)]
        cols: Option<u16>,
        /// Motion mode: full | minimal | reduced (§21.19)
        #[arg(long, value_enum)]
        motion: Option<DaemonMotionArg>,
        /// Explicit segment-input JSON (or a file containing it) for tests
        #[arg(long)]
        state: Option<String>,
    },
    /// Hold daemon-arbiter leases for a run: acquire, renew while the command runs, release
    Lease {
        /// The lease keys (`write:<path>`, `prefix:<p>`, …), repeatable
        #[arg(long = "key", required = true)]
        keys: Vec<String>,
        /// The lease TTL in seconds (the heartbeat renews every ttl/3)
        #[arg(long, default_value_t = 120)]
        ttl: u64,
        /// Do not renew during the run: the lease expires at its TTL (the control case)
        #[arg(long)]
        no_renew: bool,
        /// Print one JSON object with the lease, the renewals and the command's exit code
        #[arg(long)]
        json: bool,
        /// The command to run while the lease is held
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// List journaled sessions on disk (`session-<id>.jsonl`); works with the daemon down
    Sessions {
        /// Print one JSON array `[{id, seq, last_ts}]`
        #[arg(long)]
        json: bool,
    },
    /// Print a session journal's records after `--since` directly from disk (daemon may be down)
    Journal {
        /// Session id (`sess-...` or an explicit id)
        session: String,
        /// Print records with seq greater than this cursor
        #[arg(long, default_value_t = 0)]
        since: u64,
        /// Accepted for the client surface; M7.0 reads the current records once
        #[arg(long)]
        follow: bool,
        /// Print one JSON array of records
        #[arg(long)]
        json: bool,
    },
}

/// §21.19 motion selector accepted by `codex daemon segment --motion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DaemonMotionArg {
    /// Progress and spinner motion (default)
    Full,
    /// Keep only spinner-grade motion
    Minimal,
    /// No animation; static glyphs
    Reduced,
}

/// The `codex service` operations (§18.2).
#[derive(Debug, Subcommand)]
pub enum ServiceCommand {
    /// Print the shipped unit template for a manager (`--print` is accepted for symmetry)
    Unit {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Write the unit file (0600) and install/load it with the manager
    Install {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Load/enable the unit (re-installing it when the file differs)
    Load {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Start the installed unit
    Start {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Show installed, loaded, running, pid, unit and manager (status --json)
    Status {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Stop the running unit (a signal; the supervisor keeps it parked)
    Stop {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Unload/disable the unit without removing the unit file
    Unload {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Unload and remove the unit file we wrote
    Uninstall {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Restart the unit (`kickstart -k` / `systemctl restart`)
    Restart {
        #[command(flatten)]
        options: ServiceOptions,
    },
    /// Upgrade handoff (M7.0 T139): drain, adopt, verify, commit or roll back
    Upgrade {
        #[command(flatten)]
        options: ServiceOptions,
        /// Binary to upgrade to (default: the running binary)
        #[arg(long)]
        to: Option<String>,
        /// Drain budget in seconds before the running job is checkpointed (default 60)
        #[arg(long, default_value_t = 60)]
        drain_timeout: u64,
    },
}

/// Shared options of every `codex service` verb.
#[derive(Debug, Args)]
pub struct ServiceOptions {
    /// Print the exact commands and paths in order and execute nothing
    #[arg(long)]
    pub print: bool,
    /// Print one JSON object instead of text (T137 status shape)
    #[arg(long)]
    pub json: bool,
    /// Target the system scope (`/Library/LaunchDaemons`, `/etc/systemd/system`, `/etc/init.d`)
    #[arg(long)]
    pub system: bool,
    /// Target the user scope (`~/Library/LaunchAgents`, `systemctl --user`); wins over the
    /// system-first default (2-R101 §8.1)
    #[arg(long)]
    pub user: bool,
    /// Force a manager instead of detecting the host (`launchd`, `systemd`, `openrc`, `none`)
    #[arg(long, value_enum)]
    pub manager: Option<ServiceManagerArg>,
}

/// The manager selector accepted by `codex service --manager`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ServiceManagerArg {
    /// macOS launchd (LaunchAgent user scope / LaunchDaemon system scope)
    Launchd,
    /// Linux systemd (user instance or system unit)
    Systemd,
    /// Alpine/Gentoo OpenRC (system service; print-only in M7.0)
    Openrc,
    /// No service manager (foreground `codex daemon run` fallback)
    None,
}

/// Subcommands of `codex agents`.
#[derive(Debug, Subcommand)]
pub enum AgentsCommand {
    /// Create an agent TOML skeleton and 0600 token without overwriting an existing token
    Init {
        /// Agent id (also the config file stem)
        id: String,
    },
    /// List agents (ids, roots, write, confirm; never the token)
    List {
        /// Print the array of agent summaries as JSON
        #[arg(long)]
        json: bool,
    },
}

/// The CLI route selector, including `semantic` so it can return the M2 `E_VALIDATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RecallRouteArg {
    /// Classify the query by shape and route automatically
    Auto,
    /// Dictionary/nucleo fuzzy only
    Fuzzy,
    /// Tantivy BM25 lexical only
    Lexical,
    /// Semantic route (not enabled until M3)
    Semantic,
}

/// The `--mode` search mode (`auto`, `lexical`, `hybrid`, `semantic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RecallModeArg {
    /// Let the router pick from the query class
    Auto,
    /// Tantivy BM25 lexical only — exactly the lexical order
    Lexical,
    /// Lexical + dense lists fused by Reciprocal Rank Fusion (k = 60)
    Hybrid,
    /// The semantic sidecar's dense order only
    Semantic,
}

/// Subcommands of `codex switches`.
#[derive(Debug, Subcommand)]
pub enum SwitchesCommand {
    /// Derive the top-N switch tables from the captured corpus (cached in `<cache>/switches.json`)
    Derive {
        /// Maximum number of top-list binaries to derive
        #[arg(long, default_value_t = 30)]
        limit: usize,
        /// Print the derived index as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the top list, the effective set and per-binary switch counts
    List {
        /// Print the index summary as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex pkg`.
#[derive(Debug, Subcommand)]
pub enum PkgCommand {
    /// Show one catalogue record (`codex pkg catalog <mgr> <name> [--json]`)
    Catalog {
        /// Package manager: brew, nix, debian, arch or alpine
        manager: String,
        /// Package name as the manager reports it (lookup is case-folded)
        name: String,
        /// Print the record as JSON instead of the text summary
        #[arg(long)]
        json: bool,
    },
    /// Count records in a manager's catalogue
    Count {
        /// Package manager: brew, nix, debian, arch or alpine
        manager: String,
        /// Print `{manager,count,source,…}` as JSON instead of one text line
        #[arg(long)]
        json: bool,
    },
    /// Run the Nix meta sweep (`nix eval` → `<cache>/nix/meta.json`, updates `@last_run`)
    Sweep {
        /// Print the sweep report as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Parse Nix option JSON files (or `.nix` option modules) into `pkg.nix.option.*` records
    Options {
        /// Parse these `.nix` option modules instead of the nixpkgs options JSON (repeatable)
        #[arg(long = "module", value_name = "FILE")]
        module: Vec<std::path::PathBuf>,
        /// Write the parsed records into `<cache>/nix/options/<path>.json` so
        /// `pkg.nix.option.<path>.<field>` resolves
        #[arg(long)]
        ingest: bool,
        /// Print the option records as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Show Nix counter-offer for a package (if it exists in Nix)
    CounterOffer {
        /// Package name to check
        name: String,
        /// Manager the package was queried from
        #[arg(long)]
        manager: Option<String>,
        /// Print as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Refresh one manager or all five from the host indexes (`brew`, nix sweep cache, apt,
    /// pacman, apk); reads the host only here, never during queries
    Refresh {
        /// Refresh only this manager (default: all five)
        #[arg(long)]
        manager: Option<String>,
        /// Print the refresh report as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Rank catalogue candidates for an intent capability with pros/cons and explanation
    Candidates {
        /// Capability id from the recorded vocabulary (for example `dedupe.files`)
        capability: String,
        /// Restrict candidates to one manager
        #[arg(long)]
        manager: Option<String>,
        /// Maximum number of candidates after ranking
        #[arg(long)]
        limit: Option<usize>,
        /// Print the ranked candidates as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Classify text (or a catalogue record) into intent categories with evidence
    Classify {
        /// Text words to classify (joined with spaces)
        text: Vec<String>,
        /// Classify a catalogue record: `--record <manager>:<name>` (or manager name)
        #[arg(long, num_args = 1..=2, value_name = "RECORD")]
        record: Vec<String>,
        /// Print categories + evidence as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Search the store over name/summary/description/categories/tags (offline, no network)
    Search {
        /// Query text to search for
        query: String,
        /// Restrict search to one manager
        #[arg(long)]
        manager: Option<String>,
        /// Maximum number of results (default 10, max 100)
        #[arg(long)]
        limit: Option<usize>,
        /// Print the full SearchResponse as JSON instead of a table
        #[arg(long)]
        json: bool,
    },
    /// Show the default package manager for this host
    Default {
        /// Print as JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex job`.
#[derive(Debug, Subcommand)]
pub enum JobCommand {
    /// List all jobs
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run a job immediately
    Run {
        /// Job name
        name: String,
        /// Run now (bypass schedule)
        #[arg(long)]
        now: bool,
    },
    /// Show job status (@last_run, @next_run)
    Status {
        /// Job name
        name: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Enable a job
    Enable {
        /// Job name
        name: String,
    },
    /// Disable a job
    Disable {
        /// Job name
        name: String,
    },
}

/// Subcommands of `codex cron`.
#[derive(Debug, Subcommand)]
pub enum CronCommand {
    /// List scheduled jobs with next run times
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show next run time for a job
    Next {
        /// Job name
        name: String,
    },
    /// Run a job immediately
    Run {
        /// Job name
        name: String,
        /// Run now (bypass schedule)
        #[arg(long)]
        now: bool,
    },
}

/// Subcommands of `codex elevated`.
#[derive(Debug, Subcommand)]
pub enum ElevatedCommand {
    /// List allowlisted operations
    List,
    /// Check if an operation is allowed
    Check {
        /// Operation as JSON
        #[arg(long)]
        op: String,
    },
    /// Execute an allowlisted operation
    Exec {
        /// Operation as JSON
        #[arg(long)]
        op: String,
    },
    /// Add an operation to the allowlist
    Allow {
        /// Operation as JSON
        #[arg(long)]
        op: String,
        /// Description
        #[arg(long)]
        description: String,
    },
    /// Remove an operation from the allowlist
    Deny {
        /// Operation as JSON
        #[arg(long)]
        op: String,
    },
    /// Show the current elevated config
    Config,
    /// Install the `codex-elevated` helper and its sudoers rule (consent: `--yes`)
    Install {
        /// Consent to writing the helper and the sudoers rule
        #[arg(long)]
        yes: bool,
        /// Print one JSON object
        #[arg(long)]
        json: bool,
    },
    /// Report whether the helper and its rule are installed, with their modes
    Status {
        /// Print one JSON object
        #[arg(long)]
        json: bool,
    },
    /// Remove the helper and its sudoers rule (consent: `--yes`); absent → E_NOT_FOUND
    Remove {
        /// Consent to removing the helper and the sudoers rule
        #[arg(long)]
        yes: bool,
        /// Print one JSON object
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex seed`.
#[derive(Debug, Subcommand)]
pub enum SeedCommand {
    /// Check the committed seed files reproduce (`build_types.py --check`, `build_pkg_seed.py --check`)
    Check {
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Build the seed; `--check` verifies instead of rebuilding
    Build {
        /// Verify instead of rebuilding (`--check`)
        #[arg(long)]
        check: bool,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Install the recurring `seed-build` job (`@daily`) into `<config_home>/jobs.toml`
    Install {
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex contract`.
#[derive(Debug, Subcommand)]
pub enum ContractCommand {
    /// Run an envelope JSON (a file path, or `-` for stdin)
    Run {
        /// Envelope file (`-` reads stdin)
        file: String,
        /// Print the result chain as JSON
        #[arg(long)]
        json: bool,
        /// Lease key to acquire before running (repeatable; `prefix:/tmp/x`, `package:brew:jq`, …)
        #[arg(long = "lease")]
        leases: Vec<String>,
        /// Lease TTL in seconds
        #[arg(long, default_value_t = 300)]
        ttl: u64,
        /// Keep the lease after the run (the contract is still holding it)
        #[arg(long)]
        hold: bool,
    },
    /// Validate an envelope only (`mode: check`)
    Check {
        /// Envelope file (`-` reads stdin)
        file: String,
        /// Print the result chain as JSON
        #[arg(long)]
        json: bool,
    },
    /// Plan and preview an envelope (`mode: dry-run`) — no writes
    DryRun {
        /// Envelope file (`-` reads stdin)
        file: String,
        /// Print the result chain as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show the contract queue and live leases
    Status {
        /// Print the queue and leases as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net` (M9.0-A; §37.1–§37.4).
#[derive(Debug, Subcommand)]
pub enum NetCommand {
    /// Create this node's key and the network roster (this node is the founding coordinator)
    Init {
        /// The network name
        name: String,
        /// The node's display name
        #[arg(long)]
        node: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a signed single-use invite and print its short code
    Invite {
        /// The roles the invite grants (comma-separated: member,relay,coordinator)
        #[arg(long, default_value = "member")]
        roles: String,
        /// Seconds the invite stays live (0 = no expiry)
        #[arg(long, default_value_t = 3600)]
        ttl: u64,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Join a network with a short code from a peer daemon
    Join {
        /// The short code (xxxx-xxxx-xxxx)
        code: String,
        /// The peer daemon's loopback address (127.0.0.1:port)
        #[arg(long)]
        peer: String,
        /// The alias for the peer (defaults to the peer's short node id)
        #[arg(long)]
        alias: Option<String>,
        /// This node's display name
        #[arg(long)]
        name: Option<String>,
        /// Generate a fresh node key before joining (required after a removal: reauth)
        #[arg(long)]
        fresh_key: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run this node's daemon on a loopback address
    Serve {
        /// The loopback address to bind (loopback transport only)
        #[arg(long, default_value = "127.0.0.1:0")]
        addr: String,
        /// Write the bound address (or the iroh ticket) to this file
        #[arg(long)]
        port_file: Option<std::path::PathBuf>,
        /// loopback (default) or iroh (QUIC/TLS, dial-by-key, ticket address)
        #[arg(long, default_value = "loopback")]
        transport: String,
        /// iroh local-only mode: no relay, no discovery, direct 127.0.0.1 addresses only
        #[arg(long)]
        no_relay: bool,
    },
    /// Rename a remote alias (by node id or by alias)
    Alias {
        /// The node id or the current alias
        node: String,
        /// The new alias
        name: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Federation peering records (`add`, `list`, `revoke`) and peer aliases (`bind`)
    Peer {
        /// The peer subcommand
        #[command(subcommand)]
        command: NetPeerCommand,
    },
    /// Hide a remote alias locally (its grant and roster entry stay)
    Unmount {
        /// The alias
        alias: String,
    },
    /// List the remote aliases
    Remotes {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The signed capability catalog (this node's, or a peer's with an alias)
    Caps {
        /// The peer alias (defaults to this node)
        peer: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// This node's config store (the store the gate serves to peers)
    Config {
        #[command(subcommand)]
        command: NetConfigCommand,
    },
    /// Grant a peer a capability (default deny: no file, no access)
    Grant {
        /// The peer's node id
        node: String,
        /// The capability (config.read, config.write, …)
        #[arg(long)]
        capability: String,
        /// A root the capability is confined to (repeatable; empty = any path)
        #[arg(long = "root")]
        roots: Vec<String>,
        /// The local user the grant binds to
        #[arg(long, default_value = "agent")]
        user: String,
        /// The confirmation rule for paths outside the roots (outside_roots)
        #[arg(long)]
        confirm: Option<String>,
        /// Unix seconds after which the grant is dead
        #[arg(long)]
        expires: Option<u64>,
        /// models.serve: the model classes covered (repeatable; empty = any)
        #[arg(long = "class")]
        classes: Vec<String>,
        /// models.serve: how many requests may be in flight at once (0 = unlimited)
        #[arg(long)]
        max_concurrent: Option<u32>,
        /// models.serve: the prompt byte bound (0 = unlimited)
        #[arg(long)]
        ctx_max: Option<u64>,
        /// models.serve: how many requests may run in the quota window (0 = unlimited)
        #[arg(long)]
        max_requests: Option<u32>,
        /// models.serve: the quota window in seconds for --max-requests (0 = 3600)
        #[arg(long)]
        window_secs: Option<u64>,
        /// models.serve: allow prompts carrying another node's context
        #[arg(long)]
        allow_remote_context: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The hash-chained audit log (both sides carry the roster epoch)
    Audit {
        /// Print as JSON
        #[arg(long)]
        json: bool,
        /// How many trailing records
        #[arg(long, default_value_t = 20)]
        tail: usize,
    },
    /// Write a value into a peer's config store through its gate
    Set {
        /// The peer alias
        alias: String,
        /// The config path (dotted)
        path: String,
        /// The value (JSON, else a string)
        value: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Read a value from a peer's config store through its gate
    Get {
        /// The peer alias
        alias: String,
        /// The config path (dotted)
        path: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove a node from the roster (signed remove event; the node's requests are refused)
    Remove {
        /// The node id to remove
        node: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Re-authenticate a node: remove it (when still a member) and issue a fresh single-use invite
    Reauth {
        /// The node id
        node: String,
        /// Invite lifetime in seconds (0 = no expiry)
        #[arg(long, default_value_t = 0)]
        ttl: u64,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Leave the network (self-remove, signed by this node's key)
    Leave {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The network-resident home: `attach`, `status`, `detach` a workspace set (§37.9)
    #[command(hide = true)]
    Home {
        #[command(subcommand)]
        command: NetHomeCommand,
    },
    /// The mirror role (§37.6): `attach` a share as a read-only replica, `list` the mirrors held
    Mirror {
        #[command(subcommand)]
        command: MirrorCommand,
    },
    /// Roster anti-entropy with a peer daemon (exchange events both ways)
    Sync {
        /// The peer daemon's address
        addr: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// This node's identity, roster and aliases
    Status {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Dispatch a script to a peer (`local` forwards `node.<alias>.*` through the backend)
    Dispatch {
        /// The peer alias (or `local`)
        peer: String,
        /// The script
        script: String,
        /// An overlay value `key=value`
        #[arg(long = "overlay")]
        overlay: Vec<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Model serving: caps, infer (a bound remote model answers over the network)
    Model {
        #[command(subcommand)]
        command: NetModelCommand,
    },
    /// Shares: manifests, block delta, conflicts, mirrors, the per-share key
    Share {
        #[command(subcommand)]
        command: NetShareCommand,
    },
    /// Bundles: a dataset/tree that reaches a remote and runs there
    Bundle {
        #[command(subcommand)]
        command: NetBundleCommand,
    },
    /// Jobs: start, status, cancel on a peer
    Job {
        #[command(subcommand)]
        command: NetJobCommand,
    },
}

/// Subcommands of `codex net model`.
#[derive(Debug, Subcommand)]
pub enum NetModelCommand {
    /// The model catalog (this node's, or a peer's)
    Caps {
        /// The peer alias
        alias: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Inference through a bound model (`models.<slot>.default = node.<alias>.models.<slot>`)
    Infer {
        /// The prompt
        prompt: String,
        /// The model slot/name (coding, general, …)
        #[arg(long, default_value = "coding")]
        slot: String,
        /// A peer alias (overrides the binding)
        #[arg(long)]
        alias: Option<String>,
        /// The output token bound
        #[arg(long, default_value_t = 256)]
        max_tokens: u64,
        /// Opaque caller context (needs allow_remote_context)
        #[arg(long)]
        context: Option<String>,
        /// A JSON-schema gate: the answer must conform or the op fails `E_GRAMMAR`
        #[arg(long)]
        schema: Option<String>,
        /// Stream the answer as `STREAM` frames before the final value
        #[arg(long)]
        stream: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Embedding through a bound model (`MODEL_EMBED`: the real embedder when installed, else the stub)
    Embed {
        /// The input text
        input: String,
        /// The model slot/name
        #[arg(long, default_value = "embed")]
        slot: String,
        /// A peer alias (overrides the binding)
        #[arg(long)]
        alias: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Reranking through a bound model (`MODEL_RERANK`)
    Rerank {
        /// The query
        query: String,
        /// A document to score (repeatable)
        #[arg(long = "doc")]
        doc: Vec<String>,
        /// The model slot/name
        #[arg(long, default_value = "rerank")]
        slot: String,
        /// A peer alias (overrides the binding)
        #[arg(long)]
        alias: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net peer`.
#[derive(Debug, Subcommand)]
pub enum NetPeerCommand {
    /// Sign a peering record: `--grant` exposes capabilities of this network to <network-id>,
    /// `--ask` names the capabilities this network may ask of it
    Add {
        /// The other network's id
        network: String,
        /// The other network's coordinating node id
        node: String,
        /// A capability of this network exposed to that network (repeatable)
        #[arg(long = "grant")]
        grant: Vec<String>,
        /// A capability of that network this network may ask for (repeatable)
        #[arg(long = "ask")]
        ask: Vec<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the peering records
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Revoke a peering record
    Revoke {
        /// The other network's id
        network: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Bind a remote peer's node id and address to a local alias (a plain remote, not federated)
    Bind {
        /// The local alias
        #[arg(long)]
        alias: String,
        /// The peer's node id
        #[arg(long)]
        node: String,
        /// The peer's address (`127.0.0.1:port` or an iroh ticket)
        #[arg(long)]
        addr: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net share`.
#[derive(Debug, Subcommand)]
pub enum NetShareCommand {
    /// Create a share over a local directory (`--kind workspace` makes it a workspace set)
    Create {
        /// The share name
        name: String,
        /// The local root (never leaves the node)
        #[arg(long)]
        path: String,
        /// sync, upstream, downstream or read
        #[arg(long, default_value = "sync")]
        mode: String,
        /// private, shared-with or common
        #[arg(long, default_value = "private")]
        visibility: String,
        /// A member node id (repeatable)
        #[arg(long)]
        member: Vec<String>,
        /// A mirror node id (repeatable)
        #[arg(long)]
        mirror: Vec<String>,
        /// `files` or `workspace` (a workspace set — the network-resident home)
        #[arg(long, default_value = "files")]
        kind: String,
        /// A home path the workspace set covers (repeatable; workspace requires at least one)
        #[arg(long = "home-path")]
        home_path: Vec<String>,
        /// Replicas required before a workspace set may be attached (workspace default 1)
        #[arg(long)]
        require_replicas: Option<u32>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Add a member node id
    AddMember {
        /// The share name
        name: String,
        /// The member node id
        node: String,
    },
    /// Add a mirror node id
    AddMirror {
        /// The share name
        name: String,
        /// The mirror node id
        node: String,
    },
    /// List the local shares
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// One share as a graph object (`share.<name>`)
    Info {
        /// The share name
        name: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Join a share from a peer (pull the manifest and blocks)
    Join {
        /// The share name
        name: String,
        /// The peer alias
        #[arg(long)]
        from: String,
        /// The local root
        #[arg(long)]
        path: String,
        /// Join as a mirror (holds the full manifest and all blobs)
        #[arg(long)]
        mirror: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Push local changes to a peer
    Push {
        /// The share name
        name: String,
        /// The peer alias
        #[arg(long)]
        to: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Pull remote changes from a peer
    Pull {
        /// The share name
        name: String,
        /// The peer alias
        #[arg(long)]
        from: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Send one file's encrypted blocks to a node that stores blobs only
    Stash {
        /// The share name
        name: String,
        /// The file relative to the share root
        relpath: String,
        /// The peer alias
        #[arg(long)]
        to: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Fetch a raw blob from a peer (ciphertext for a confidential share)
    FetchBlob {
        /// The blob id
        blob: String,
        /// The share name whose key decrypts it
        #[arg(long)]
        share: String,
        /// The peer alias
        #[arg(long)]
        from: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net bundle`.
#[derive(Debug, Subcommand)]
pub enum NetBundleCommand {
    /// Send a directory as a bundle to a peer (and run its entry there)
    Put {
        /// The peer alias
        #[arg(long)]
        to: String,
        /// The local directory
        dir: String,
        /// The entry script
        #[arg(long, default_value = "run.sh")]
        entry: String,
        /// Run the entry on the remote after it arrives
        #[arg(long)]
        run: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Fetch a bundle from a peer
    Get {
        /// The peer alias
        #[arg(long)]
        from: String,
        /// The bundle id
        id: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net job`.
#[derive(Debug, Subcommand)]
pub enum NetJobCommand {
    /// Start a dispatch script as a job on a peer
    Start {
        /// The peer alias
        #[arg(long)]
        peer: String,
        /// The script
        script: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Poll a job
    Status {
        /// The peer alias
        #[arg(long)]
        peer: String,
        /// The job id
        job: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Cancel a job
    Cancel {
        /// The peer alias
        #[arg(long)]
        peer: String,
        /// The job id
        job: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net config`.
#[derive(Debug, Subcommand)]
pub enum NetConfigCommand {
    /// Set a config value
    Set {
        /// The dotted path
        path: String,
        /// The value (JSON, else a string)
        value: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Read a config value
    Get {
        /// The dotted path
        path: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the config store
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex provider` (§7.7, R26).
#[derive(Debug, Subcommand)]
pub enum ProviderCommand {
    /// Every operation with the tool it resolves to on this PATH
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// What one operation resolves to (preferred tool, fallback, or native) with its argv
    Which {
        /// The operation (`list`, `view`, `find`, `du`, `df`, `ps`, `ports`, `diff`, `preview.md`, `history`, `jump`)
        op: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex dev` (§12.1–§12.10).
#[derive(Debug, Subcommand)]
pub enum DevCommand {
    /// The dev tree: subdomains, toolsets, enabled subdomains, languages, tiers
    Tree {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The language rows (`dev.lang.<id>`)
    Lang {
        /// One language id (defaults to every row)
        id: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The OS development baseline (report-only by decision D328): `--plan` shows the rows
    /// (manager, argv, elevation); nothing is ever executed from here
    Baseline {
        /// Show the baseline rows (manager, argv, elevation) — the plan
        #[arg(long)]
        plan: bool,
        /// Refused: the baseline is report-only by decision D328 (never executed)
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The installed LSP servers per language (`dev.lsp`)
    Lsp {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The editors vs the agent transforms (`dev.edit`)
    Edit {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The `dev.db` default set and the first-query install
    Db {
        #[command(subcommand)]
        command: DevDbCommand,
    },
    /// A `dev.files.<type>.<file>.<field>` view over the fs node
    Files {
        /// The filetype (`md`, `json`, `toml`, `csv`)
        filetype: String,
        /// The file
        file: String,
        /// The field (`headings`, `links`, `keys`, …)
        field: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex dev db`.
#[derive(Debug, Subcommand)]
pub enum DevDbCommand {
    /// Whether the default set is installed and what it is
    Status {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run one SQL query; the first query installs the whole default set
    Query {
        /// The SQL
        sql: String,
        /// Simulate the ensure (record the argv, run nothing)
        #[arg(long)]
        simulate: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex models profiles …` — the cached tuning profiles (ORD-209 / T213).
#[derive(Subcommand, Clone, Debug)]
pub enum ProfilesCommand {
    /// List the cached tuning profiles
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show one profile: its Pareto set, fallback chain and failsafes
    Show {
        /// The profile key (`h1:…|m1:…|version`), or a prefix of it
        key: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex srv …` — the `srv` registry (ORD-204 / T208): the node capability context.
#[derive(Subcommand, Clone, Debug)]
pub enum SrvCommand {
    /// List the srv entries: name, status, endpoint and grants
    List {
        /// Print the entries as one JSON object
        #[arg(long)]
        json: bool,
    },
    /// Describe one entry: the status header and the IDL document
    Describe {
        /// The entry name (`cpu`, `models`, `jobs`, `graph`, `recall`, `audit`, `shares`)
        name: String,
        /// Print the entry record (name, endpoint, idl, grants, status) as JSON
        #[arg(long)]
        json: bool,
    },
    /// Hand a scoped, revocable, lease-bound handle of an entry to a third peer
    Share {
        /// The entry name (`cpu`, `models`, …)
        name: String,
        /// The peer alias the handle goes to
        #[arg(long)]
        to: String,
        /// The node holding the entry (peer alias)
        #[arg(long)]
        node: String,
        /// The capability handed over (default: the entry's first grant)
        #[arg(long)]
        scope: Option<String>,
        /// A root the handle is confined to (repeatable; default: the delegator's roots)
        #[arg(long = "root")]
        roots: Vec<String>,
        /// The lease of the handle, in seconds
        #[arg(long, default_value_t = 300)]
        ttl: u64,
        /// Print the delegation as JSON
        #[arg(long)]
        json: bool,
    },
    /// Revoke a handed-off handle by id (and every handle derived from it)
    Revoke {
        /// The delegation id (`d-…`)
        id: String,
        /// The node holding the entry (peer alias)
        #[arg(long)]
        node: String,
        /// Print the revocation as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the delegation chains of a node
    Grants {
        /// The node to ask (peer alias)
        #[arg(long)]
        node: String,
        /// Print the chains as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex jobs …` — the job digest, the action cache and placement (T209 / ORD-205).
#[derive(Debug, Subcommand)]
pub enum JobsCommand {
    /// Submit work: digest it, reuse a cached result, or place and run it
    Submit {
        /// The code bundle: a script file (its text is the bundle)
        script: String,
        /// An argument for the work (repeatable)
        #[arg(long = "arg")]
        args: Vec<String>,
        /// An input blob id, content-addressed (repeatable)
        #[arg(long = "input")]
        inputs: Vec<String>,
        /// A toolchain pin, key=value (repeatable)
        #[arg(long = "toolchain")]
        toolchain: Vec<String>,
        /// A placement need: model:<id> | cap:<x> | arch:<x> (repeatable)
        #[arg(long = "need")]
        needs: Vec<String>,
        /// The work is deterministic (only a deterministic result is cached)
        #[arg(long)]
        deterministic: bool,
        /// The cache reuse policy: exact | class | any (default class)
        #[arg(long, default_value = "class")]
        reuse: String,
        /// Do not read the action cache: always place and run
        #[arg(long)]
        no_cache: bool,
        /// Print the job record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show a submitted job: state, digest, needs and provenance
    Status {
        /// The job id (`j-<12 hex>`) or the digest
        id: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Print the result of a submitted job
    Result {
        /// The job id (`j-<12 hex>`) or the digest
        id: String,
        /// Print `{id, result}` as JSON
        #[arg(long)]
        json: bool,
    },
    /// Cancel a submitted job (a done job stays done)
    Cancel {
        /// The job id (`j-<12 hex>`) or the digest
        id: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// The action cache: list | clear
    Cache {
        #[command(subcommand)]
        command: JobsCacheCommand,
    },
}

/// Subcommands of `codex jobs cache`.
#[derive(Debug, Subcommand)]
pub enum JobsCacheCommand {
    /// List the cached results: digest, capability class, node, time
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Drop every cached result
    Clear {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex answers …` — the answer store (T210 / ORD-206).
#[derive(Debug, Subcommand)]
pub enum AnswersCommand {
    /// Look up an answer by its key (a use: counts toward the LFU promotion)
    Get {
        /// The key text (`model.infer:6f1c2b3a4d5e6f70@9a8b7c6d`) or `<kind>`
        key: String,
        /// The reuse policy: exact | class | any (default class)
        #[arg(long, default_value = "class")]
        reuse: String,
        /// Print the entry as JSON
        #[arg(long)]
        json: bool,
    },
    /// Pin an answer: move it to the pinned ledger (never evicted until unpinned)
    Pin {
        /// The key text
        key: String,
        /// Print the entry as JSON
        #[arg(long)]
        json: bool,
    },
    /// Unpin an answer: back to the prunable cache tier
    Unpin {
        /// The key text
        key: String,
        /// Print the entry as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the stored answers: key, state, hits, determinism, provenance
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Prune the cache tier (the pinned ledger is never pruned)
    Prune {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Share the pinned set: publish it, import a snapshot, or fetch a peer's
    Share {
        /// Fetch a mounted peer's pinned set and import it
        #[arg(long)]
        from: Option<String>,
        /// Import a snapshot file
        #[arg(long)]
        import: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Judge a capability: does binary B satisfy config C? (stored with provenance)
    Judge {
        /// The binary (a path or a name on PATH)
        binary: String,
        /// The config file (JSON: min_version, requires, forbids)
        #[arg(long)]
        config: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex models …` — the models root domain (T186; §30.13–§30.16).
#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// The adopted roster with class, variant, gates, host fit and enlistment
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Enlist a model under a profile (minimal | standard | full) — needs --yes
    Enlist {
        /// The model id (`qwen3.5-4b`)
        id: String,
        /// The variant (defaults to the roster's default variant)
        #[arg(long)]
        variant: Option<String>,
        /// The enlist profile: minimal | standard | full
        #[arg(long, default_value = "standard")]
        profile: String,
        /// The write grant (consent): without it the command refuses
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove an enlistment and every binding that targets it — needs --yes
    Unlist {
        /// The model id
        id: String,
        /// The write grant (consent)
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Bind a binding cell: default, local.default, network.default, <class>.default,
    /// <class>.<function>.default — needs --yes
    Bind {
        /// The binding cell (e.g. language.parse.default)
        cell: String,
        /// The target: <id>@<variant>, node.<alias>.models…, or none
        target: String,
        /// The write grant (consent)
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Unbind a binding cell — needs --yes
    Unbind {
        /// The binding cell
        cell: String,
        /// The write grant (consent)
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Enlisted models, bindings, effective resolutions and coverage
    Status {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Derive the tuning profile of a model and write it with its version + audit
    Tune {
        /// The model id
        id: String,
        /// Benchmark a matrix and pin a measured profile (M3.5 part 2 — GPU-bound)
        #[arg(long)]
        measure: bool,
        /// The GGUF file: the general tuner reads its header (layers, KV heads, quant, size)
        #[arg(long)]
        model_file: Option<String>,
        /// The engine binary: probed with `--version`/`--help` and measured through
        #[arg(long)]
        engine: Option<String>,
        /// The quick candidate set
        #[arg(long)]
        quick: bool,
        /// The full candidate grid (the default)
        #[arg(long)]
        full: bool,
        /// Adopt the profile: `models serve` reads it for the current host fingerprint
        #[arg(long)]
        apply: bool,
        /// Measure with a llama-bench-style binary (`-p 8 -n 0`, the `t/s` table) instead of a
        /// generating CLI (`tok/s` line)
        #[arg(long)]
        bench: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The cached tuning profiles: list them, or show one (ORD-209 / T213)
    Profiles {
        #[command(subcommand)]
        command: ProfilesCommand,
    },
    /// Explain each knob of the derived tuning profile (rule → value → reason)
    Why {
        /// The model id
        id: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Characterise a model: the `bench` probe suites (verify, compat, speed, quality, combo) →
    /// `state/models/bench/<id>.json` + a `bench` audit line; `stub` runs the pipeline with no weights
    Bench {
        /// The model id (`stub` for the deterministic stub model); omitted with --list
        id: Option<String>,
        /// One suite: verify, compat, speed, quality, combo (default: all five)
        #[arg(long)]
        suite: Option<String>,
        /// The binding combo to report: minimal, standard, full
        #[arg(long)]
        combo: Option<String>,
        /// List the characterisation records already written instead of running a bench
        #[arg(long)]
        list: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run a coding-gate task into a transcript (M3.5 part 2b): `codex models run stub --task T01`
    Run {
        /// The model id (`stub` / `stub-bad`, or a real id with --engine and --model-file)
        id: String,
        /// The task id from eval/coding/tasks.jsonl
        #[arg(long)]
        task: String,
        /// Write the transcript JSONL to this file (else print it)
        #[arg(long)]
        transcript: Option<std::path::PathBuf>,
        /// The engine binary for a real model (llama.cpp llama-cli; M3.5 part 2)
        #[arg(long)]
        engine: Option<String>,
        /// The GGUF file for a real model (with --engine)
        #[arg(long)]
        model_file: Option<std::path::PathBuf>,
        /// Print the outcome as JSON
        #[arg(long)]
        json: bool,
    },
    /// Score a model's coding-gate transcripts: the score record and the gate verdict
    Gate {
        /// The model id (`stub` / `stub-bad`, or a real id with --transcripts)
        id: String,
        /// Transcripts JSONL from a runner (required for a real model; the stub is generated)
        #[arg(long)]
        transcripts: Option<std::path::PathBuf>,
        /// Print the score record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Serve a model on the op protocol (§30.17): `codex models serve <id>@<variant> [--class <c>]`
    /// records the served target and runs this node's daemon so peers with a `models.serve` grant
    /// can call `MODEL_CAPS`/`MODEL_INFER`/`MODEL_EMBED`/`MODEL_RERANK`
    Serve {
        /// The model target `<id>@<variant>` (or `<id>` for the roster's default variant)
        target: String,
        /// The class the served model answers for (`coding`, `general`, `embed`, `rerank`)
        #[arg(long)]
        class: Option<String>,
        /// The loopback address to bind (loopback transport only)
        #[arg(long, default_value = "127.0.0.1:0")]
        addr: String,
        /// Write the bound address (or the iroh ticket) to this file
        #[arg(long)]
        port_file: Option<std::path::PathBuf>,
        /// loopback (default) or iroh
        #[arg(long, default_value = "loopback")]
        transport: String,
        /// iroh local-only mode: no relay, no discovery
        #[arg(long)]
        no_relay: bool,
        /// Print the serving record and exit without running the daemon
        #[arg(long)]
        dry_run: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The resolved models roots (weights, embedder, state): the path, where it came from, whether
    /// it exists
    Paths {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The measured MODEL_CAPS record of one model (ORD-213): value + provenance per cap
    /// (context, grammar, tool calls, structured output, throughput, memory, quant)
    Caps {
        /// Model id from the roster (e.g. qwen3.5-2b)
        id: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Relocate the models root: copy the artefacts to <dir>, verify every file by sha256, write a
    /// manifest, switch `models.dir` (and with --move prune the old root once verified)
    Relocate {
        /// The new models root (the directory the artefacts are copied to)
        dir: String,
        /// Keep the old copy (the default)
        #[arg(long, conflicts_with = "move_mode")]
        copy: bool,
        /// Prune the old root once the copy verifies (needs --yes)
        #[arg(long = "move")]
        move_mode: bool,
        /// The write grant (consent) for `--move` (pruning the old root)
        #[arg(long)]
        yes: bool,
        /// If the target is not a readable directory after the copy, keep the default root instead
        #[arg(long)]
        fallback: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Verify the configured models root against its manifest (missing and changed files)
    Verify {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove a stale copy of the models in the default root when the configured root verifies -
    /// needs --yes
    Prune {
        /// The write grant (consent)
        #[arg(long)]
        yes: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Refetch a missing model into the configured root from a source root (default: the default
    /// root) - the fallback after a move
    Fetch {
        /// The model id or artefact name (`qwen3.5-2b`, `bge-small-en-v1.5`, a file name)
        id: String,
        /// The source root to copy from (default: the default models root)
        #[arg(long)]
        from: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex container` (§12.7).
#[derive(Debug, Subcommand)]
pub enum ContainerCommand {
    /// List the containers (`container.<runtime>.ps`)
    Ps {
        /// The runtime (docker or podman; defaults to the host's)
        runtime: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the images
    Images {
        /// The runtime
        runtime: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The runtime version
    Version {
        /// The runtime
        runtime: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The recorded limits (a read; partial)
    Limits {
        /// The runtime
        runtime: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run a container (a write: refused by the write gate without a grant)
    Run {
        /// The image
        image: String,
        /// The runtime
        runtime: Option<String>,
    },
}

/// Subcommands of `codex toolchain` (§11.1–§11.6).
#[derive(Debug, Subcommand)]
pub enum ToolchainCommand {
    /// List the current id, the host id and the recorded events
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show a toolchain: layers, packages, tools, capabilities, extensions, lock
    Show {
        /// The toolchain id (defaults to the current id, else the host id)
        id: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Make a toolchain id current (recorded as an event, never recomputed)
    Use {
        /// The toolchain id (`darwin-arm64-brew+nix`)
        id: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Extension families: list, enable, disable
    Ext {
        #[command(subcommand)]
        command: ExtCommand,
    },
    /// Write the lock: the resolved versions for the current id
    Lock {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// List (and with --apply remove) exactly what this program installed
    Gc {
        /// Apply the plan
        #[arg(long)]
        apply: bool,
        /// Request removal of one tool by name (repeatable)
        #[arg(long = "remove")]
        remove: Vec<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Ground one tool into a `tool.<bin>` card
    Ground {
        /// The binary name
        bin: String,
        /// Read the probe from `<bin>.version|help|man` files in this directory
        #[arg(long)]
        fixture_dir: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the grounded tool cards
    Cards {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex toolchain ext`.
#[derive(Debug, Subcommand)]
pub enum ExtCommand {
    /// List the extension families
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Enable a family: run its ensure steps, ground the tools, record the new id
    Enable {
        /// The family name (`data`, `media`, …)
        family: String,
        /// Read the probe from fixture files in this directory
        #[arg(long)]
        fixture_dir: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Disable a family (does not uninstall; gc is explicit)
    Disable {
        /// The family name
        family: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex intent` (§15.1–§15.9).
#[derive(Debug, Subcommand)]
pub enum IntentCommand {
    /// Compile a sentence to a plan and print its dry-run
    Plan {
        /// The sentence
        text: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run a sentence (plan first) or a stored intent id
    Run {
        /// The sentence or the intent id
        target: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
        /// The write grant: execute an on-demand runner step (nix run, uvx, npx)
        #[arg(long)]
        yes: bool,
        /// Plan only: show the steps, spawn nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Re-evaluate the postconditions of an intent
    Verify {
        /// The intent id
        id: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Print the report of an intent
    Report {
        /// The intent id
        id: String,
        /// Print the report as JSON
        #[arg(long)]
        json: bool,
    },
    /// Undo the executed steps of an intent (the reverse of the DAG)
    Undo {
        /// The intent id
        id: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the stored intents
    List {
        /// Print the list as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex slot`.
#[derive(Debug, Subcommand)]
pub enum SlotCommand {
    /// Resolve a slot: candidates with a counter and provenance, or unresolved with reasons
    Resolve {
        /// Slot kind (`path`, `path<dir>`, `number`, `tool`, …)
        kind: String,
        /// The query text
        query: String,
        /// The slot effect: `read` (default) or `write`
        #[arg(long, default_value = "read")]
        effect: String,
        /// Build the candidate index from an fs directory listing
        #[arg(long)]
        dir: Option<String>,
        /// Explicit candidates (`value` or `value>context`, comma-separated)
        #[arg(long)]
        index: Option<String>,
        /// Provenance of the `--index` candidates: observed (default) or inferred
        #[arg(long, default_value = "observed")]
        provenance: String,
        /// Print the resolution as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex index`.
#[derive(Debug, Subcommand)]
pub enum IndexCommand {
    /// Rebuild the lexical index over host config/fn/env/bin nodes
    Rebuild {
        /// Print the index stats as JSON instead of the summary text
        #[arg(long)]
        json: bool,
    },
    /// Show the index metadata (`meta.json`)
    Status {
        /// Print the index metadata as JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Build the dense semantic sidecar (vectors.bin + vectors.meta.json) under a contract namespace
    SemanticBuild {
        /// The unit corpus: cards, programs or all
        #[arg(long, default_value = "all")]
        units: String,
        /// Print one JSON object instead of the summary
        #[arg(long)]
        json: bool,
        /// Use the hermetic hash embedder (TinyEmbedder) instead of the ONNX model
        #[arg(long)]
        tiny: bool,
        /// Encode at most N units (after the canonical sort)
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Show the active semantic namespace: contract, counts, gate status, previous
    SemanticStatus {
        /// Print the status as JSON instead of text
        #[arg(long)]
        json: bool,
        /// Compare the contract with the hermetic hash embedder instead of the ONNX model
        #[arg(long)]
        tiny: bool,
    },
    /// Point refs/semantic back at the previous semantic namespace (N-1 is kept)
    SemanticRollback {
        /// Print the outcome as JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex fn`.
#[derive(Debug, Subcommand)]
pub enum FnCommand {
    /// List mounted functions from `<config_home>/fn/**/*.codex`
    List {
        /// Print the array of FnNode records as JSON instead of a table
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex config` (the section palette).
#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Show effective values (defaults omitted unless --all; each value names its source)
    Get {
        /// section[.key] (or agents.<id>.<key>)
        path: Option<String>,
        /// Stable schema-tagged JSON
        #[arg(long)]
        json: bool,
        /// Include defaults
        #[arg(long)]
        all: bool,
    },
    /// Validate and write one value into its owning file
    Set {
        /// section.key (or agents.<id>.<key>)
        key: String,
        /// The value (typed: string, int, true/false, enum member, JSON array)
        value: String,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Flat list of effective values with their source
    List {
        /// Print JSON
        #[arg(long)]
        json: bool,
        /// Include defaults
        #[arg(long)]
        all: bool,
    },
    /// Defaults with descriptions
    Defaults {
        /// One section
        section: Option<String>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Open the owning file of a section in $EDITOR
    Edit {
        /// One section
        section: Option<String>,
    },
    /// Delete the override so the default applies
    Reset {
        /// section.key (or agents.<id>.<key>)
        key: String,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// The JSON schema of a section (types, defaults, enums)
    Schema {
        /// One section
        section: Option<String>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex secret` (the `.codex/.secrets` vault).
#[derive(Debug, Subcommand)]
pub enum SecretCommand {
    /// Create the vault: password (twice) + the 12 recovery words, shown once
    Init {
        /// Print JSON (includes the recovery words)
        #[arg(long)]
        json: bool,
    },
    /// Store or replace a secret
    Set {
        /// The secret name ([A-Z0-9_]+)
        key: String,
        /// The value (prompted without echo when omitted)
        value: Option<String>,
        /// A kind tag (token, private-key, cert, join-token, lease, …)
        #[arg(long)]
        kind: Option<String>,
        /// A one-line note
        #[arg(long)]
        note: Option<String>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Reveal one secret (deliberate: asks for the password unless --via-daemon)
    Get {
        /// The secret name
        key: String,
        /// Print JSON with metadata
        #[arg(long)]
        json: bool,
        /// Read from the unlocked daemon instead of asking for the password
        #[arg(long)]
        via_daemon: bool,
    },
    /// List names and metadata (values redacted; --reveal asks for the password)
    List {
        /// Print JSON
        #[arg(long)]
        json: bool,
        /// Show the values
        #[arg(long)]
        reveal: bool,
        /// Reveal through the unlocked daemon
        #[arg(long)]
        via_daemon: bool,
    },
    /// Delete a secret
    Rm {
        /// The secret name
        key: String,
    },
    /// Reset the password with the 12 recovery words
    Recover {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Re-wrap the DEK under a new password (recovery and auto-unlock wraps untouched)
    RotatePassword {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Verify the password and optionally store the auto-unlock key in the credential store
    Unlock {
        /// Store the auto-unlock key so the daemon starts unlocked
        #[arg(long)]
        remember: bool,
    },
    /// Delete the auto-unlock key (credential-store item and vault wrap)
    Forget {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Export the vault (age, sops, json)
    Export {
        /// age, sops or json (plaintext: warned)
        #[arg(long)]
        format: String,
        /// The output file
        #[arg(long)]
        output: std::path::PathBuf,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Import an exported vault
    Import {
        /// age, sops or json
        #[arg(long)]
        format: String,
        /// The input file
        file: std::path::PathBuf,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net home` (the old spelling of `codex home`).
#[derive(Debug, Subcommand)]
pub enum NetHomeCommand {
    /// Attach a workspace set: restore its paths under $HOME, every file hash-verified
    Attach {
        /// The workspace set (share) name
        set: String,
        /// The peer alias (or node id) to read the set from
        #[arg(long)]
        from: String,
        /// Restrict to these home paths (repeatable; default: every path in the set)
        #[arg(long = "path")]
        path: Vec<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex home` — the network-resident home (§37.9): the workspace-set mount view.
#[derive(Debug, Subcommand)]
pub enum HomeCommand {
    /// Attach a workspace set: restore its paths under $HOME (BLAKE3-verified), then mount the
    /// set through this host's driver (FSKit → FUSE-T on macOS, fuse3 on Linux)
    Attach {
        /// The workspace set (share) name
        set: String,
        /// The peer alias (or node id) to read the set from
        #[arg(long)]
        from: String,
        /// Restrict to these home paths (repeatable; default: every path in the set)
        #[arg(long = "path")]
        path: Vec<String>,
        /// Skip the mount view (restore and record only)
        #[arg(long)]
        no_mount: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Every attached set: paths, mount state, replicas (a set with fewer replicas than
    /// `require_replicas` is a policy violation, reported not hidden)
    Status {
        /// One set (omit for every attached set)
        set: Option<String>,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Detach a set: unmount it and drop the attachment record (the restored files stay)
    Detach {
        /// The workspace set (share) name
        set: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Print the codex home root (`~/.codex`, or `CODEX_HOME`): one root for every kind of state
    Path {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Per-subtree usage of the codex home
    Size {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove the rebuildable trees: cache/, logs/, and with --deep index/ (never models/)
    Prune {
        /// Also remove index/ (the search index — rebuildable)
        #[arg(long)]
        deep: bool,
        /// Show what would be removed, remove nothing
        #[arg(long)]
        dry_run: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// Copy the legacy XDG trees into the codex home and verify (the old tree stays unless --prune)
    Migrate {
        /// Remove the legacy trees after every file verified
        #[arg(long)]
        prune: bool,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `codex net mirror`.
#[derive(Debug, Subcommand)]
pub enum MirrorCommand {
    /// Attach a share as a mirror: hold the manifest and every block, serve them read-only
    Attach {
        /// The share name
        name: String,
        /// The peer alias to read the share from
        #[arg(long)]
        from: String,
        /// The local root the replica is materialised in
        #[arg(long)]
        path: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
    /// The shares this node holds as a mirror
    List {
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}

/// `codex cpu …` — a remote session on a peer (T211 / ORD-207).
#[derive(Debug, Subcommand)]
pub enum CpuCommand {
    /// List the sessions of a node
    List {
        /// The peer alias
        node: String,
        /// Print as JSON
        #[arg(long)]
        json: bool,
    },
}
