//! `codex-proto` — values, cells, facets, epochs, errors (§7.1, §7.2, §7.4, §7.9, §17.3, §29.1).
//!
//! M0 deliverable D2 fills this crate (T2): the `Value`/`DataValue` split of §7.1, the `Cell`
//! record, the §7.2 cell-path parser, the §7.4 facet set (null-with-reason for uncomputable
//! facets, R10), the `Epoch` counter and the stable error codes of §17.3.
