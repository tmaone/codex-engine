//! The command-line surface of M0: `codex get` and `codex tree` (M0-DoR D4, ORD-004).

use clap::{Parser, Subcommand};

/// `codex` — the Codex Engine command line (M0: `get`, `tree`).
#[derive(Debug, Parser)]
#[command(
    name = "codex",
    version,
    about = "Codex Engine — the addressable machine graph (M0: get, tree)",
    long_about = None,
)]
pub(crate) struct Cli {
    /// The verb to run.
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// The M0 verbs.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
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
}
