//! `codex-dev` — the dev domain (M7.5; ORD-154; spec §12.0–§12.10).
//!
//! `dev` is a root domain with subdomains (`dev.lang.<id>`, `dev.build`, `dev.db`, `dev.web`,
//! `dev.data`, `dev.docs`, `dev.shell`, `dev.edit`, `dev.files.<type>`, `dev.lsp`, `dev.pkg`)
//! whose toolsets are TOML data with a default and an optional list; `dev.lang.<id>` carries the
//! fixed §12.4 toolchain row; `dev.files.<type>` is a structure view over the `fs` node; `dev.db`
//! installs its whole default set on the first SQL query; and `container` is its own root domain
//! whose mutations go through the write gate. No network, no model.

#![allow(clippy::module_name_repetitions)]

pub mod container;
pub mod db;
pub mod model;
pub mod resolver;
pub mod views;

pub use container::{READ_FIELDS, RUNTIMES, WRITE_OPS};
pub use db::{
    DbOutcome, DbState, DbToolState, EnsureRow, baseline_plan, ensure_default_set, ensure_plan,
    query,
};
pub use model::{
    DevModel, LangRow, SUBDOMOMAIN_FAMILY, Tier, Toolset, agent_transforms, os_dev_baseline,
    pep668_answer, platform_name, tree_json,
};
pub use resolver::{ContainerResolver, DevResolver};
pub use views::{VIEW_TYPES, view, view_fields};
