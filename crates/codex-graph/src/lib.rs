//! `codex-graph` — resolvers, domains, mounts (§7.5, §7.12, §29.1; M0-DoR D3, ORD-003).
//!
//! The resolution layer between `codex-proto` (the value/cell/path types) and the CLI: one
//! [`Resolver`] per domain, a [`Mount`] per domain (provider or absence, R1), the [`Graph`]
//! that routes a [`CellPath`](codex_proto::CellPath) to its domain resolver and stamps the
//! epoch, the M0 resolvers — [`env`], [`fs`], [`bin`] — and the M2.5 [`shell`] domain with its
//! §7.8 layer machinery ([`layers`] and the [`host`] seam).
//!
//! ## What the M0 resolvers do — and never do (R14)
//!
//! Skeletons only: the process environment, the split `$PATH`, `/etc/shells`, `$SHELL`, `$PWD`
//! (env); directory listings and `lstat` stat facts (fs); the `$PATH` executable index (bin).
//! No file content is parsed, no package manager is spawned, no `--help` is run, nothing is
//! hashed until `@hash` is asked for — and a stat never reads a file.
//!
//! ## Decisions (spec silent; recorded in the ORD-003 `## RESULT`)
//!
//! - **Absent domain (R1).** A domain registered with no provider resolves to a
//!   [`Cell::new_absent`](codex_proto::Cell::new_absent) node at any path: no kind (the `@kind`
//!   facet is null with the reason), `@value` null, `@status = "absent"`, `@managed_by = "none"`;
//!   `children` is empty. Never an error. A root that is not registered at all is
//!   `E_UNKNOWN_DOMAIN`.
//! - **`Graph::host()`** mounts the 16 registered domains of §7.5/§7.12/C87-22/SR-10: `env`,
//!   `fs`, `bin`, `shell` provided; `sys config pkg comp ctx fn jobs dev container net lib user`
//!   absent. [`Graph::with_host`] builds the same graph from an injected [`host::Host`] seam.
//! - **Domain roots** are containers: kind `directory`, value null (`fs` root is the real `/`).
//! - **`env.PATH`** is a `List[Path]` split with the platform separator (`std::env::split_paths`,
//!   §7.5); every other variable is a `Str`. Env nodes carry `@source = "daemon"` (§9.6),
//!   `@stale_after` = the epoch the snapshot was taken at, `@tier = 2` (§7.5). `/etc/shells` is
//!   read line-wise at construction (R14 skeleton) and exposed as
//!   [`env::EnvResolver::login_shells`]; the `shell` domain owns it as `shell.valid` and the
//!   `declaration` layer of `shell.default` (M2.5). `env.PATH` additionally carries the §7.8
//!   `@layers` stack (`os_default`, `package`, `admin`, `user` fish config, `env`) when built
//!   from a [`host::Host`], and `@desc_origin = "derived"` because the daemon `PATH` is the
//!   merged owner's rule.
//! - **`fs`** resolves `~` (segment or quoted `~/…` prefix) to the home directory; kind and
//!   stat facts come from `lstat` — symlinks are not followed: a symlink is kind `file` with
//!   `@desc` naming its target, and a symlinked directory is not listed (`children` empty);
//!   paths that run through a symlinked directory still resolve because the OS follows
//!   intermediate components. `@size`/`@mtime` are the `lstat` numbers (bytes; seconds since the
//!   Unix epoch). `@hash` (blake3, first 16 hex chars) is computed only by
//!   [`Resolver::facets`] when asked.
//! - **`bin`** builds one index at construction: `$PATH` directories in order (canonicalised
//!   and deduplicated by final directory path), entries that `stat` as an executable regular
//!   file (symlinks followed, `+x` bit on Unix); the first hit per name wins. `from_env` appends
//!   `/opt/homebrew/bin` and `/usr/local/bin` when absent (§7.5).
//! - **Optional segments (`?`, §7.2)**: a missing child behind an optional segment resolves to
//!   a kind-less, null-valued cell instead of `E_NOT_FOUND`.
//! - **Epoch**: [`Graph`] holds the `EpochClock` (§9.2 rule 1) and stamps `@epoch` on every
//!   cell it returns (`resolve`, `children`, `facets`); `bump` advances it. M0 has no watcher.

#![deny(missing_docs)]

pub mod bin;
pub mod comp;
pub mod ctx;
pub mod env;
pub mod env_card;
pub mod fs;
pub mod graph;
pub mod host;
pub mod layers;
pub mod models;
pub mod mount;
pub mod nix;
pub mod node;
pub mod planes;
pub mod provider;
pub mod resolver;
pub mod session;
mod shell;
pub mod switches;

pub use bin::BinResolver;
pub use comp::{
    CompResolver, ComponentSource, Membership, MembershipIndex, Recipe, Recipes, SurfaceKind,
    user_recipe_dir,
};
pub use ctx::{
    CtxResolver, HISTORY_CAP, HistoryEntry, ResolutionMethod, ResolvedArgument, SessionState,
    SessionStore, VIA_CD, VIA_GET, VIA_IMPORT, VIA_PUSHD, cd, import, popd, pushd,
    resolve_get_argument,
};
pub use env::EnvResolver;
pub use fs::FsResolver;
pub use graph::{Graph, KNOWN_DOMAINS, PROVIDED_DOMAINS};
pub use host::{AccountShell, Host, PathSource, Platform};
pub use layers::{
    Layer, LayerEntry, LayerPair, PAIR_TABLE, PairEnv, apply_layers, layers_of, siblings,
    siblings_with, winning_entry, winning_layer,
};
pub use models::ModelsResolver;
pub use mount::Mount;
pub use nix::{
    ConfigViewResolver, NIX_PROFILE_BINS, NixHost, NixProbe, SysResolver, profile_bins_for,
};
pub use node::{NodeAnswer, NodeBackend, NodeResolver};
pub use provider::{ProviderResolver, ProviderTable};
pub use resolver::Resolver;
pub use session::SessionResolver;
pub use shell::ShellResolver;
pub use switches::{
    BinSwitchTable, CACHE_ENV_NAME, CORPUS_ENV_NAMES, MACOS_SNAPSHOT, RG_SEED_HELP,
    SWITCH_SCHEMA_VERSION, SwitchRecord, SwitchStore, SwitchValueType, SwitchesIndex, TOP_30,
    infer_value_type, normalize_switch_name, parse_help_text, parse_man_text,
};
