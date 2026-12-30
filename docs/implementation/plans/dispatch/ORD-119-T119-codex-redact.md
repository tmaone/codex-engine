# ORD-119 — T119: `codex-redact` — the shared SecretScrubber (P8 core)

status: queued for the development session · milestone: M2 · refs: M2-DoR D1/D2; spec §19.5
(secrets, C87-5/C87-4), §29.1 (`codex-redact`), §25.2 (scrub before tokenisation); §1.6 P8;
ORD-110…118 style gates

## Goal
The single secret scrubber every later stage passes through: `crates/codex-redact` with
`SecretScrubber` — classification by key name and by value shape, the denylist paths, scrubbing
to `<REDACTED:secret>`, the mask for previews, and a planted-secret test table proving P8 for
the index (a planted secret must never survive into indexed text). No index code yet (T120).

## Scope (allowed paths)
`crates/codex-redact/**` (new crate), root `Cargo.toml` (workspace members), `Cargo.lock`,
this order file, one line in `plans/NEXT-STEPS.md`. Dependency: `regex = "1"` (already in the
workspace) only; no `unsafe`.

## What to build

- **Crate `codex-redact`** (`lib.rs`, `scrubber.rs`, `patterns.rs`, tests):
  - `pub struct SecretScrubber` (constructed once, reusable, `Send + Sync`), with:
    - `scrub(&self, text: &str) -> ScrubOutcome { text: String, found: bool }` — every match is
      replaced by `<REDACTED:secret>` (exact literal), multiple matches handled, text with no
      match returned unchanged and `found = false`;
    - `contains_secret(&self, text: &str) -> bool`;
    - `is_secret_key(&self, key: &str) -> bool` — by key name (case-insensitive suffix or
      segment): `*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`, `PASSWD`, `PRIVATE_KEY`, `AUTH`,
      `*_CREDENTIALS`, `API_KEY`, `ACCESS_KEY`, `SECRET_KEY` — record the final list;
    - `looks_like_secret_value(&self, value: &str) -> bool` — by value shape: PEM blocks
      (`-----BEGIN … PRIVATE KEY-----` … `-----END`), `sk-…` (OpenAI/Stripe style), `ghp_…` /
      `gho_…` / `github_pat_…`, `AKIA[0-9A-Z]{16}`, `xox[baprs]-…`, `Bearer <token>`, JWTs
      (`eyJ… . eyJ… . …`), and long base64/hex runs (choose a threshold and document it — e.g.
      ≥ 32 chars of base64/hex with the character-class check; **decide the hash exemption**:
      a 64-hex blake3 value that is our own `hash` field is never text in the index (the indexer
      keeps hashes in a fast field), so a 64-hex value inside text is treated as a secret shape;
      record this);
    - `mask_preview(&self, value: &str) -> String` — the card preview for a `@secret` cell:
      `••••••` (or a masked form that keeps a short prefix for non-secret-looking values —
      record the rule; spec §19.5 shows `sk-…` → `••••••`);
    - `is_secret_path(&self, path: &Path) -> Option<&'static str>` — the §19.5 denylist by path
      component/name: `.netrc`, `.pgpass`, `*.pem`, `*.key`, `id_*` (id_rsa, id_ed25519,
      id_ecdsa, id_dsa…), `.aws/credentials`, `.docker/config.json`, `kubeconfig`, `*.kdbx` —
      returns the reason (e.g. `"denylist: .netrc"`).
  - **Regex hygiene**: anchored/precise patterns, no nested quantifiers that backtrack on long
    inputs; a 1 MB adversarial input test (a long run of `A`s, of `=`, of hex) must finish in
    well under a second and never panic; unicode-safe slicing (char boundaries) — tests with
    non-ASCII around a match.
  - **Tests** (`crates/codex-redact/tests/p8.rs`): positive table (every shape + every denylist
    path + key-name classification), negative table (normal config text: paths, version
    numbers, URLs, emails, short tokens, 16-hex ids, a sentence containing "key" but not a
    secret value → NOT flagged; record the false-positive cases you accepted), scrub
    idempotence (scrubbing twice = same), `contains_secret` agrees with `scrub().found`,
    multi-match, mask rule, and a `planted_secrets_are_scrubbed` test that embeds one secret of
    each shape in a realistic fish/JSON/TOML snippet and asserts no planted value survives in
    the scrubbed text (the P8 assertion T124 will reuse against the index).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (551 prior tests unchanged); the new crate has no `unsafe`, no `unwrap`/`expect` in
library code; `## ACK` / `## RESULT` (the final pattern list, thresholds, hash exemption, mask
rule, false-positive decisions); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `5e2ef29` (M1.5 sign-off) — 551 tests green;
workspace crates: codex-proto, codex-graph, codex-formats, codex-write, codex-lang, codex-cli;
CI runs ubuntu + macOS + docs.

## ACK
