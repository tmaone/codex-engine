//! The help registry, the pages and the colour (T175; ORD-171).
//!
//! Every root entry is a **domain** (`graph`, `act`, `machine`, `config`, `net`, `daemon`, `trust`)
//! or a **surface** (`tui`, `eval`, `script`, `session`, `mcp`). The registry below is the single
//! source of the designed help: the root page, the domain pages, `codex help all` and the leaf
//! footers. `main.rs` translates a registry path to the flat clap command (`Cmd::old`) that runs
//! it; old top-level names stay callable because they are clap commands themselves.
//!
//! Colour: accent `#b3a6ff` (truecolor, nearest 256 `147` without `COLORTERM`) for domain names
//! and short aliases; command names bold + `#e9eef4`; captions, taglines, notes, config keys and
//! env names gray `#8b97a5`; nothing else coloured. `NO_COLOR` (any value) or stdout not a TTY
//! means plain text with no ESC bytes at all.

use std::io::IsTerminal;

use clap::CommandFactory;

use crate::cli::Cli;

/// One registry entry: a new path, the flat clap command that runs it, and its help data.
pub(crate) struct Cmd {
    /// The new path, space separated (`graph get`, `machine packages search`).
    pub(crate) path: &'static str,
    /// The existing flat clap path that runs it (`get`, `pkg search`).
    pub(crate) old: &'static str,
    /// The argument column shown in the help (`<path> [@facet …]`).
    pub(crate) args: &'static str,
    /// One sentence: verb-first, sentence case, no trailing period.
    pub(crate) about: &'static str,
    /// The captioned section this entry belongs to on its domain page.
    pub(crate) caption: &'static str,
    /// Hidden from the domain page; listed only in `codex help all`.
    pub(crate) hidden: bool,
    /// Shown on its domain page.
    pub(crate) on_page: bool,
    /// The `Reference:` footer.
    pub(crate) reference: &'static str,
}

/// A root surface: its names (`i, tui`), the clap command, its argument column and one-liner.
pub(crate) struct Surface {
    pub(crate) names: &'static str,
    pub(crate) canonical: &'static str,
    pub(crate) args: &'static str,
    pub(crate) about: &'static str,
    pub(crate) default: bool,
}

/// A root domain: name, tagline, the verb column on the root page, its reference footer, its
/// examples and an optional CONFIGURATION block (name, value, note).
pub(crate) struct Domain {
    pub(crate) name: &'static str,
    pub(crate) tagline: &'static str,
    pub(crate) verbs: &'static str,
    pub(crate) reference: &'static str,
    pub(crate) examples: &'static [&'static str],
    pub(crate) config: &'static [(&'static str, &'static str, &'static str)],
}

/// A shared option that may carry a config key or an environment name (leaf CONFIGURATION).
pub(crate) struct SharedFlag {
    pub(crate) flag: &'static str,
    pub(crate) line: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ColorMode {
    Auto,
    Always,
    Never,
}

pub(crate) const CMDS: &[Cmd] = &[
    Cmd {
        path: "graph get",
        old: "get",
        args: "<path> [@facet …]",
        about: "Resolve a cell and print its value, or the facets you asked for",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph tree",
        old: "tree",
        args: "<path> [--depth n]",
        about: "List the children of a cell",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph plan",
        old: "plan",
        args: "\"<sentence>\"",
        about: "Resolve a sentence into a chain skeleton with typed slots",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph type",
        old: "type",
        args: "<spec>",
        about: "Look up a file type by extension, MIME type or path",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph fn",
        old: "fn",
        args: "<list>",
        about: "List the functions mounted under the config home",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph fn list",
        old: "fn list",
        args: "",
        about: "List mounted functions from <config_home>/fn/**/*.codex",
        caption: "FN",
        hidden: false,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph context",
        old: "context",
        args: "",
        about: "Print the session context: cwd, loc, prev, stack, aliases, history",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph recall",
        old: "recall",
        args: "<query> [--mode …]",
        about: "Search the discovery index — lexical, hybrid or dense",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph index",
        old: "index",
        args: "rebuild | status",
        about: "Build, or inspect, the discovery index",
        caption: "READ",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph index rebuild",
        old: "index rebuild",
        args: "",
        about: "Rebuild the lexical index over config, fn, env and bin nodes",
        caption: "INDEX",
        hidden: false,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph index status",
        old: "index status",
        args: "",
        about: "Show the index metadata (meta.json)",
        caption: "INDEX",
        hidden: false,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph index semantic-build",
        old: "index semantic-build",
        args: "[--units …] [--json]",
        about: "Build the dense semantic sidecar under a namespace",
        caption: "SEMANTIC",
        hidden: false,
        on_page: true,
        reference: "§25.4 index layout · §25.5 the vector store · §30.2 the embedder contract",
    },
    Cmd {
        path: "graph index semantic-status",
        old: "index semantic-status",
        args: "[--json]",
        about: "Show the active semantic namespace, counts and gate",
        caption: "SEMANTIC",
        hidden: false,
        on_page: true,
        reference: "§25.4 index layout · §25.5 the vector store",
    },
    Cmd {
        path: "graph index semantic-rollback",
        old: "index semantic-rollback",
        args: "",
        about: "Point refs/semantic back at the previous namespace",
        caption: "SEMANTIC",
        hidden: false,
        on_page: true,
        reference: "§25.4 index layout · §25.5 the vector store",
    },
    Cmd {
        path: "graph set",
        old: "set",
        args: "<path> = <value>",
        about: "Set a cell in a config file (through the write gate)",
        caption: "CHANGE",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph rollback",
        old: "rollback",
        args: "<path> [-n k]",
        about: "Roll a cell back to a previous value, or a file to a snapshot",
        caption: "CHANGE",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph cd",
        old: "cd",
        args: "<loc>",
        about: "Move the session location (fs paths also set cwd)",
        caption: "CURSOR",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph pushd",
        old: "pushd",
        args: "<loc>",
        about: "Push the current location and move",
        caption: "CURSOR",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph popd",
        old: "popd",
        args: "",
        about: "Return to the previous location on the stack",
        caption: "CURSOR",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph import",
        old: "import",
        args: "<alias> <path>",
        about: "Bind a session alias to a cell path and record the import",
        caption: "CURSOR",
        hidden: false,
        on_page: true,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph embed",
        old: "embed",
        args: "<text>…",
        about: "Embed text with the model runtime (probe, CPU only)",
        caption: "TOOLING",
        hidden: true,
        on_page: false,
        reference: "§30 models",
    },
    Cmd {
        path: "graph seed",
        old: "seed",
        args: "<check | build | install>",
        about: "Seed build reproducibility",
        caption: "TOOLING",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph seed check",
        old: "seed check",
        args: "",
        about: "Check the committed seed files reproduce",
        caption: "SEED",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph seed build",
        old: "seed build",
        args: "",
        about: "Build the seed; --check verifies instead of rebuilding",
        caption: "SEED",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph seed install",
        old: "seed install",
        args: "",
        about: "Install the recurring seed-build job into jobs.toml",
        caption: "SEED",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph switches",
        old: "switches",
        args: "<derive | list>",
        about: "The @switches tables from the captured corpus",
        caption: "TOOLING",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph switches derive",
        old: "switches derive",
        args: "",
        about: "Derive the top switch tables from the captured corpus",
        caption: "SWITCHES",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "graph switches list",
        old: "switches list",
        args: "",
        about: "List the top list, the effective set and per-binary counts",
        caption: "SWITCHES",
        hidden: true,
        on_page: false,
        reference: "§7–§10 cells and domains · §19.6 audit",
    },
    Cmd {
        path: "act",
        old: "intent",
        args: "<verb>",
        about: "A sentence into a checked plan and its execution",
        caption: "PLAN",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act plan",
        old: "intent plan",
        args: "\"<sentence>\"",
        about: "Compile a sentence to a plan and print its dry-run",
        caption: "PLAN",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act list",
        old: "intent list",
        args: "",
        about: "List the stored intents",
        caption: "PLAN",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act slot",
        old: "slot",
        args: "<resolve>",
        about: "Slot resolution with candidates, counters and provenance",
        caption: "PLAN",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act slot resolve",
        old: "slot resolve",
        args: "<slot> <query>",
        about: "Resolve a slot: candidates with a counter and provenance",
        caption: "SLOT",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act run",
        old: "intent run",
        args: "<sentence|id> [--yes]",
        about: "Run a sentence (plan first) or a stored intent id",
        caption: "ACT",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act verify",
        old: "intent verify",
        args: "<id>",
        about: "Re-evaluate the postconditions of an intent",
        caption: "ACT",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act report",
        old: "intent report",
        args: "<id>",
        about: "Print the report of an intent",
        caption: "ACT",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act undo",
        old: "intent undo",
        args: "<id>",
        about: "Undo the executed steps of an intent (reverse DAG)",
        caption: "ACT",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act contract",
        old: "contract",
        args: "<run | check | …>",
        about: "Execution contracts: run, check, dry-run an envelope",
        caption: "ENVELOPES",
        hidden: false,
        on_page: true,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act contract run",
        old: "contract run",
        args: "<envelope.json | ->",
        about: "Run an envelope JSON (a file path, or - for stdin)",
        caption: "CONTRACT",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act contract check",
        old: "contract check",
        args: "<envelope.json | ->",
        about: "Validate an envelope only",
        caption: "CONTRACT",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act contract dry-run",
        old: "contract dry-run",
        args: "<envelope.json | ->",
        about: "Plan and preview an envelope — no writes",
        caption: "CONTRACT",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "act contract status",
        old: "contract status",
        args: "",
        about: "Show the contract queue and live leases",
        caption: "CONTRACT",
        hidden: false,
        on_page: false,
        reference: "§14–§16 plans, intent, contracts",
    },
    Cmd {
        path: "machine packages",
        old: "pkg",
        args: "<verb>",
        about: "Package catalogues: records, search, refresh",
        caption: "PACKAGES",
        hidden: false,
        on_page: false,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages catalog",
        old: "pkg catalog",
        args: "<mgr> <name>",
        about: "Show one catalogue record",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages count",
        old: "pkg count",
        args: "<mgr>",
        about: "Count records in a manager's catalogue",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages sweep",
        old: "pkg sweep",
        args: "",
        about: "Run the Nix meta sweep into the cache",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages options",
        old: "pkg options",
        args: "<file>…",
        about: "Parse Nix option JSON into option records",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages counter-offer",
        old: "pkg counter-offer",
        args: "<name>",
        about: "Show the Nix counter-offer for a package",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages refresh",
        old: "pkg refresh",
        args: "[<mgr>]",
        about: "Refresh one manager's catalogue, or all five",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages candidates",
        old: "pkg candidates",
        args: "<intent>",
        about: "Rank catalogue candidates for a capability",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages classify",
        old: "pkg classify",
        args: "<text>",
        about: "Classify text or a record into intent categories",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages search",
        old: "pkg search",
        args: "<query>",
        about: "Search the catalogue store over name, summary, tags",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine packages default",
        old: "pkg default",
        args: "",
        about: "Show the default package manager for this host",
        caption: "PACKAGES",
        hidden: false,
        on_page: true,
        reference: "§13 packages",
    },
    Cmd {
        path: "machine tools",
        old: "toolchain",
        args: "<verb>",
        about: "The toolchain: layers, grounding, extension families",
        caption: "TOOLS",
        hidden: false,
        on_page: false,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools list",
        old: "toolchain list",
        args: "",
        about: "List the current id, the host id and the recorded events",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools show",
        old: "toolchain show",
        args: "[<id>]",
        about: "Show a toolchain: layers, packages, tools, extensions, lock",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools use",
        old: "toolchain use",
        args: "<id>",
        about: "Make a toolchain id current (recorded, never recomputed)",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools ext",
        old: "toolchain ext",
        args: "<list | enable | disable>",
        about: "Extension families: list, enable, disable",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools lock",
        old: "toolchain lock",
        args: "",
        about: "Write the lock: the resolved versions for the current id",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools gc",
        old: "toolchain gc",
        args: "[--apply]",
        about: "List (with --apply, remove) what this program installed",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools ground",
        old: "toolchain ground",
        args: "<bin>",
        about: "Ground one tool into a tool.<bin> card",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools cards",
        old: "toolchain cards",
        args: "",
        about: "The grounded tool cards",
        caption: "TOOLS",
        hidden: false,
        on_page: true,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools ext list",
        old: "toolchain ext list",
        args: "",
        about: "List the extension families",
        caption: "EXT",
        hidden: false,
        on_page: false,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools ext enable",
        old: "toolchain ext enable",
        args: "",
        about: "Enable a family: run its ensure steps and ground it",
        caption: "EXT",
        hidden: false,
        on_page: false,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine tools ext disable",
        old: "toolchain ext disable",
        args: "",
        about: "Disable a family (it does not uninstall)",
        caption: "EXT",
        hidden: false,
        on_page: false,
        reference: "§11 toolchains",
    },
    Cmd {
        path: "machine devenv",
        old: "dev",
        args: "<verb>",
        about: "The dev domain: tree, languages, LSP, editors, db, files",
        caption: "DEVENV",
        hidden: false,
        on_page: false,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv tree",
        old: "dev tree",
        args: "",
        about: "The dev tree: subdomains, toolsets, languages, tiers",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv lang",
        old: "dev lang",
        args: "",
        about: "The language rows (dev.lang.<id>)",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv lsp",
        old: "dev lsp",
        args: "",
        about: "The installed LSP servers per language",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv edit",
        old: "dev edit",
        args: "",
        about: "The editors vs the agent transforms",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv db",
        old: "dev db",
        args: "<status | query>",
        about: "The dev.db default set and the first-query install",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv files",
        old: "dev files",
        args: "<path>",
        about: "A dev.files.<type>.<file>.<field> view over the fs node",
        caption: "DEVENV",
        hidden: false,
        on_page: true,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv db status",
        old: "dev db status",
        args: "",
        about: "Whether the default set is installed and what it is",
        caption: "DB",
        hidden: false,
        on_page: false,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine devenv db query",
        old: "dev db query",
        args: "",
        about: "Run one SQL query; the first query installs the default set",
        caption: "DB",
        hidden: false,
        on_page: false,
        reference: "§12 dev",
    },
    Cmd {
        path: "machine containers",
        old: "container",
        args: "<verb>",
        about: "The container root domain: ps, images, limits, run",
        caption: "CONTAINERS",
        hidden: false,
        on_page: false,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine containers ps",
        old: "container ps",
        args: "",
        about: "List the containers (container.<runtime>.ps)",
        caption: "CONTAINERS",
        hidden: false,
        on_page: true,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine containers images",
        old: "container images",
        args: "",
        about: "List the images",
        caption: "CONTAINERS",
        hidden: false,
        on_page: true,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine containers version",
        old: "container version",
        args: "",
        about: "The runtime version",
        caption: "CONTAINERS",
        hidden: false,
        on_page: true,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine containers limits",
        old: "container limits",
        args: "",
        about: "The recorded limits (a read; partial)",
        caption: "CONTAINERS",
        hidden: false,
        on_page: true,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine containers run",
        old: "container run",
        args: "<image>",
        about: "Run a container (refused without a write grant)",
        caption: "CONTAINERS",
        hidden: false,
        on_page: true,
        reference: "§12.7 containers",
    },
    Cmd {
        path: "machine providers",
        old: "provider",
        args: "<verb>",
        about: "The provider table: operations mapped to modern utilities",
        caption: "PROVIDERS",
        hidden: false,
        on_page: false,
        reference: "§7.7 providers",
    },
    Cmd {
        path: "machine providers list",
        old: "provider list",
        args: "",
        about: "Every operation with the tool it resolves to on this PATH",
        caption: "PROVIDERS",
        hidden: false,
        on_page: true,
        reference: "§7.7 providers",
    },
    Cmd {
        path: "machine providers which",
        old: "provider which",
        args: "<operation>",
        about: "What one operation resolves to, with its argv",
        caption: "PROVIDERS",
        hidden: false,
        on_page: true,
        reference: "§7.7 providers",
    },
    Cmd {
        path: "config",
        old: "config",
        args: "<verb>",
        about: "The configuration palette: values, defaults, sources",
        caption: "PALETTE",
        hidden: false,
        on_page: false,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config get",
        old: "config get",
        args: "<key>",
        about: "Show effective values (defaults omitted unless --all)",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config set",
        old: "config set",
        args: "<key> <value>",
        about: "Validate and write one value into its owning file",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config list",
        old: "config list",
        args: "",
        about: "Flat list of effective values with their source",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config defaults",
        old: "config defaults",
        args: "",
        about: "Defaults with descriptions",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config edit",
        old: "config edit",
        args: "<section>",
        about: "Open the owning file of a section in $EDITOR",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config reset",
        old: "config reset",
        args: "<key>",
        about: "Delete the override so the default applies",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config schema",
        old: "config schema",
        args: "<section>",
        about: "The JSON schema of a section (types, defaults, enums)",
        caption: "PALETTE",
        hidden: false,
        on_page: true,
        reference: "§17 configuration · §10 planes",
    },
    Cmd {
        path: "config env",
        old: "env",
        args: "[set <name> <value>]",
        about: "Configuration planes, env chains and discovery cards",
        caption: "PLANES",
        hidden: false,
        on_page: true,
        reference: "§10 planes",
    },
    Cmd {
        path: "config env set",
        old: "env set",
        args: "<name> <value>",
        about: "Set an env value in a plane",
        caption: "PLANES",
        hidden: false,
        on_page: true,
        reference: "§10 planes",
    },
    Cmd {
        path: "config env unset",
        old: "env unset",
        args: "<NAME>",
        about: "Remove an env variable from a shell rc or env file",
        caption: "CONFIG",
        hidden: false,
        on_page: true,
        reference: "§10.3 env cells · §24 the write gate",
    },
    Cmd {
        path: "config theme",
        old: "theme",
        args: "<list | check>",
        about: "The 25 themes, and the contrast check",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.8 themes",
    },
    Cmd {
        path: "config theme list",
        old: "theme list",
        args: "",
        about: "List the built-in themes",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.8 themes",
    },
    Cmd {
        path: "config theme check",
        old: "theme check",
        args: "[<name>]",
        about: "Run the WCAG AA/3:1 lint over every theme",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.8 themes",
    },
    Cmd {
        path: "config fonts",
        old: "fonts",
        args: "<list | install>",
        about: "The curated font set and fonts install",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.18.1 fonts",
    },
    Cmd {
        path: "config fonts list",
        old: "fonts list",
        args: "",
        about: "List the curated families with licences",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.18.1 fonts",
    },
    Cmd {
        path: "config fonts install",
        old: "fonts install",
        args: "[<family>]",
        about: "Offer the font install (nothing is copied without --yes)",
        caption: "APPEARANCE",
        hidden: false,
        on_page: true,
        reference: "§21.18.1 fonts",
    },
    Cmd {
        path: "net",
        old: "net",
        args: "<verb>",
        about: "The network: nodes, peering, grants, shares, mounts",
        caption: "IDENTITY",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net init",
        old: "net init",
        args: "",
        about: "Create this node's key and the roster (founding coordinator)",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net invite",
        old: "net invite",
        args: "",
        about: "Create a signed single-use invite and print its short code",
        caption: "JOIN & SERVE",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net join",
        old: "net join",
        args: "<code>",
        about: "Join a network with a short code from a peer daemon",
        caption: "JOIN & SERVE",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net serve",
        old: "net serve",
        args: "",
        about: "Run this node's daemon on a loopback address",
        caption: "JOIN & SERVE",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net alias",
        old: "net alias",
        args: "<id> <new>",
        about: "Rename a remote alias (by node id or by alias)",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net peer",
        old: "net peer",
        args: "<add | list | revoke | bind>",
        about: "Peering records, and binding a peer's alias",
        caption: "JOIN & SERVE",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net remotes",
        old: "net remotes",
        args: "",
        about: "List the remote aliases",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net caps",
        old: "net caps",
        args: "[<alias>]",
        about: "The signed capability catalog (this node's, or a peer's)",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net config",
        old: "net config",
        args: "<set | get | list>",
        about: "This node's config store (the store served to peers)",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net grant",
        old: "net grant",
        args: "<alias> <cap>",
        about: "Give a peer a capability",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net audit",
        old: "net audit",
        args: "[--since]",
        about: "The hash-chained audit log (both sides carry the roster epoch)",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net set",
        old: "net set",
        args: "<alias> <key> <value>",
        about: "Write a value into a peer's config store through its gate",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net get",
        old: "net get",
        args: "<alias> <key>",
        about: "Read a value from a peer's config store through its gate",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net remove",
        old: "net remove",
        args: "<id>",
        about: "Remove a node from the roster (signed remove event)",
        caption: "GRANTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net reauth",
        old: "net reauth",
        args: "<id>",
        about: "Re-authenticate a node: remove it and issue a fresh invite",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net leave",
        old: "net leave",
        args: "",
        about: "Leave the network (a self-remove signed by this node)",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net home",
        old: "net home",
        args: "<attach>",
        about: "The network-resident home: attach a workspace set",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net sync",
        old: "net sync",
        args: "<alias>",
        about: "Roster anti-entropy with a peer daemon",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net status",
        old: "net status",
        args: "",
        about: "This node's identity, roster and aliases",
        caption: "IDENTITY",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net model",
        old: "net model",
        args: "<caps | infer>",
        about: "Model serving: caps, infer",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net share",
        old: "net share",
        args: "<create | list | …>",
        about: "Shares: manifests, blocks, conflicts, mirrors, keys",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net bundle",
        old: "net bundle",
        args: "<put | get>",
        about: "Bundles: a dataset or tree that reaches a remote and runs there",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net job",
        old: "net job",
        args: "<start | status | cancel>",
        about: "Jobs: start, status, cancel on a peer",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net mount",
        old: "mount",
        args: "<alias>[:<prefix>] [--mountpoint <dir>]",
        about: "Mount a remote share (FUSE-T / FSKit)",
        caption: "MOUNTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net unmount",
        old: "net unmount",
        args: "<mountpoint | alias>",
        about: "Unmount a codex mount (by mountpoint or alias)",
        caption: "MOUNTS",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net dispatch",
        old: "dispatch",
        args: "<alias> <script>",
        about: "Dispatch a script to a network node",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37 network",
    },
    Cmd {
        path: "net peer add",
        old: "net peer add",
        args: "",
        about: "Sign a peering record",
        caption: "PEER",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net peer list",
        old: "net peer list",
        args: "",
        about: "List the peering records",
        caption: "PEER",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net peer revoke",
        old: "net peer revoke",
        args: "",
        about: "Revoke a peering record",
        caption: "PEER",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net peer bind",
        old: "net peer bind",
        args: "",
        about: "Bind a peer's node id and address to a local alias",
        caption: "PEER",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net config set",
        old: "net config set",
        args: "<key> <value>",
        about: "Set a config value",
        caption: "CONFIG",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net config get",
        old: "net config get",
        args: "<key>",
        about: "Read a config value",
        caption: "CONFIG",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net config list",
        old: "net config list",
        args: "",
        about: "List the config store",
        caption: "CONFIG",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net home attach",
        old: "net home attach",
        args: "",
        about: "Attach a workspace set: restore its paths, hash-verified",
        caption: "HOME",
        hidden: true,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net model caps",
        old: "net model caps",
        args: "",
        about: "The model catalog (this node's, or a peer's)",
        caption: "MODEL",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net model infer",
        old: "net model infer",
        args: "",
        about: "Inference through a bound model",
        caption: "MODEL",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share create",
        old: "net share create",
        args: "",
        about: "Create a share over a local directory",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share add-member",
        old: "net share add-member",
        args: "",
        about: "Add a member node id",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share add-mirror",
        old: "net share add-mirror",
        args: "",
        about: "Add a mirror node id",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share list",
        old: "net share list",
        args: "",
        about: "List the local shares",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share info",
        old: "net share info",
        args: "",
        about: "One share as a graph object",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share join",
        old: "net share join",
        args: "",
        about: "Join a share from a peer (pull the manifest and blocks)",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share push",
        old: "net share push",
        args: "",
        about: "Push local changes to a peer",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share pull",
        old: "net share pull",
        args: "",
        about: "Pull remote changes from a peer",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share stash",
        old: "net share stash",
        args: "",
        about: "Send one file's encrypted blocks to a node that stores blobs only",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net share fetch-blob",
        old: "net share fetch-blob",
        args: "",
        about: "Fetch a raw blob from a peer (ciphertext for a confidential share)",
        caption: "SHARE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net bundle put",
        old: "net bundle put",
        args: "",
        about: "Send a directory as a bundle to a peer and run its entry there",
        caption: "BUNDLE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net bundle get",
        old: "net bundle get",
        args: "",
        about: "Fetch a bundle from a peer",
        caption: "BUNDLE",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net job start",
        old: "net job start",
        args: "",
        about: "Start a dispatch script as a job on a peer",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net job status",
        old: "net job status",
        args: "",
        about: "Poll a job",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "net job cancel",
        old: "net job cancel",
        args: "",
        about: "Cancel a job",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§37 network",
    },
    Cmd {
        path: "daemon",
        old: "service",
        args: "<verb>",
        about: "The background runtime: the daemon, its jobs, cron, sessions, journal",
        caption: "PRIMARY",
        hidden: false,
        on_page: false,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon install",
        old: "service install",
        args: "",
        about: "Write the unit file and install it with the manager",
        caption: "PRIMARY",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon uninstall",
        old: "service uninstall",
        args: "",
        about: "Unload and remove the unit file we wrote",
        caption: "PRIMARY",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon status",
        old: "service status",
        args: "",
        about: "Show installed, loaded, running, pid, unit and manager",
        caption: "PRIMARY",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon start",
        old: "service start",
        args: "",
        about: "Start the installed unit",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon stop",
        old: "service stop",
        args: "",
        about: "Stop the running unit (the supervisor keeps it parked)",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon restart",
        old: "service restart",
        args: "",
        about: "Restart the unit",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon upgrade",
        old: "service upgrade",
        args: "",
        about: "Upgrade handoff: drain, adopt, verify, commit or roll back",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon unit",
        old: "service unit",
        args: "[<manager>]",
        about: "Print the shipped unit template for a manager",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon load",
        old: "service load",
        args: "",
        about: "Load the unit (re-installing it when the file differs)",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon unload",
        old: "service unload",
        args: "",
        about: "Unload the unit without removing the unit file",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon run",
        old: "daemon run",
        args: "[--detach]",
        about: "Run the daemon loop in the foreground (--detach to background)",
        caption: "PRIMARY",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon check",
        old: "daemon check",
        args: "",
        about: "One-shot store check: schema epoch and version JSON",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon segment",
        old: "daemon segment",
        args: "",
        about: "Render the daemon segment for this client",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon lease",
        old: "daemon lease",
        args: "--key <k> [--ttl <s>] -- <cmd>",
        about: "Hold arbiter leases for a run; renew until it ends",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18.2 daemon",
    },
    Cmd {
        path: "daemon sessions",
        old: "daemon sessions",
        args: "",
        about: "List journaled sessions on disk (daemon may be down)",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon journal",
        old: "daemon journal",
        args: "",
        about: "Print a session journal's records after --since",
        caption: "ADVANCED",
        hidden: false,
        on_page: true,
        reference: "§18 service · §28 jobs",
    },
    Cmd {
        path: "daemon job",
        old: "job",
        args: "list | run | …",
        about: "Scheduled jobs: list, run, status, enable, disable",
        caption: "SCHEDULES",
        hidden: false,
        on_page: true,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon job list",
        old: "job list",
        args: "",
        about: "List all jobs",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon job run",
        old: "job run",
        args: "",
        about: "Run a job immediately",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon job status",
        old: "job status",
        args: "",
        about: "Show job status (@last_run, @next_run)",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon job enable",
        old: "job enable",
        args: "",
        about: "Enable a job",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon job disable",
        old: "job disable",
        args: "",
        about: "Disable a job",
        caption: "JOB",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon cron",
        old: "cron",
        args: "<list | next | run>",
        about: "Cron schedules: list, next run, run now",
        caption: "SCHEDULES",
        hidden: false,
        on_page: true,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon cron list",
        old: "cron list",
        args: "",
        about: "List scheduled jobs with next run times",
        caption: "CRON",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon cron next",
        old: "cron next",
        args: "",
        about: "Show next run time for a job",
        caption: "CRON",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "daemon cron run",
        old: "cron run",
        args: "",
        about: "Run a job immediately",
        caption: "CRON",
        hidden: false,
        on_page: false,
        reference: "§28 jobs",
    },
    Cmd {
        path: "trust secret",
        old: "secret",
        args: "<verb>",
        about: "The encrypted vault at `.codex/.secrets`",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret init",
        old: "secret init",
        args: "",
        about: "Create the vault: password twice, plus 12 recovery words (shown once)",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret set",
        old: "secret set",
        args: "",
        about: "Store or replace a secret",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret get",
        old: "secret get",
        args: "",
        about: "Reveal one secret (deliberately asks for the password)",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret list",
        old: "secret list",
        args: "",
        about: "List names and metadata (values redacted)",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret rm",
        old: "secret rm",
        args: "",
        about: "Delete a secret",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret recover",
        old: "secret recover",
        args: "",
        about: "Reset the password with the 12 recovery words",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret rotate-password",
        old: "secret rotate-password",
        args: "",
        about: "Re-wrap the vault key under a new password",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret unlock",
        old: "secret unlock",
        args: "",
        about: "Verify the password and optionally store the auto-unlock key",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret forget",
        old: "secret forget",
        args: "",
        about: "Delete the auto-unlock key (credential store and vault wrap)",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret export",
        old: "secret export",
        args: "",
        about: "Export the vault (age, sops, json)",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust secret import",
        old: "secret import",
        args: "",
        about: "Import an exported vault",
        caption: "SECRET",
        hidden: false,
        on_page: true,
        reference: "§24 secrets",
    },
    Cmd {
        path: "trust agents",
        old: "agents",
        args: "<init | list>",
        about: "Agent configs and tokens (the token never in listings)",
        caption: "AGENTS",
        hidden: false,
        on_page: true,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust agents init",
        old: "agents init",
        args: "<id>",
        about: "Create an agent config skeleton and a 0600 token",
        caption: "AGENTS",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust agents list",
        old: "agents list",
        args: "",
        about: "List agents (ids, roots, write, confirm; never the token)",
        caption: "AGENTS",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust audit",
        old: "audit",
        args: "[--since]",
        about: "Audit log view and chain verification",
        caption: "AUDIT",
        hidden: false,
        on_page: true,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated",
        old: "elevated",
        args: "<verb>",
        about: "Elevated (sudo) operations: an allowlist, never a shell",
        caption: "ELEVATED",
        hidden: false,
        on_page: true,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated list",
        old: "elevated list",
        args: "",
        about: "List allowlisted operations",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated check",
        old: "elevated check",
        args: "",
        about: "Check if an operation is allowed",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated exec",
        old: "elevated exec",
        args: "",
        about: "Execute an allowlisted operation",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated allow",
        old: "elevated allow",
        args: "",
        about: "Add an operation to the allowlist",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated deny",
        old: "elevated deny",
        args: "",
        about: "Remove an operation from the allowlist",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "trust elevated config",
        old: "elevated config",
        args: "",
        about: "Show the current elevated config",
        caption: "ELEVATED",
        hidden: false,
        on_page: false,
        reference: "§19.6 audit",
    },
    Cmd {
        path: "models",
        old: "models",
        args: "<verb>",
        about: "The models root domain: roster, enlistment, bindings, tuner",
        caption: "MODELS",
        hidden: false,
        on_page: false,
        reference: "§30.13–§30.16 models",
    },
    Cmd {
        path: "srv",
        old: "srv",
        args: "<verb>",
        about: "The srv registry: the node capability context, one entry per service",
        caption: "SRV",
        hidden: false,
        on_page: false,
        reference: "§37.7 remote services · 2-R102 §3.2",
    },
    Cmd {
        path: "srv list",
        old: "srv list",
        args: "[--json]",
        about: "List the srv entries: name, status, endpoint and grants",
        caption: "SRV",
        hidden: false,
        on_page: true,
        reference: "§37.7 remote services · 2-R102 §3.2",
    },
    Cmd {
        path: "srv describe",
        old: "srv describe",
        args: "<name> [--json]",
        about: "Describe one srv entry: its status header and its IDL document",
        caption: "SRV",
        hidden: false,
        on_page: true,
        reference: "§37.7 remote services · 2-R102 §3.2",
    },
    Cmd {
        path: "srv share",
        old: "srv share",
        args: "<name> --to <peer> --node <node>",
        about: "Hand a scoped, revocable, lease-bound handle of an entry to a peer",
        caption: "SRV",
        hidden: false,
        on_page: false,
        reference: "§37.7 remote services · 2-R102 §3.3",
    },
    Cmd {
        path: "srv revoke",
        old: "srv revoke",
        args: "<id> --node <node>",
        about: "Revoke a handed-off handle by id",
        caption: "SRV",
        hidden: false,
        on_page: false,
        reference: "§37.7 remote services · 2-R102 §3.3",
    },
    Cmd {
        path: "srv grants",
        old: "srv grants",
        args: "--node <node> [--json]",
        about: "List the delegation chains of a node",
        caption: "SRV",
        hidden: false,
        on_page: false,
        reference: "§37.7 remote services · 2-R102 §3.3",
    },
    Cmd {
        path: "answers",
        old: "answers",
        args: "<verb>",
        about: "The answer store: same question → same answer, pinned",
        caption: "ANSWERS",
        hidden: false,
        on_page: false,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers get",
        old: "answers get",
        args: "<key> [--reuse …]",
        about: "Look up an answer by key (a use; counts toward promotion)",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers pin",
        old: "answers pin",
        args: "<key>",
        about: "Pin an answer: the pinned ledger never evicts it",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers unpin",
        old: "answers unpin",
        args: "<key>",
        about: "Unpin an answer: back to the prunable cache tier",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers list",
        old: "answers list",
        args: "[--json]",
        about: "List the stored answers: key, state, hits, provenance",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers prune",
        old: "answers prune",
        args: "[--json]",
        about: "Prune the cache tier (the pinned ledger is kept)",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers share",
        old: "answers share",
        args: "[--from …] [--import …]",
        about: "Share the pinned set: publish, import, or fetch a peer's",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "answers judge",
        old: "answers judge",
        args: "<binary> --config <file>",
        about: "Judge a capability: does binary B satisfy config C?",
        caption: "ANSWERS",
        hidden: false,
        on_page: true,
        reference: "§28 answers · 2-R102",
    },
    Cmd {
        path: "cpu",
        old: "cpu",
        args: "<node> [--cwd <dir>] [-- <cmd…>]",
        about: "A remote session on a peer (srv/cpu)",
        caption: "CPU",
        hidden: false,
        on_page: true,
        reference: "§28 cpu · 2-R102 §3.2",
    },
    Cmd {
        path: "cpu list",
        old: "cpu list",
        args: "<node>",
        about: "List the sessions of a node",
        caption: "CPU",
        hidden: false,
        on_page: true,
        reference: "§28 cpu · 2-R102 §3.2",
    },
    Cmd {
        path: "jobs",
        old: "jobs",
        args: "<verb>",
        about: "The job digest, the action cache and placement",
        caption: "JOBS",
        hidden: false,
        on_page: false,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs submit",
        old: "jobs submit",
        args: "<script> [--need …]",
        about: "Submit work: digest, reuse a cached result, or run it",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs status",
        old: "jobs status",
        args: "<id> [--json]",
        about: "Show a submitted job: state, digest, needs and provenance",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs result",
        old: "jobs result",
        args: "<id> [--json]",
        about: "Print the result of a submitted job",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs cancel",
        old: "jobs cancel",
        args: "<id> [--json]",
        about: "Cancel a submitted job (a done job stays done)",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs cache",
        old: "jobs cache",
        args: "<verb>",
        about: "The action cache: list | clear",
        caption: "JOBS",
        hidden: false,
        on_page: false,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs cache list",
        old: "jobs cache list",
        args: "[--json]",
        about: "List the cached results: digest, capability class, node, time",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "jobs cache clear",
        old: "jobs cache clear",
        args: "[--json]",
        about: "Drop every cached result",
        caption: "JOBS",
        hidden: false,
        on_page: true,
        reference: "§28 jobs · 2-R102 §3.4",
    },
    Cmd {
        path: "models list",
        old: "models list",
        args: "",
        about: "The adopted roster: class, variant, gates, host fit, enlistment",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.14 the roster",
    },
    Cmd {
        path: "models enlist",
        old: "models enlist",
        args: "<id> [--profile …] --yes",
        about: "Enlist a model under a profile through the write grant",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.15 enlistment",
    },
    Cmd {
        path: "models unlist",
        old: "models unlist",
        args: "<id> --yes",
        about: "Remove an enlistment and every binding that targets it",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.15 enlistment",
    },
    Cmd {
        path: "models bind",
        old: "models bind",
        args: "<cell> <target> --yes",
        about: "Bind a binding cell to <id>@<variant>, node.<alias>.models…, none",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.15 bindings",
    },
    Cmd {
        path: "models unbind",
        old: "models unbind",
        args: "<cell> --yes",
        about: "Unbind a binding cell; resolution falls through to the next level",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.15 bindings",
    },
    Cmd {
        path: "models status",
        old: "models status",
        args: "[--json]",
        about: "Enlisted models, bindings, effective resolutions and coverage",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.15 bindings · §30.13 coverage",
    },
    Cmd {
        path: "models tune",
        old: "models tune",
        args: "<id> [--quick|--full] [--apply]",
        about: "Measure and cache the Pareto tuning profile",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.16 host tuning · 2-R103 §2",
    },
    Cmd {
        path: "models profiles",
        old: "models profiles",
        args: "<list|show>",
        about: "Cached tuning profiles",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.16 host tuning · 2-R103 §2",
    },
    Cmd {
        path: "models profiles list",
        old: "models profiles list",
        args: "[--json]",
        about: "List the cached tuning profiles",
        caption: "MODELS",
        hidden: false,
        on_page: false,
        reference: "§30.16 host tuning · 2-R103 §2",
    },
    Cmd {
        path: "models profiles show",
        old: "models profiles show",
        args: "<key> [--json]",
        about: "Show one profile: its Pareto set, fallback chain and failsafes",
        caption: "MODELS",
        hidden: false,
        on_page: false,
        reference: "§30.16 host tuning · 2-R103 §2",
    },
    Cmd {
        path: "models why",
        old: "models why",
        args: "<id> [--json]",
        about: "Explain each tuning knob: rule → value → reason",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.16 host tuning",
    },
    Cmd {
        path: "models bench",
        old: "models bench",
        args: "<id> [--suite <s>] [--combo <c>]",
        about: "Characterise a model across the five probe suites",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.16 host tuning",
    },
    Cmd {
        path: "models run",
        old: "models run",
        args: "<id> --task <t> [--transcript <f>]",
        about: "Run a gate task into a transcript",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.14 the coding gate",
    },
    Cmd {
        path: "models gate",
        old: "models gate",
        args: "<id> [--transcripts <f>]",
        about: "Score transcripts: the record and the verdict",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.14 the coding gate",
    },
    Cmd {
        path: "models serve",
        old: "models serve",
        args: "<id>@<variant> [--class <class>]",
        about: "Serve a model under a peer's models.serve grant",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.17 models over the network",
    },
    Cmd {
        path: "models paths",
        old: "models paths",
        args: "[--json]",
        about: "The resolved models roots and their source",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.3 store layout; D346 §6.3",
    },
    Cmd {
        path: "models relocate",
        old: "models relocate",
        args: "<dir> [--copy|--move] [--yes]",
        about: "Copy, verify by hash, switch models.dir",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.3 store layout; §30.4 verification",
    },
    Cmd {
        path: "models verify",
        old: "models verify",
        args: "[--json]",
        about: "Hash the configured root against its manifest",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.4 acquisition and verification",
    },
    Cmd {
        path: "models prune",
        old: "models prune",
        args: "--yes",
        about: "Remove the stale copy once the root verifies",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.3 store layout",
    },
    Cmd {
        path: "models fetch",
        old: "models fetch",
        args: "<id> [--from <dir>]",
        about: "Refetch a missing model into the root",
        caption: "MODELS",
        hidden: false,
        on_page: true,
        reference: "§30.4 acquisition and verification",
    },
    Cmd {
        path: "home",
        old: "home",
        args: "<verb>",
        about: "The codex home: path, size, prune, migrate; workspace sets",
        caption: "HOME",
        hidden: false,
        on_page: false,
        reference: "§37.9 the network-resident home",
    },
    Cmd {
        path: "home attach",
        old: "home attach",
        args: "<set> --from <alias> [--no-mount]",
        about: "Attach a workspace set: restore and mount the view",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§37.9 the network-resident home",
    },
    Cmd {
        path: "home status",
        old: "home status",
        args: "[<set>] [--json]",
        about: "Attached sets: mount state, replicas, conflicts, policy verdict",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§37.9 the network-resident home",
    },
    Cmd {
        path: "home detach",
        old: "home detach",
        args: "<set> [--json]",
        about: "Detach a set: unmount the view and drop the attachment",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§37.9 the network-resident home",
    },
    Cmd {
        path: "home path",
        old: "home path",
        args: "[--json]",
        about: "The codex home root: ~/.codex, or CODEX_HOME",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§6.3 where state lives",
    },
    Cmd {
        path: "home size",
        old: "home size",
        args: "[--json]",
        about: "Per-subtree usage of the codex home",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§6.3 where state lives",
    },
    Cmd {
        path: "home prune",
        old: "home prune",
        args: "[--deep] [--dry-run] [--json]",
        about: "Remove cache/, logs/ (+ index/ with --deep)",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§6.3 where state lives",
    },
    Cmd {
        path: "home migrate",
        old: "home migrate",
        args: "[--prune] [--json]",
        about: "Copy the legacy XDG trees into the home and verify",
        caption: "HOME",
        hidden: false,
        on_page: true,
        reference: "§6.3 where state lives",
    },
    Cmd {
        path: "net mirror",
        old: "net mirror",
        args: "<attach | list>",
        about: "The mirror role: hold and serve a share read-only",
        caption: "SHARES & WORK",
        hidden: false,
        on_page: true,
        reference: "§37.6 shares and the mirror role",
    },
    Cmd {
        path: "net mirror attach",
        old: "net mirror attach",
        args: "<name> --from <alias> --path <dir>",
        about: "Attach a share as a mirror: the manifest and every block, served read-only",
        caption: "MIRROR",
        hidden: false,
        on_page: false,
        reference: "§37.6 shares and the mirror role",
    },
    Cmd {
        path: "net mirror list",
        old: "net mirror list",
        args: "[--json]",
        about: "The shares this node holds as a mirror",
        caption: "MIRROR",
        hidden: false,
        on_page: false,
        reference: "§37.6 shares and the mirror role",
    },
    Cmd {
        path: "net model embed",
        old: "net model embed",
        args: "<input> [--slot …] [--alias …]",
        about: "Embedding through a bound model (real embedder, else the stub)",
        caption: "MODEL",
        hidden: false,
        on_page: false,
        reference: "§30.17 models over the network",
    },
    Cmd {
        path: "net model rerank",
        old: "net model rerank",
        args: "<query> --doc … [--slot …]",
        about: "Reranking through a bound model",
        caption: "MODEL",
        hidden: false,
        on_page: false,
        reference: "§30.17 models over the network",
    },
];

/// Extra flat clap paths that run the same command as a registry entry (`net unmount` exists both
/// as a `net` subcommand in clap and as the top-level `unmount` the registry maps from).
#[cfg(test)]
pub(crate) const ALT_OLDS: &[&str] = &[
    "unmount", "daemon", "eval", "script", "session", "tui", "mcp", "run",
];

pub(crate) const SURFACES: &[Surface] = &[
    Surface {
        names: "i, tui",
        canonical: "i",
        args: "[options]",
        about: "The terminal workspace: panes, bars, find",
        default: false,
    },
    Surface {
        names: "e, eval",
        canonical: "eval",
        args: "[expr]",
        about: "Evaluate an expression; no argument opens the REPL",
        default: true,
    },
    Surface {
        names: "s, script",
        canonical: "script",
        args: "<file> [args…]",
        about: "Run a .codex script — or `codex path/to/file[.codex]` directly",
        default: false,
    },
    Surface {
        names: "j, session",
        canonical: "session",
        args: "<verb>",
        about: "The journal of what you did",
        default: false,
    },
    Surface {
        names: "m, mcp",
        canonical: "mcp",
        args: "",
        about: "The stdio MCP bridge for agents",
        default: false,
    },
];

pub(crate) const DOMAINS: &[Domain] = &[
    Domain {
        name: "graph",
        tagline: "the addressable machine graph",
        verbs: "get tree plan type fn context index recall set rollback cd pushd popd import",
        reference: "§7–§10 cells and domains · §19.6 audit",
        examples: &[
            "codex graph get env.PATH",
            "codex graph get env.PATH@type,@desc --json",
            "codex graph tree dev.files --depth 2",
        ],
        config: &[],
    },
    Domain {
        name: "act",
        tagline: "a sentence into a checked plan and its execution",
        verbs: "plan run verify report undo list slot contract",
        reference: "§14–§16 plans, intent, contracts",
        examples: &[
            "codex act plan \"install jq and set the theme to dark\"",
            "codex act run \"install jq\"",
            "codex act contract status",
        ],
        config: &[],
    },
    Domain {
        name: "machine",
        tagline: "the host and its tools",
        verbs: "packages tools devenv containers providers",
        reference: "§11 toolchains · §12 dev · §13 packages",
        examples: &[
            "codex machine packages search jq",
            "codex machine tools cards",
            "codex machine devenv tree",
        ],
        config: &[],
    },
    Domain {
        name: "config",
        tagline: "the configuration palette",
        verbs: "get set list defaults edit reset schema env theme fonts",
        reference: "§17 configuration · §10 planes",
        examples: &[
            "codex config list --all",
            "codex config set cli.mode tui",
            "codex config theme check",
        ],
        config: &[],
    },
    Domain {
        name: "net",
        tagline: "the network: nodes, peering, grants, shares, mounts",
        verbs: "init invite join serve alias peer remotes caps grant audit config set get remove reauth leave sync status dispatch model mirror share bundle job mount unmount",
        reference: "§37 network",
        examples: &[
            "codex net status",
            "codex net invite",
            "codex net share list",
        ],
        config: &[],
    },
    Domain {
        name: "home",
        tagline: "the codex home (~/.codex, CODEX_HOME): path, size, prune, migrate, workspace sets",
        verbs: "path size prune migrate attach status detach",
        reference: "§6.3 where state lives · §37.9 the network-resident home",
        examples: &[
            "codex home path",
            "codex home size --json",
            "codex home migrate --prune",
            "codex home attach work --from titan",
        ],
        config: &[],
    },
    Domain {
        name: "daemon",
        tagline: "the background runtime: the daemon, its jobs, cron, sessions, journal",
        verbs: "install uninstall status run",
        reference: "§18 service · §28 jobs",
        examples: &[
            "codex daemon status",
            "codex daemon run --detach",
            "codex daemon job list",
        ],
        config: &[
            (
                "--system",
                "",
                "operate on the system instance (config: daemon.mode)",
            ),
            ("--print", "", "print the unit instead of writing it"),
            (
                "daemon.mode",
                "auto | user | system",
                "which service instance the daemon uses",
            ),
            (
                "daemon.autostart",
                "true | false",
                "start the daemon at login",
            ),
            (
                "daemon.idle_stop_s",
                "<seconds>",
                "stop the daemon after this much idle time",
            ),
            ("daemon.socket", "<path>", "the daemon socket path"),
        ],
    },
    Domain {
        name: "trust",
        tagline: "who may act, and what happened",
        verbs: "secret agents audit elevated",
        reference: "§19 audit · §24 secrets",
        examples: &[
            "codex trust audit --since 1h",
            "codex trust secret list",
            "codex trust agents list",
        ],
        config: &[],
    },
    Domain {
        name: "models",
        tagline: "the model domain: roster, enlistment, bindings, tuner, serving, the models root",
        verbs: "list enlist unlist bind unbind status tune why bench serve paths caps relocate verify prune fetch",
        reference: "§30.13–§30.17 models",
        examples: &[
            "codex models list",
            "codex models enlist qwen3.5-4b --profile standard --yes",
            "codex models bind language.parse.default qwen3.5-4b@Q4_K_M --yes",
            "codex models tune qwen4-35b-a3b",
            "codex models why qwen4-35b-a3b",
            "codex models bench stub --suite verify",
            "codex models serve qwen3.5-4b@Q4_K_M --class coding",
            "codex models paths",
            "codex models relocate /Volumes/ext/models --move --yes",
        ],
        config: &[(
            "models.dir",
            "str",
            "the models root (env CODEX_MODELS_DIR wins)",
        )],
    },
    Domain {
        name: "srv",
        tagline: "the node capability context: one srv entry per service, with its IDL",
        verbs: "list describe share revoke grants",
        reference: "§37.7 remote services · 2-R102 §3.2",
        examples: &[
            "codex srv list",
            "codex srv describe models",
            "codex srv share cpu --to bob --node alice --scope cpu.run --ttl 300",
            "codex srv grants --node alice",
            "codex get srv/models",
        ],
        config: &[],
    },
    Domain {
        name: "jobs",
        tagline: "the job digest, the action cache and placement",
        verbs: "submit status result cancel cache",
        reference: "§28 jobs · 2-R102 §3.4",
        examples: &[
            "codex jobs submit work.codex --need arch:aarch64 --deterministic",
            "codex jobs status j-0123456789ab --json",
            "codex jobs result j-0123456789ab",
            "codex jobs cache list",
        ],
        config: &[],
    },
    Domain {
        name: "answers",
        tagline: "the answer store: same question → same answer, pinned",
        verbs: "get pin unpin list prune share judge",
        reference: "§28 answers · 2-R102",
        examples: &[
            "codex answers list",
            "codex answers pin model.infer:6f1c2b3a4d5e6f70@9a8b7c6d",
            "codex answers share",
            "codex answers judge /path/to/codex --config caps.json",
        ],
        config: &[],
    },
    Domain {
        name: "cpu",
        tagline: "a remote session on a peer (srv/cpu): a leased PTY job",
        verbs: "list",
        reference: "§28 cpu · 2-R102 §3.2",
        examples: &[
            "codex cpu alice -- /bin/echo hello",
            "codex cpu alice --cwd ~/work -- /bin/sh",
            "codex cpu list alice",
        ],
        config: &[],
    },
];

/// The shared options and what they map to (leaf CONFIGURATION: only the ones the leaf accepts,
/// and only those that name a config key or an environment variable).
pub(crate) const SHARED_FLAGS: &[SharedFlag] = &[
    SharedFlag {
        flag: "--root",
        line: "CODEX_STATE_DIR    <path>    the state root",
    },
    SharedFlag {
        flag: "--system",
        line: "--system           operate on the system instance (config: daemon.mode)",
    },
    SharedFlag {
        flag: "--print",
        line: "--print            print instead of writing",
    },
    SharedFlag {
        flag: "--dry-run",
        line: "--dry-run          plan only; nothing is written",
    },
    SharedFlag {
        flag: "--yes",
        line: "--yes              answer yes to prompts (no --yes, no install)",
    },
    SharedFlag {
        flag: "--manager",
        line: "--manager <mgr>    the package or service manager to use",
    },
];

/// The root page's CONFIGURATION block (the design's lines; T202 adds the REPL environment).
const ROOT_CONFIG: &[(&str, &str, &str)] = &[
    (
        "CODEX_PATH",
        "<dirs>",
        "the script search path (`:`-separated)",
    ),
    (
        "CODEX_STARTUP",
        "<file>",
        "the startup file (else init.codex, startup.codex)",
    ),
    (
        "CODEX_HISTORY",
        "<file>",
        "the REPL history file (else <home>/history.codex)",
    ),
    (
        "CODEX_COLOR",
        "auto|always|never",
        "colour for the help and errors",
    ),
    (
        "CODEX_HOME",
        "<dir>",
        "the codex home: where the history file lands",
    ),
    (
        "CODEX_CLI_MODE",
        "repl | tui | help",
        "the default for a bare `codex` (config: cli.mode)",
    ),
    ("CODEX_STATE_DIR", "<path>", "the state root (flag: --root)"),
    (
        "NO_COLOR",
        "anything",
        "no colour (also off when stdout is not a TTY)",
    ),
];

/// The root page's OPTIONS block: the pythonic root invocation (2-R101 §9.4).
const ROOT_OPTIONS: &[(&str, &str)] = &[
    ("-e, --eval <expr>", "evaluate one expression"),
    ("-q, --quiet", "no banner"),
    ("--check [file]", "parse only; exit 1 on a syntax error"),
    (
        "--no-startup",
        "skip the startup file (init.codex / startup.codex)",
    ),
    ("--workspace <dir>", "run in <dir>"),
    (
        "--prompt <str>",
        "the prompt symbol (`--prompt ''` empties it)",
    ),
    ("--no-color", "no colour (also CODEX_COLOR=never, NO_COLOR)"),
    ("--json", "print values as JSON"),
    ("-V, --version", "print the version"),
    ("-h, --help", "this page"),
];

/// The REPL commands (`:help` and the REPL block of the eval surface page).
pub(crate) const REPL_COMMANDS: &[(&str, &str)] = &[
    (":help", "the commands, the flags and the environment"),
    (
        ":type <expr>",
        "the type of an expression, without printing it",
    ),
    (
        ":load <file>",
        "evaluate a file in this session (CODEX_PATH searched)",
    ),
    (":quit", "leave (also `quit`, `exit`)"),
];

/// The `:help` page of the REPL and the REPL block of the eval surface page.
pub(crate) fn repl_help() -> String {
    let mut out = String::from("REPL commands\n");
    for (name, desc) in REPL_COMMANDS {
        out.push_str(&format!("  {:<18}{}\n", name, desc));
    }
    out.push_str(
        "\n  Startup: ~/.config/codex/init.codex, else ~/.config/codex/startup.codex\n\
         \n  Env: CODEX_PATH, CODEX_STARTUP, CODEX_HISTORY, CODEX_COLOR, CODEX_HOME\n\
         \n  Flags: codex --help  ·  exit: :quit or Ctrl-D\n",
    );
    out
}

// The colour palette.
const ACCENT_TRUECOLOR: &str = "\x1b[38;2;179;166;255m";
const ACCENT_256: &str = "\x1b[38;5;147m";
const TEXT_COLOR: &str = "\x1b[38;2;233;238;244m";
const GRAY: &str = "\x1b[38;2;139;151;165m";
const BOLD: &str = "\x1b[1m";
const RESET: &str = "\x1b[0m";

/// Whether colour is on: `Always`, `Never`, or `Auto` = no `NO_COLOR` and stdout a TTY.
pub(crate) fn color_enabled(mode: ColorMode) -> bool {
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => {
            // CODEX_COLOR (auto|always|never) is the environment spelling of --color (T202)
            match std::env::var("CODEX_COLOR")
                .ok()
                .map(|value| value.trim().to_ascii_lowercase())
                .as_deref()
            {
                Some("always" | "1" | "true" | "yes") => return true,
                Some("never" | "0" | "false" | "no") => return false,
                _ => {}
            }
            std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal()
        }
    }
}

fn truecolor() -> bool {
    std::env::var("COLORTERM")
        .map(|value| {
            let lower = value.to_ascii_lowercase();
            lower.contains("truecolor") || lower.contains("24bit")
        })
        .unwrap_or(false)
}

/// Paint `text` when colour is on.
fn paint(on: bool, code: &str, text: &str) -> String {
    if on {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}

fn accent(_on: bool) -> &'static str {
    if truecolor() {
        ACCENT_TRUECOLOR
    } else {
        ACCENT_256
    }
}

/// Find the longest registry entry that is a prefix of `tokens` (`graph get env.PATH` → `graph get`).
/// Returns the entry and how many tokens its path consumed.
pub(crate) fn match_prefix(tokens: &[&str]) -> Option<(&'static Cmd, usize)> {
    let mut best: Option<(&'static Cmd, usize)> = None;
    for cmd in CMDS {
        let words: Vec<&str> = cmd.path.split(' ').collect();
        if words.len() <= tokens.len()
            && words[..] == tokens[..words.len()]
            && best.map(|(_, n)| words.len() > n).unwrap_or(true)
        {
            best = Some((cmd, words.len()));
        }
    }
    best
}

/// Find a surface by any of its names (`i`, `tui`, `e`, `eval`, …).
pub(crate) fn surface(name: &str) -> Option<&'static Surface> {
    SURFACES.iter().find(|surface| {
        surface.canonical == name || surface.names.split(", ").any(|alias| alias == name)
    })
}

/// Find a domain by name.
pub(crate) fn domain(name: &str) -> Option<&'static Domain> {
    DOMAINS.iter().find(|domain| domain.name == name)
}

fn pad(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len >= width {
        format!("{text}  ")
    } else {
        format!("{text}{}  ", " ".repeat(width - len))
    }
}

/// Bold + text colour: a command or verb name when colour is on.
fn cmd_paint(on: bool, text: &str) -> String {
    if on {
        format!("{BOLD}{TEXT_COLOR}{text}{RESET}")
    } else {
        text.to_string()
    }
}

/// Lowercase the first character of a one-liner (root page style).
fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_lowercase(), chars.as_str()),
        None => String::new(),
    }
}

/// One CONFIGURATION line: key gray, value text, note gray (plain when colour is off).
fn config_line(on: bool, name: &str, value: &str, note: &str) -> String {
    if !on {
        return format!("{:<18}{:<20}{}", name, value, note);
    }
    let pad_name = " ".repeat(18usize.saturating_sub(name.chars().count()));
    let pad_value = " ".repeat(20usize.saturating_sub(value.chars().count()));
    format!(
        "{}{}{}{}{}",
        paint(on, GRAY, name),
        pad_name,
        paint(on, TEXT_COLOR, value),
        pad_value,
        paint(on, GRAY, note)
    )
}

/// Wrap `words` at 96 columns: the first line starts at column 13, continuations are indented 13.
fn wrap_verbs(verbs: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in verbs.split(' ') {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && 13 + candidate.chars().count() > 96 {
            lines.push(line);
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// The root page (`codex help`, `codex --help`).
pub(crate) fn render_root(on: bool) -> String {
    let mut out = String::new();
    out.push_str(&cmd_paint(
        on,
        "Codex Engine — the addressable machine graph",
    ));
    out.push_str("\n\n");
    out.push_str(&paint(on, GRAY, "USAGE"));
    out.push('\n');
    out.push_str("  codex                       the eval REPL (a TTY); the root help on a pipe\n");
    out.push_str(
        "  codex <file> [args…]        run a program file (`-- args…` land in codex.args)\n",
    );
    out.push_str("  codex -e <expr>             evaluate one expression\n");
    out.push_str("  codex -                     read the program from stdin\n");
    out.push_str("  codex --check [file]        parse only; exit 1 on a syntax error\n");
    out.push_str("  codex <domain> <verb> …     a domain and one of its verbs\n");
    out.push_str("  codex help [<domain> | all]\n\n");

    // OPTIONS
    out.push_str(&paint(on, GRAY, "OPTIONS"));
    out.push('\n');
    for (flag, desc) in ROOT_OPTIONS {
        let padded = pad(flag, 24);
        out.push_str("  ");
        out.push_str(&paint(on, accent(true), &padded));
        out.push_str(&paint(on, GRAY, desc));
        out.push('\n');
    }
    out.push('\n');

    // REPL COMMANDS
    out.push_str(&paint(on, GRAY, "REPL COMMANDS"));
    out.push_str("                           the REPL's own lines\n");
    for (name, desc) in REPL_COMMANDS {
        let padded = pad(name, 26);
        out.push_str("  ");
        out.push_str(&paint(on, accent(true), &padded));
        out.push_str(&paint(on, GRAY, desc));
        out.push('\n');
    }
    out.push('\n');

    // SURFACES
    out.push_str(&paint(on, GRAY, "SURFACES"));
    out.push_str("                                ");
    out.push_str(&paint(on, GRAY, "what you come here for"));
    out.push('\n');
    for surface in SURFACES {
        let mut name = surface.names.to_string();
        if !surface.args.is_empty() {
            name.push(' ');
            name.push_str(surface.args);
        }
        let mut desc = lowercase_first(surface.about);
        if surface.default {
            desc.push_str("   (default)");
        }
        let padded = pad(&name, 26);
        out.push_str("  ");
        out.push_str(&paint(on, accent(true), &padded));
        out.push_str(&paint(on, GRAY, &desc));
        out.push('\n');
    }
    out.push('\n');

    // DOMAINS
    out.push_str(&paint(on, GRAY, "DOMAINS"));
    out.push_str("                                 ");
    out.push_str(&paint(on, GRAY, "what the system knows and does"));
    out.push('\n');
    for domain in DOMAINS {
        let lines = wrap_verbs(domain.verbs);
        let name_pad = format!("{:<11}", domain.name);
        out.push_str("  ");
        out.push_str(&paint(on, accent(true), &name_pad));
        out.push_str(&cmd_paint(on, &lines[0]));
        for extra in &lines[1..] {
            out.push('\n');
            out.push_str("             ");
            out.push_str(&cmd_paint(on, extra));
        }
        if domain.name == "daemon" {
            let used = 13 + lines.last().map(|l| l.chars().count()).unwrap_or(0);
            let target = 60usize.saturating_sub(used);
            out.push_str(&" ".repeat(target));
            out.push_str(&paint(on, GRAY, "(advanced: codex help daemon)"));
        }
        out.push('\n');
        out.push_str("             ");
        out.push_str(&paint(on, GRAY, domain.tagline));
        out.push('\n');
    }
    out.push('\n');

    // CONFIGURATION
    out.push_str(&paint(on, GRAY, "CONFIGURATION"));
    out.push_str(&paint(
        on,
        GRAY,
        "                           set here, or in the config / the environment",
    ));
    out.push('\n');
    for (name, value, note) in ROOT_CONFIG {
        out.push_str("  ");
        out.push_str(&config_line(on, name, value, note));
        out.push('\n');
    }
    out.push('\n');
    out.push_str("  codex help <domain>      one domain in full\n");
    out.push_str(
        "  codex help all           every command, including tooling and advanced verbs\n",
    );
    out
}

/// A domain page (`codex help graph` == `codex graph --help`).
pub(crate) fn render_domain_page(name: &str, on: bool) -> Option<String> {
    let domain = domain(name)?;
    let mut out = String::new();
    out.push_str(&cmd_paint(on, &format!("codex {}", domain.name)));
    out.push_str(" — ");
    out.push_str(&paint(on, GRAY, domain.tagline));
    out.push_str("\n\n");
    out.push_str(&paint(on, GRAY, "USAGE"));
    out.push('\n');
    out.push_str(&format!("  codex {} <verb> [args]\n\n", domain.name));

    // rows grouped by caption, captions in first-appearance order (a caption's rows stay together)
    let mut captions: Vec<&'static str> = Vec::new();
    let mut rows: Vec<(&'static str, String, String, &'static str)> = Vec::new();
    for cmd in CMDS {
        if !cmd.on_page || cmd.hidden {
            continue;
        }
        let mut words = cmd.path.split(' ').collect::<Vec<_>>();
        if words.first() != Some(&domain.name) {
            continue;
        }
        words.remove(0);
        let verb = words.join(" ");
        if !captions.contains(&cmd.caption) {
            captions.push(cmd.caption);
        }
        rows.push((cmd.caption, verb, cmd.args.to_string(), cmd.about));
    }
    rows.sort_by_key(|(caption, _, _, _)| captions.iter().position(|c| c == caption));
    let width = rows
        .iter()
        .map(|(_, verb, args, _)| {
            verb.chars().count()
                + if args.is_empty() {
                    0
                } else {
                    1 + args.chars().count()
                }
        })
        .max()
        .unwrap_or(0)
        .min(24);
    let mut current = "";
    for (caption, verb, args, about) in &rows {
        if *caption != current {
            if !current.is_empty() {
                out.push('\n');
            }
            out.push_str(&paint(on, GRAY, caption));
            out.push('\n');
            current = caption;
        }
        let mut verb_text = verb.clone();
        if !args.is_empty() {
            verb_text.push(' ');
            verb_text.push_str(args);
        }
        out.push_str("  ");
        out.push_str(&cmd_paint(on, verb));
        if !args.is_empty() {
            out.push(' ');
            out.push_str(&paint(on, TEXT_COLOR, args));
        }
        let len = verb_text.chars().count();
        let fill = (width + 2).saturating_sub(len);
        out.push_str(&" ".repeat(fill.max(2)));
        out.push_str(about);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&paint(on, GRAY, "EXAMPLES"));
    out.push('\n');
    for example in domain.examples {
        out.push_str("  ");
        out.push_str(example);
        out.push('\n');
    }
    if !domain.config.is_empty() {
        out.push('\n');
        out.push_str(&paint(on, GRAY, "CONFIGURATION"));
        out.push_str(&paint(
            on,
            GRAY,
            "                           set here, or in the config / the environment",
        ));
        out.push('\n');
        for (name, value, note) in domain.config {
            out.push_str("  ");
            out.push_str(&config_line(on, name, value, note));
            out.push('\n');
        }
    }
    out.push('\n');
    out.push_str(&paint(
        on,
        GRAY,
        &format!("Reference: {}", domain.reference),
    ));
    out.push('\n');
    Some(out)
}

/// `codex help all`: a flat, grep-able index of every command (hidden tooling included).
pub(crate) fn render_all(_on: bool) -> String {
    let mut out = String::new();
    for surface in SURFACES {
        let path = format!("codex {}", surface.canonical);
        out.push_str(&format!("{:<40} — {}\n", path, surface.about));
    }
    for cmd in CMDS {
        let path = format!("codex {}", cmd.path);
        out.push_str(&format!("{:<40} — {}\n", path, cmd.about));
    }
    out
}

/// The leaf help: clap's own help for the flat command, with the usage line rewritten to the new
/// path, the about replaced by the registry one-liner, the `Reference:` footer and — when the leaf
/// takes a shared option that maps to a config key or an environment variable — CONFIGURATION.
pub(crate) fn render_leaf(cmd: &'static Cmd, on: bool) -> Option<String> {
    let mut root = Cli::command();
    let parts: Vec<&str> = cmd.old.split(' ').collect();
    let mut node = root.find_subcommand_mut(parts[0])?;
    for part in &parts[1..] {
        node = node.find_subcommand_mut(*part)?;
    }
    let leaf_name = parts.last().copied().unwrap_or("");
    let old_about = node.get_about().map(|about| about.to_string());
    let old_usage = format!("Usage: {leaf_name}");
    let new_usage = format!("Usage: codex {}", cmd.path);
    let rendered = node.render_long_help().to_string();
    let mut out = rendered.replace(&old_usage, &new_usage);
    if let Some(old_about) = old_about {
        out = out.replacen(&old_about, cmd.about, 1);
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&paint(on, GRAY, &format!("Reference: {}", cmd.reference)));
    out.push('\n');
    // the shared options this leaf accepts that map to a config key or an environment name
    let mut probe = Cli::command();
    let mut leaf = probe.find_subcommand_mut(parts[0])?;
    for part in &parts[1..] {
        leaf = leaf.find_subcommand_mut(*part)?;
    }
    let leaf_help = leaf.render_long_help().to_string();
    let lines: Vec<String> = SHARED_FLAGS
        .iter()
        .filter(|shared| leaf_help.contains(shared.flag))
        .map(|shared| shared.line.to_string())
        .collect();
    if !lines.is_empty() {
        out.push('\n');
        out.push_str(&paint(on, GRAY, "CONFIGURATION"));
        out.push('\n');
        for line in lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
    }
    Some(out)
}

/// The leaf help for a surface (`codex eval --help`).
pub(crate) fn render_surface_help(surface: &'static Surface, on: bool) -> Option<String> {
    let mut root = Cli::command();
    let node = root.find_subcommand_mut(surface.canonical)?;
    let mut out = node.render_long_help().to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&paint(on, GRAY, "Reference: §17.6 CLI"));
    out.push('\n');
    Some(out)
}

/// Split a `--color auto|always|never` out of the raw arguments. Returns the mode and the rest.
pub(crate) fn take_color_flag(args: Vec<String>) -> (ColorMode, Vec<String>) {
    let mut mode = ColorMode::Auto;
    let mut rest = Vec::with_capacity(args.len());
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--color" {
            match iter.next().as_deref() {
                Some("always") => mode = ColorMode::Always,
                Some("never") => mode = ColorMode::Never,
                _ => mode = ColorMode::Auto,
            }
        } else if let Some(value) = arg.strip_prefix("--color=") {
            mode = match value {
                "always" => ColorMode::Always,
                "never" => ColorMode::Never,
                _ => ColorMode::Auto,
            };
        } else {
            rest.push(arg);
        }
    }
    (mode, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screens_hold_no_milestone_tags_or_section_marks() {
        for cmd in CMDS {
            let about = cmd.about;
            assert!(!about.contains('§'), "{}: {about}", cmd.path);
            assert!(!about.contains("ORD-"), "{}: {about}", cmd.path);
            assert!(
                !about.ends_with('.'),
                "{}: trailing period: {about}",
                cmd.path
            );
            assert!(about.chars().count() <= 78, "{}: {about}", cmd.path);
        }
        for surface in SURFACES {
            assert!(!surface.about.contains('§'), "{}", surface.about);
        }
        for domain in DOMAINS {
            assert!(!domain.tagline.contains('§'), "{}", domain.tagline);
        }
    }

    fn clap_paths(cmd: &clap::Command, prefix: &str, out: &mut Vec<String>) {
        for sub in cmd.get_subcommands() {
            let name = sub.get_name();
            if name == "help" || name.starts_with('-') {
                continue;
            }
            let path = if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix} {name}")
            };
            out.push(path.clone());
            clap_paths(sub, &path, out);
        }
    }

    #[test]
    fn registry_and_clap_tree_agree() {
        // clap's derived `Cli::command()` builds a deep tree: a test thread's 2 MiB stack is not
        // enough for it in an unoptimised build, so the agreement walk runs on a large stack
        let worker = std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(registry_and_clap_tree_agree_body)
            .expect("spawn the agreement walk");
        worker.join().expect("the agreement walk panicked");
    }

    fn registry_and_clap_tree_agree_body() {
        let mut paths = Vec::new();
        clap_paths(&Cli::command(), "", &mut paths);
        // every clap command path is a registry entry or a prefix of entries
        for path in &paths {
            // the sub-verbs of a surface (`session new`, `session append`, …) are the surface's own
            let root = path.split(' ').next().unwrap_or("");
            if SURFACES.iter().any(|surface| surface.canonical == root) {
                continue;
            }
            let covered = CMDS
                .iter()
                .any(|cmd| cmd.old == *path || path.starts_with(&format!("{} ", cmd.old)))
                || ALT_OLDS.contains(&path.as_str());
            assert!(covered, "clap path not in the registry: {path}");
        }
        // every registered old path exists in clap
        for cmd in CMDS {
            let mut node = Cli::command();
            let mut found = true;
            for part in cmd.old.split(' ') {
                match node.find_subcommand(part) {
                    Some(sub) => node = sub.clone(),
                    None => {
                        found = false;
                        break;
                    }
                }
            }
            assert!(
                found,
                "registry old path missing from clap: {} ({})",
                cmd.path, cmd.old
            );
        }
        // paths are unique, and every entry sits under one of the seven domains
        let mut seen = std::collections::BTreeSet::new();
        for cmd in CMDS {
            assert!(
                seen.insert(cmd.path),
                "duplicate registry path {}",
                cmd.path
            );
            assert!(
                DOMAINS.iter().any(|domain| {
                    cmd.path == domain.name || cmd.path.starts_with(&format!("{} ", domain.name))
                }),
                "{} is not under a domain",
                cmd.path
            );
        }
        // every domain has at least one page entry; the hidden tooling exists under graph
        for domain in DOMAINS {
            assert!(
                CMDS.iter()
                    .any(|cmd| cmd.on_page && cmd.path.starts_with(&format!("{} ", domain.name))),
                "{} has no page rows",
                domain.name
            );
        }
        for hidden in ["graph seed", "graph switches", "graph embed"] {
            assert!(
                CMDS.iter().any(|cmd| cmd.path == hidden && cmd.hidden),
                "{hidden} must be hidden"
            );
        }
    }

    #[test]
    fn root_page_lines_fit_ninety_six_columns() {
        for line in render_root(false).lines() {
            assert!(
                line.chars().count() <= 96,
                "{} columns: {line}",
                line.chars().count()
            );
        }
        for domain in DOMAINS {
            let page = render_domain_page(domain.name, false).expect("page");
            for line in page.lines() {
                assert!(
                    line.chars().count() <= 96,
                    "{}: {line}",
                    line.chars().count()
                );
            }
        }
    }
}
