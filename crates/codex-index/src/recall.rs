//! T123 recall engine: query-shape routing, fuzzy + lexical stages, merge, file collapse and
//! §25.1 card assembly.
//!
//! Routing (Auto): `LiteralPath` → exact dictionary/`cell_path_exact` lookup only;
//! `PathPrefix` → fuzzy restricted by prefix; `NameIsh` → lexical **and** fuzzy merged by
//! `cell_path`; `NaturalLanguage` → lexical; `FlagLookup` → lexical (M2 fallback; the flag seed
//! is M6). Explicit `RecallRoute::Fuzzy` is dictionary-only and `RecallRoute::Lexical` is BM25
//! only, used by T124's per-gate measurement. There is no semantic route in M2.
//!
//! Merge rule (NameIsh): union by `cell_path`, keeping the better stage rank; equal ranks break
//! by higher score, then shorter `cell_path` (Unicode scalar count), then lexicographic. The
//! winning route is the card's `match` (`Fuzzy` or `Lexical`); `Hybrid` is reserved for M3
//! semantic fusion and never produced here.
//!
//! Collapse rule: hits whose `source` is a file anchor (`<path>:<line>:<col>`, the two trailing
//! numeric components stripped) are grouped by that file; a group with more than 3 hits becomes
//! one card — its top-ranked hit — with `more = Some(group_len - 1)` (5 matching cells under one
//! file → one card, `more: 4`). Groups of ≤3 and non-file sources (env/bin/fs) are untouched.
//! `total` is the number of unique merged cell paths before file collapse and before the limit
//! truncation (so the 5-cell collapse gives `total = 5`, `cards.len() = 1`).
//!
//! Card assembly caps `value_preview` at 80 Unicode scalar values (79 + `…`), generates `hint`
//! per domain, sets `stale = false`, and ranks the final cards 1..n after collapse/limit.
//! Empty/whitespace queries are `E_VALIDATION` ("empty query"); an absent index is
//! `E_NOT_FOUND` with the `codex index rebuild` hint; a schema-version mismatch is
//! `E_INDEX_VERSION`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};
use tantivy::collector::TopDocs;
use tantivy::query::TermQuery;
use tantivy::schema::{IndexRecordOption, Term, Value as TantivyValue};
use tantivy::{Index, IndexReader, TantivyDocument};

use crate::card::{Card, MatchKind};
use crate::dict::PathDictionary;
use crate::fuzzy::{fuzzy_match, fuzzy_match_filtered};
use crate::layout::IndexLayout;
use crate::lexical::{LexicalHit, lexical_search_scored};
use crate::query::{QueryShape, classify};
use crate::schema::domain_of;
use crate::schema::{SCHEMA_VERSION, SchemaFields, fields_of};

/// Default recall limit when [`RecallOptions::default`] is used.
pub const DEFAULT_RECALL_LIMIT: usize = 10;
/// Alias for [`DEFAULT_RECALL_LIMIT`].
pub const DEFAULT_LIMIT: usize = DEFAULT_RECALL_LIMIT;
/// Maximum Unicode scalar values in a recall card's `value_preview` (79 + `…` when cut).
pub const RECALL_PREVIEW_MAX_CHARS: usize = 80;
/// A file group collapses only when it has **more than** this many hits.
pub const COLLAPSE_THRESHOLD: usize = 3;

/// The recall route selector. Semantic routing is M3 and not a variant here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecallRoute {
    /// Classify the query by shape and route automatically (the default).
    #[default]
    Auto,
    /// Override: dictionary/nucleo fuzzy only (also returns an exact dictionary hit).
    Fuzzy,
    /// Override: tantivy BM25 lexical only.
    Lexical,
}

/// Which stage(s) fired for a query, recorded for the eval harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteTaken {
    /// Exact literal-path lookup (dictionary hit, no search).
    Literal,
    /// Nucleo fuzzy stage over the path dictionary.
    Fuzzy,
    /// Tantivy lexical stage (BM25F).
    Lexical,
}

impl RouteTaken {
    /// The wire/string name (`literal`, `fuzzy`, `lexical`).
    pub const fn as_str(self) -> &'static str {
        match self {
            RouteTaken::Literal => "literal",
            RouteTaken::Fuzzy => "fuzzy",
            RouteTaken::Lexical => "lexical",
        }
    }
}

/// Options for [`recall`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecallOptions {
    /// Maximum number of cards returned after merge/collapse (default 10).
    pub limit: usize,
    /// The route selector (default [`RecallRoute::Auto`]).
    pub route: RecallRoute,
}

impl Default for RecallOptions {
    fn default() -> Self {
        Self {
            limit: DEFAULT_RECALL_LIMIT,
            route: RecallRoute::Auto,
        }
    }
}

impl From<&RecallOptions> for RecallOptions {
    fn from(options: &RecallOptions) -> Self {
        *options
    }
}

impl RecallOptions {
    /// Options with the default limit (10) and [`RecallRoute::Auto`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the limit.
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// Set the route.
    pub fn with_route(mut self, route: RecallRoute) -> Self {
        self.route = route;
        self
    }
}

/// The result of [`recall`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecallResult {
    /// Final cards (ranked 1..n after merge/collapse/limit).
    pub cards: Vec<Card>,
    /// Stages that fired for this query, in execution order.
    pub route_used: Vec<RouteTaken>,
    /// Number of unique merged cell-path hits before file collapse and before the limit
    /// truncation.
    pub total: usize,
}

/// Recall cards for `query` against the index at `layout`.
///
/// `options` accepts `RecallOptions` or `&RecallOptions` (default limit 10, route `Auto`).
pub fn recall<O: Into<RecallOptions>>(
    layout: &IndexLayout,
    query: &str,
    options: O,
) -> Result<RecallResult, CodexError> {
    recall_internal(layout, query, options.into(), None)
}

/// Recall filtered by an allowed-path predicate (MCP scope + agent roots).
///
/// The predicate is applied inside the fuzzy and lexical stages **before** their
/// `limit` truncation and before merge/collapse, so an agent's `limit` is spent only on
/// allowed cards and host-side ranking cannot starve an in-root match. `total` is the number
/// of allowed merged candidates before collapse/limit. Ranking and tie-break are the same
/// deterministic rules as [`recall`].
pub fn recall_filtered<O: Into<RecallOptions>>(
    layout: &IndexLayout,
    query: &str,
    options: O,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<RecallResult, CodexError> {
    recall_internal(layout, query, options.into(), Some(allowed))
}

fn recall_internal(
    layout: &IndexLayout,
    query: &str,
    options: RecallOptions,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Result<RecallResult, CodexError> {
    let _meta = layout.load_meta_checked()?;
    if query.trim().is_empty() {
        return Err(validation("empty query"));
    }
    if options.limit == 0 {
        return Ok(RecallResult {
            cards: Vec::new(),
            route_used: Vec::new(),
            total: 0,
        });
    }
    let dictionary = load_dictionary(layout)?;
    let mut route_used: Vec<RouteTaken> = Vec::new();
    // Shell-view convenience: `shell.fish.config.<key>` etc. are accepted address aliases over
    // the canonical `config."<file>".<key>` cells. Only used when the query is not itself a
    // dictionary entry, so an index with explicit shell paths behaves unchanged.
    let shell_exact = if dictionary.contains(query) {
        None
    } else {
        resolve_shell_exact(&dictionary, query)
    };
    let candidates = match options.route {
        RecallRoute::Fuzzy => {
            route_used.push(RouteTaken::Fuzzy);
            let mut candidates =
                fuzzy_candidates(layout, &dictionary, query, options.limit, allowed)?;
            if candidates.is_empty() {
                candidates = shell_candidates(layout, &dictionary, query, options.limit, allowed)?;
            }
            candidates
        }
        RecallRoute::Lexical => {
            route_used.push(RouteTaken::Lexical);
            lexical_candidates(layout, query, options.limit, allowed)?
        }
        RecallRoute::Auto => {
            if let Some((alias, canonical)) = &shell_exact {
                route_used.push(RouteTaken::Literal);
                literal_candidates(layout, canonical, Some(alias), allowed)?
            } else {
                match classify(query, &dictionary) {
                    QueryShape::LiteralPath => {
                        route_used.push(RouteTaken::Literal);
                        literal_candidates(layout, query, None, allowed)?
                    }
                    QueryShape::PathPrefix => {
                        route_used.push(RouteTaken::Fuzzy);
                        let mut candidates =
                            fuzzy_candidates(layout, &dictionary, query, options.limit, allowed)?;
                        if candidates.is_empty() {
                            candidates = shell_candidates(
                                layout,
                                &dictionary,
                                query,
                                options.limit,
                                allowed,
                            )?;
                        }
                        candidates
                    }
                    QueryShape::NameIsh => {
                        route_used.push(RouteTaken::Lexical);
                        route_used.push(RouteTaken::Fuzzy);
                        let lexical = lexical_candidates(layout, query, options.limit, allowed)?;
                        let fuzzy =
                            fuzzy_candidates(layout, &dictionary, query, options.limit, allowed)?;
                        merge_candidates(lexical.into_iter().chain(fuzzy).collect())
                    }
                    QueryShape::NaturalLanguage => {
                        route_used.push(RouteTaken::Lexical);
                        lexical_candidates(layout, query, options.limit, allowed)?
                    }
                    QueryShape::FlagLookup | QueryShape::PackageIntent => {
                        // FlagLookup is the M2 lexical fallback (the seed is M6);
                        // PackageIntent is never produced by classify in M2.
                        route_used.push(RouteTaken::Lexical);
                        lexical_candidates(layout, query, options.limit, allowed)?
                    }
                }
            }
        }
    };
    let total = candidates.len();
    let mut cards: Vec<Card> = collapse_candidates(candidates)
        .into_iter()
        .take(options.limit)
        .collect();
    for (index, card) in cards.iter_mut().enumerate() {
        card.rank = (index + 1) as u32;
    }
    Ok(RecallResult {
        cards,
        route_used,
        total,
    })
}

/// Exact-path lookup: the §25.1 card for `cell_path`, or `None` when it is not indexed.
///
/// Uses the raw-tokenizer `cell_path_exact` field (schema version 2); the returned card has
/// `rank = 1`, `match = fuzzy`, an 80-char preview cap and the generated hint. A shell-view
/// fish alias (`shell.fish.config.<key>`, …) falls back to the canonical `config."<file>".<key>`
/// cell when the alias itself is not indexed, and the returned card carries the alias path.
pub fn card_for_path(layout: &IndexLayout, cell_path: &str) -> Result<Option<Card>, CodexError> {
    let index = open_index(layout)?;
    if cell_path.is_empty() {
        return Ok(None);
    }
    let mut cards = cards_for_paths_with(&index, std::slice::from_ref(&cell_path.to_string()))?;
    if let Some(card) = cards.pop().flatten() {
        return Ok(Some(card));
    }
    if let Ok(dictionary) = load_dictionary(layout)
        && let Some((_alias, canonical)) = resolve_shell_exact(&dictionary, cell_path)
    {
        let canonical_cards = cards_for_paths_with(&index, std::slice::from_ref(&canonical))?;
        if let Some(mut card) = canonical_cards.into_iter().next().flatten() {
            card.cell_path = cell_path.to_string();
            return Ok(Some(prepare_card(card, MatchKind::Fuzzy, 1)));
        }
    }
    Ok(None)
}

/// The generated card hint for a cell path, by domain (a string for a human/model; never
/// executed by the engine).
///
/// | domain | template |
/// |---|---|
/// | `config`, `shell` | `codex get <cell_path> · codex set <cell_path> = …` |
/// | `fn` | `call <cell_path>(…)` |
/// | `env` | `codex get <cell_path>` (paths are already `env.<KEY>`) |
/// | `bin`, `fs`, other | `codex get <cell_path>` |
pub fn hint_for(cell_path: &str) -> String {
    let domain = domain_of(cell_path);
    match domain.as_str() {
        "config" | "shell" => format!("codex get {cell_path} · codex set {cell_path} = …"),
        "fn" => format!("call {cell_path}(…)"),
        _ => format!("codex get {cell_path}"),
    }
}

struct RecallIndex {
    fields: SchemaFields,
    reader: IndexReader,
    _index: Index,
}

impl RecallIndex {
    fn searcher(&self) -> tantivy::Searcher {
        self.reader.searcher()
    }
}

fn open_index(layout: &IndexLayout) -> Result<RecallIndex, CodexError> {
    let _meta = layout.load_meta_checked()?;
    let tantivy_dir = layout.tantivy_dir();
    let index = Index::open_in_dir(&tantivy_dir).map_err(|error| {
        if !tantivy_dir.exists() {
            layout.not_found()
        } else {
            index_error(format!(
                "cannot open the tantivy index at `{}`: {error}",
                tantivy_dir.display()
            ))
        }
    })?;
    let schema = index.schema();
    let fields = fields_of(&schema).ok_or_else(|| index_version_error(layout))?;
    let reader = index
        .reader()
        .map_err(|error| index_error(format!("cannot open the index reader: {error}")))?;
    Ok(RecallIndex {
        fields,
        reader,
        _index: index,
    })
}

#[derive(Debug, Clone)]
struct Candidate {
    card: Card,
    rank: usize,
    score: f64,
}

impl Candidate {
    fn from_card(card: Card, route: RouteTaken, rank: usize, score: f64) -> Self {
        let match_kind = match route {
            RouteTaken::Lexical => MatchKind::Lexical,
            RouteTaken::Fuzzy | RouteTaken::Literal => MatchKind::Fuzzy,
        };
        let card = prepare_card(card, match_kind, rank);
        Self { card, rank, score }
    }
}

fn prepare_card(mut card: Card, match_kind: MatchKind, rank: usize) -> Card {
    card.rank = rank as u32;
    card.match_kind = match_kind;
    card.value_preview = cap_recall_preview(&card.value_preview);
    card.hint = hint_for(&card.cell_path);
    card.stale = false;
    card.more = None;
    card
}

fn cap_recall_preview(text: &str) -> String {
    if text.chars().count() <= RECALL_PREVIEW_MAX_CHARS {
        return text.to_string();
    }
    let mut out: String = text
        .chars()
        .take(RECALL_PREVIEW_MAX_CHARS.saturating_sub(1))
        .collect();
    out.push('…');
    out
}

pub(crate) fn load_dictionary(layout: &IndexLayout) -> Result<PathDictionary, CodexError> {
    let path = layout.dict_path();
    PathDictionary::read(&path).map_err(|error| {
        if error.code() == ErrorCode::NotFound {
            layout.not_found()
        } else {
            error
        }
    })
}

fn literal_candidates(
    layout: &IndexLayout,
    canonical_query: &str,
    display_alias: Option<&str>,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Result<Vec<Candidate>, CodexError> {
    let index = open_index(layout)?;
    let cards = cards_for_paths_with(&index, std::slice::from_ref(&canonical_query.to_string()))?;
    let mut candidates = Vec::new();
    for mut card in cards.into_iter().flatten() {
        if let Some(alias) = display_alias {
            card.cell_path = alias.to_string();
        }
        if allowed.is_some_and(|allowed| !allowed(&card.cell_path)) {
            continue;
        }
        candidates.push(Candidate::from_card(card, RouteTaken::Literal, 1, f64::MAX));
    }
    Ok(candidates)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShellAlias {
    alias: String,
    canonical: String,
}

/// Parse a canonical config cell (`config."<file>".<suffix>`) into `(file, suffix)`.
fn parse_config_cell(cell_path: &str) -> Option<(String, String)> {
    let rest = cell_path.strip_prefix("config.\"")?;
    let mut escaped = false;
    let mut closing = None;
    for (index, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => {
                closing = Some(index);
                break;
            }
            _ => {}
        }
    }
    let closing = closing?;
    let file = rest[..closing].to_string();
    let suffix = rest[closing + 1..].strip_prefix('.')?;
    if file.is_empty() || suffix.is_empty() {
        return None;
    }
    Some((file, suffix.to_string()))
}

fn primary_shell_alias(file: &str, suffix: &str) -> Option<String> {
    let path = Path::new(file);
    let name = path.file_name()?.to_str()?;
    if name == "config.fish" {
        if let Some(rest) = suffix.strip_prefix("functions.") {
            return Some(format!("shell.fish.functions.{rest}"));
        }
        if let Some(rest) = suffix.strip_prefix("abbreviations.") {
            return Some(format!("shell.fish.abbreviations.{rest}"));
        }
        return Some(format!("shell.fish.config.{suffix}"));
    }
    if name.ends_with(".fish")
        && path
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|parent| parent.to_str())
            == Some("conf.d")
    {
        let stem = name.strip_suffix(".fish")?;
        return Some(format!("shell.fish.confd.{stem}.{suffix}"));
    }
    None
}

fn shell_alias_entries(dictionary: &PathDictionary) -> Vec<ShellAlias> {
    let mut entries = Vec::new();
    for path in dictionary.as_slice() {
        if let Some((file, suffix)) = parse_config_cell(path)
            && let Some(alias) = primary_shell_alias(&file, &suffix)
            && alias != *path
        {
            entries.push(ShellAlias {
                alias,
                canonical: path.clone(),
            });
        }
    }
    entries
}

/// Resolve an exact shell-view alias (`shell.fish.config.PATH`, `shell.fish.functions.<name>`,
/// `shell.fish.confd.<name>.<key>`, and the §24.1 `paths` alias for `PATH`) to
/// `(alias, canonical)`. Ties over multiple fish files pick the lexicographically first path.
fn resolve_shell_exact(dictionary: &PathDictionary, query: &str) -> Option<(String, String)> {
    let entries = shell_alias_entries(dictionary);
    for entry in &entries {
        if entry.alias == query {
            return Some((entry.alias.clone(), entry.canonical.clone()));
        }
        if entry.alias == "shell.fish.config.PATH" && query == "shell.fish.config.paths" {
            return Some((query.to_string(), entry.canonical.clone()));
        }
    }
    None
}

/// Shell-view fallback for a path-prefix query: fuzzy-match over the synthesized fish alias
/// dictionary, then resolve each aliased hit back to its canonical indexed card.
fn shell_candidates(
    layout: &IndexLayout,
    dictionary: &PathDictionary,
    query: &str,
    limit: usize,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Result<Vec<Candidate>, CodexError> {
    if !query.starts_with("shell.fish.") {
        return Ok(Vec::new());
    }
    let mut alias_to_canonical: BTreeMap<String, String> = BTreeMap::new();
    for entry in shell_alias_entries(dictionary) {
        alias_to_canonical
            .entry(entry.alias)
            .or_insert(entry.canonical);
    }
    if alias_to_canonical.is_empty() {
        return Ok(Vec::new());
    }
    let alias_dict = PathDictionary::from_paths(alias_to_canonical.keys().cloned());
    let hits = match allowed {
        Some(allowed) => fuzzy_match_filtered(&alias_dict, query, limit, allowed),
        None => fuzzy_match(&alias_dict, query, limit),
    };
    if hits.is_empty() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<String> = Vec::with_capacity(hits.len());
    let mut aliases: Vec<String> = Vec::with_capacity(hits.len());
    let mut scores: Vec<f64> = Vec::with_capacity(hits.len());
    let mut ranks: Vec<usize> = Vec::with_capacity(hits.len());
    for (index, hit) in hits.into_iter().enumerate() {
        if let Some(canonical) = alias_to_canonical.get(&hit.path) {
            paths.push(canonical.clone());
            aliases.push(hit.path);
            scores.push(f64::from(hit.score));
            ranks.push(index + 1);
        }
    }
    let index = open_index(layout)?;
    let cards = cards_for_paths_with(&index, &paths)?;
    let mut candidates = Vec::new();
    for (((maybe_card, alias), score), rank) in
        cards.into_iter().zip(aliases).zip(scores).zip(ranks)
    {
        if let Some(mut card) = maybe_card {
            card.cell_path = alias;
            candidates.push(Candidate::from_card(card, RouteTaken::Fuzzy, rank, score));
        }
    }
    Ok(candidates)
}

fn lexical_candidates(
    layout: &IndexLayout,
    query: &str,
    limit: usize,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Result<Vec<Candidate>, CodexError> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    // Lexical top-k is computed by tantivy; with an allowed predicate, grow the fetch window
    // until we have `limit` allowed hits or the search is exhausted. This keeps the predicate
    // ahead of the limit cut without ever returning disallowed cards or spending the limit on
    // them.
    let mut fetch = limit;
    loop {
        let hits = lexical_search_scored(layout, query, fetch)?;
        let exhausted = hits.len() < fetch;
        let filtered: Vec<LexicalHit> = match allowed {
            Some(allowed) => hits
                .into_iter()
                .filter(|hit| allowed(&hit.card.cell_path))
                .collect(),
            None => hits,
        };
        if filtered.len() >= limit || exhausted {
            return Ok(filtered
                .into_iter()
                .take(limit)
                .enumerate()
                .map(|(index, hit)| {
                    let rank = index + 1;
                    Candidate::from_card(hit.card, RouteTaken::Lexical, rank, f64::from(hit.score))
                })
                .collect());
        }
        let next = fetch.saturating_mul(2);
        if next <= fetch {
            return Ok(Vec::new());
        }
        fetch = next;
    }
}

fn fuzzy_candidates(
    layout: &IndexLayout,
    dictionary: &PathDictionary,
    query: &str,
    limit: usize,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Result<Vec<Candidate>, CodexError> {
    let hits = match allowed {
        Some(allowed) => fuzzy_match_filtered(dictionary, query, limit, allowed),
        None => fuzzy_match(dictionary, query, limit),
    };
    if hits.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<String> = hits.iter().map(|hit| hit.path.clone()).collect();
    let index = open_index(layout)?;
    let cards = cards_for_paths_with(&index, &paths)?;
    let mut candidates = Vec::new();
    for (index, (hit, maybe_card)) in hits.into_iter().zip(cards).enumerate() {
        if let Some(card) = maybe_card {
            candidates.push(Candidate::from_card(
                card,
                RouteTaken::Fuzzy,
                index + 1,
                f64::from(hit.score),
            ));
        }
    }
    Ok(candidates)
}

fn cards_for_paths_with(
    index: &RecallIndex,
    paths: &[String],
) -> Result<Vec<Option<Card>>, CodexError> {
    let searcher = index.searcher();
    let mut cards = Vec::with_capacity(paths.len());
    for path in paths {
        if path.is_empty() {
            cards.push(None);
            continue;
        }
        let term = Term::from_field_text(index.fields.cell_path_exact, path);
        let query = TermQuery::new(term, IndexRecordOption::Basic);
        let top = searcher
            .search(&query, &TopDocs::with_limit(1).order_by_score())
            .map_err(|error| index_error(format!("exact-path lookup failed: {error}")))?;
        let Some((_score, address)) = top.first().copied() else {
            cards.push(None);
            continue;
        };
        let document: TantivyDocument = searcher
            .doc(address)
            .map_err(|error| index_error(format!("cannot read a stored document: {error}")))?;
        cards.push(Some(card_from_document(
            &document,
            &index.fields,
            MatchKind::Fuzzy,
        )));
    }
    Ok(cards)
}

fn card_from_document(document: &TantivyDocument, fields: &SchemaFields, kind: MatchKind) -> Card {
    let ops_json = stored_text(document, fields.ops);
    let ops: Vec<String> = serde_json::from_str(&ops_json).unwrap_or_default();
    let cell_path = stored_text(document, fields.cell_path);
    let tier = stored_u64(document, fields.tier).min(u64::from(u8::MAX)) as u8;
    let epoch = stored_u64(document, fields.epoch);
    let preview = cap_recall_preview(&stored_text(document, fields.value_preview));
    let hint = hint_for(&cell_path);
    Card {
        rank: 1,
        match_kind: kind,
        cell_path,
        tier,
        kind: stored_text(document, fields.kind),
        value_preview: preview,
        value_type: stored_text(document, fields.value_type),
        source: stored_text(document, fields.source),
        hash: stored_text(document, fields.hash_short),
        desc: stored_text(document, fields.desc),
        desc_origin: stored_text(document, fields.desc_origin),
        ops,
        hint,
        stale: false,
        epoch,
        more: None,
    }
}

fn merge_candidates(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let mut best: BTreeMap<String, Candidate> = BTreeMap::new();
    for candidate in candidates {
        let key = candidate.card.cell_path.clone();
        match best.get(&key) {
            Some(existing) if compare_candidates(&candidate, existing) != Ordering::Less => {}
            _ => {
                best.insert(key, candidate);
            }
        }
    }
    let mut merged: Vec<Candidate> = best.into_values().collect();
    merged.sort_by(compare_candidates);
    merged
}

fn compare_candidates(a: &Candidate, b: &Candidate) -> Ordering {
    a.rank
        .cmp(&b.rank)
        .then_with(|| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal))
        .then_with(|| {
            a.card
                .cell_path
                .chars()
                .count()
                .cmp(&b.card.cell_path.chars().count())
        })
        .then_with(|| a.card.cell_path.cmp(&b.card.cell_path))
}

fn collapse_candidates(candidates: Vec<Candidate>) -> Vec<Card> {
    let mut group_sizes: BTreeMap<String, usize> = BTreeMap::new();
    for candidate in &candidates {
        if let Some(file) = source_file_key(&candidate.card.source) {
            *group_sizes.entry(file).or_insert(0) += 1;
        }
    }
    let mut emitted_groups: BTreeSet<String> = BTreeSet::new();
    let mut cards = Vec::new();
    for candidate in candidates {
        let mut card = candidate.card;
        if let Some(file) = source_file_key(&card.source) {
            let group_size = group_sizes.get(&file).copied().unwrap_or(0);
            if group_size > COLLAPSE_THRESHOLD {
                if emitted_groups.insert(file) {
                    card.more = Some(group_size - 1);
                    cards.push(card);
                }
                continue;
            }
        }
        cards.push(card);
    }
    cards
}

/// The file part of a source anchor `<path>:<line>:<col>` (or `<path>:<line>`), or a plain
/// path-like source; `None` for origin labels such as `env`, `bin`, `fs` and anything that does
/// not look like a file.
fn source_file_key(source: &str) -> Option<String> {
    let trimmed = source.trim();
    if trimmed.is_empty() || matches!(trimmed, "env" | "bin" | "fs") {
        return None;
    }
    if let Some(file) = strip_source_anchor(trimmed) {
        return looks_like_file_path(file).then(|| file.to_string());
    }
    looks_like_file_path(trimmed).then(|| trimmed.to_string())
}

fn strip_source_anchor(source: &str) -> Option<&str> {
    let is_number = |part: &str| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit());
    if let Some((before_col, col)) = source.rsplit_once(':')
        && is_number(col)
        && let Some((file, line)) = before_col.rsplit_once(':')
        && is_number(line)
        && !file.is_empty()
    {
        return Some(file);
    }
    if let Some((file, line)) = source.rsplit_once(':')
        && is_number(line)
        && !file.is_empty()
    {
        return Some(file);
    }
    None
}

fn looks_like_file_path(text: &str) -> bool {
    if text.starts_with('/') || text.starts_with('~') || text.contains('/') || text.contains('\\') {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    [
        ".fish", ".toml", ".json", ".codex", ".yaml", ".yml", ".ini", ".conf",
    ]
    .iter()
    .any(|extension| lower.ends_with(extension))
}

fn stored_text(document: &TantivyDocument, field: tantivy::schema::Field) -> String {
    document
        .get_first(field)
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
}

fn stored_u64(document: &TantivyDocument, field: tantivy::schema::Field) -> u64 {
    document
        .get_first(field)
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
}

fn validation(message: &str) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

fn index_error(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Unavailable, message))
}

fn index_version_error(layout: &IndexLayout) -> CodexError {
    CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::IndexVersion,
            format!(
                "the index at `{}` does not have the expected lexical schema \
                 (expected schema version {SCHEMA_VERSION}); rebuild the index",
                layout.index_root().display()
            ),
        )
        .with_path(layout.index_root().display().to_string())
        .with_hint("run `codex index rebuild`"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_cap_80_and_source_file_key() {
        let long = "é".repeat(200);
        let capped = cap_recall_preview(&long);
        assert_eq!(capped.chars().count(), RECALL_PREVIEW_MAX_CHARS);
        assert!(capped.ends_with('…'));
        assert_eq!(cap_recall_preview("short"), "short");

        assert_eq!(
            source_file_key("/tmp/config.toml:8:1").as_deref(),
            Some("/tmp/config.toml")
        );
        assert_eq!(
            source_file_key("/tmp/a:b.toml:12:3").as_deref(),
            Some("/tmp/a:b.toml")
        );
        assert_eq!(source_file_key("env"), None);
        assert_eq!(source_file_key("bin"), None);
        assert_eq!(source_file_key("fs"), None);
        assert_eq!(
            source_file_key("/tmp/no-anchor"),
            Some("/tmp/no-anchor".to_string())
        );
        assert_eq!(
            source_file_key("/tmp/a.toml"),
            Some("/tmp/a.toml".to_string())
        );
        assert_eq!(
            source_file_key("/tmp/a.toml:12").as_deref(),
            Some("/tmp/a.toml")
        );
        assert_eq!(
            source_file_key("config.toml"),
            Some("config.toml".to_string())
        );
    }

    #[test]
    fn hint_table_by_domain() {
        assert_eq!(
            hint_for("config.\"/tmp/config.toml\".daemon.port"),
            "codex get config.\"/tmp/config.toml\".daemon.port · codex set config.\"/tmp/config.toml\".daemon.port = …"
        );
        assert_eq!(hint_for("env.PATH"), "codex get env.PATH");
        assert_eq!(
            hint_for("fn.user.files.markdowns"),
            "call fn.user.files.markdowns(…)"
        );
        assert_eq!(hint_for("bin.git"), "codex get bin.git");
        assert_eq!(hint_for("fs.\"/tmp/a.txt\""), "codex get fs.\"/tmp/a.txt\"");
    }
}
