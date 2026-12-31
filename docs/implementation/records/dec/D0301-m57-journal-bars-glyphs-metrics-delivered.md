---
id: "D301"
type: "dec"
title: "M5.7 journal, glyphs, metrics delivered: codex-journal (8 KiB fixed card slot, append-only JSONL records with BLAKE3 chain, footer {end,records,digest}, tolerant reader, catalog.jsonl, bounded preamble, echo with the single scrubber), codex-tui glyph/border tokens, @hist rings, 3 metric widgets (cpu/mem 1 Hz, disk io 5 s because sysinfo IO costs 6–12 ms), sessions find section, session view, ASCII profile, codex session verbs"
status: "agreed"
defined_in: "M5.7"
reason: "ORD-163 (T167) delivered; tests/M5.7-EXIT.md"
refs: ["22.0", "22.1", "22.2", "22.3", "22.4", "22.5", "22.6", "22.7", "22.11", "21.13", "21.14", "21.15", "21.19", "21.7"]
---

ORD-163 delivered 2026-12-31; `tests/M5.7-EXIT.md`.

- New crate `codex-journal`: one file per session (0600 file, 0700 dirs); a fixed 8 KiB card slot
  rewritten in place on each append; append-only JSONL records with a BLAKE3 `prev_hash` chain; a
  close footer `{end, records, digest}`; the reader tolerates a torn tail, a corrupt middle line
  (`corrupt_at`), unknown kinds and seq gaps, and a missing footer reads as an incomplete prefix
  (SIGKILL test uses the shipped `journal-fixture` child); `Card::fit` truncation rule:
  summary_long 300 → empty, outline 8, entities 4, topics 5, summary_short 120, actors 4 (applied
  only while over 8 KiB; still over → error); card replay alone for a 200-step session; catalog
  `catalog.jsonl` (list/get/find/reindex); deterministic bounded `preamble` (newest 200 cards,
  score cwd/verb/recency, ≤5); `echo` (gutters, state glyphs, collapse, redaction through
  `codex_redact::SecretScrubber`).
- `codex-tui`: `glyphs` (Unicode/ASCII profiles, spinner, ramps, 8 border families, token table),
  `hist` (`HistRing` 120 × u8 percent, braille sparkline / blocks fallback / hairline gauge),
  `metrics` (cpu, mem, disk io widgets; `Want` per-kind sampling; `MetricSet` per-widget intervals;
  `SysSampler` over `sysinfo 0.40.5`), `session` (sessions find items, session pane lines,
  card-only read); render uses border tokens, profile markers, metric dock (20 cols / strip ≤100).
- Measured: cpu widget 0.8–1.0 µs per sample (0.0001 % of a core at 1 Hz); full set 1.1–1.5 ms per
  second (0.11–0.15 %) with disk io at 5 s. Disk io is the slow class because `sysinfo`'s disk
  refresh costs 55–130 ms for all volumes and 6–12 ms io-only on this host (the spec's 96 µs is a
  direct IOBlockStorageDriver call).
- CLI: `codex session new|append|close|list|find|show|check|reindex|preamble|export`;
  `codex tui --widgets cpu,mem,disk --ascii`.
- Tests: `codex-journal/tests/journal.rs` (8), `codex-tui/tests/m57.rs` (8),
  `codex-cli/tests/m57_session.rs` (4); workspace 1082 passed, 0 failed (1062 + 20).
- Deviation: the prompt marker is now the §21.13 input token (`›` / `>`), updating one M5.5
  assertion (`> ripgrep` → `› ripgrep`).
- Carried: TUI live recording into the journal; no sqlite/derived session store (`session.<id>`
  cells, `rg` full-text); echo output rows plain; disk io percent scale 100 MB/s per direction.
