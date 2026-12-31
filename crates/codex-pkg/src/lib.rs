//! `codex-pkg` — package catalogues: the normalised record, manager ingests, the cache store,
//! refresh job and the `pkg` domain (§13.1, §13.5, §13.9; M8.0-DoR D1/D5/D9; ORD-143).
//!
//! Five managers are ingested from their own index formats — Homebrew v2 JSON (formulae +
//! casks), the Nix meta map, Debian `Packages`, Arch sync-db `desc`, Alpine `APKINDEX`.
//! A compact deterministic slice of each is embedded from repo-root `seed/pkg/sources/`
//! (built/checked by `harvest/seed/build_pkg_seed.py`) so a fresh clone has a working
//! catalogue. `codex pkg refresh` reads the host (Homebrew command, host index files) and
//! writes `<cache>/pkg/<manager>.json` atomically; queries read the store only — no process
//! spawn, no network. A manager not present is reported, never an error.

#![deny(missing_docs)]

pub mod capability;
pub mod classify;
pub mod domain;
pub mod ingest;
pub mod nix;
pub mod popularity;
pub mod rank;
pub mod record;
pub mod refresh;
pub mod search;
pub mod seed;
pub mod store;

pub use capability::{CapabilityResolver, candidates};
pub use classify::{
    Capability, Classification, VOCABULARY_JSON, Vocabulary, apply_categories, capability_ids,
    classify, classify_record, has_capability, vocabulary,
};
pub use domain::PkgResolver;
pub use nix::{
    CounterOffer, LastRun, META_SCHEMA_VERSION, NIX_SWEEP_JOB, NIX_SWEEP_TIMEOUT, NixMetaCache,
    NixMetaRecord, NixOptionRecord, NixSweepReport, NixWrite, OptionParser, SWEEP_PLATFORM,
    SweepRunner, ingest_option_records, installer_status, meta_cache_path, options_cache_dir,
    parse_option_json, parse_option_module, parse_option_modules, parse_writes, update_last_run,
};
pub use popularity::{
    BREW_METRIC, BREW_SOURCE, BREW_WINDOW, NORMALISATION_FORMULA, normalised_score, provenance_date,
};
pub use rank::{
    DEFAULT_WEIGHTS, INPUT_NAMES, LicenceClass, RankedCandidate, rank_candidates, rank_record,
};
pub use record::{CatalogueRecord, Manager, Popularity, normalised};
pub use refresh::{
    HostRunner, JobLock, ManagerFetch, ManagerRefresh, REFRESH_JOB, RefreshReport, RefreshRunner,
    refresh, utc_now_iso8601,
};
pub use search::{
    CATEGORY_TAG_WEIGHT, DefaultManager, DefaultManagerCell, NAME_EXACT_WEIGHT, SearchRequest,
    SearchResponse, normalise_fit_scores, search, text_match_score, tokenise_query,
};
pub use seed::{EMBEDDED_PROVENANCE_JSON, Seed};
pub use store::{Catalogue, ManagerStore, SCHEMA_VERSION, Store, cache_root_from_env, sha256_hex};
