# 2-R70 — Resumable ultra produce driver for `card.description`: 3,539 eligible cards, llama-server management, gate + sentence-boundary cut + extractive fallback

| Field | Value |
|---|---|
| **Item** | Task 2-R70 — build the resumable full produce driver for `card.description` and validate it on a handful of cards: selection of the eligible cards (≥ 400 available words), the ultra-tier llama-server recipe managed by the driver itself (start once, health check, restart on failure, log file, stop at the end), P-desc-card-v1 over the 12k window, the protocol 26 §3.1 sentence-boundary cut, gating with `lingual/gate.py` (`ling-gate-v1.1`), extractive fallback with `gate.failures` recorded (protocol 26 §5), protocol 26 §2 asset records appended one line per record, state file + checkpoints, progress lines, `--limit` and `--dry-run`, and a manifest rebuild |
| **Status** | complete — `probes/lingual/produce_cards_full.py` (select / produce / manifest / status); 3,539-card selection recorded; validated end to end on **10 real ultra cards** in release `2026-12-26.3` (9 pass, 1 extractive fallback, 1 above-cap cut recovered); resume, checkpoint, manifest and the fallback path verified. **Verdict: driver ready. Measured 106.4 s/card mean (median 109.9, range 56.3–135.4) at ~14.5 gen tok/s → extrapolated 104.6 h (4.4 days) for the 3,539 cards, 9/10 pass (90 %) on the sample.** |
| **Basis** | 2-R68 (produce pilot: ultra 105.5 s/card, 3/3 above cap → 3/3 after cut, 4B 30 % → 60 % after cut, 3,539 eligible cards, §4.1 target ≤ 800 + deterministic cut), 2-R42 (ultra recipe §2.2: IQ2_S + ngram, `-c 32768 -b 512 -ub 256 -ncmoe 8` with wired limit 13824, 15–16.7 gen tok/s, `-fa on` disabled by the engine, no draft-mtp), 2-R67 / 2-R69 (`lingual/gate.py` v1.1 / v1.2), protocol 26 §2 (asset record), §3.1 (sentence-boundary cut), §5 (rejected synth → extractive fallback), §7–§8 (release layout), `probes/lingual/produce_pilot.py` (prompt assembly reused) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, llama.cpp 1.2.0 build 13368, `iogpu.wired_limit_mb = 13824` (in place); one llama-server on port 8092 for the validation; server stopped after each run |
| **Code** | `probes/lingual/produce_cards_full.py` (`select` / `produce` / `manifest` / `status`) |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-cards-full.json`; run state `data/lingual/cards-full/{selection.json,state.json,progress.jsonl,synth_attempts.jsonl,driver.log,llama-server.log}`; release `data/lingual/releases/2026-12-26.3/` (git-ignored) |

---

## 1. Verdict

**1. The driver is ready and validated on 10 real ultra cards.** `probes/lingual/produce_cards_full.py`
selects the 3,539 eligible cards, manages llama-server, produces each card with the P-desc-card-v1
prompt, cuts above-cap replies at a sentence boundary, gates with `ling-gate-v1.1` and falls back to
the card's extractive description where the synth text is rejected. Release `2026-12-26.3` holds the
10 validation records (protocol 26 §2 shape, `records/card.description.jsonl`), manifest rebuilt,
`index.sqlite` rebuilt, `current` untouched (`2026-12-25.1`).

**2. Measured cost: 106.4 s/card mean, 109.9 s median (56.3–135.4) → 104.6 h ≈ 4.4 days for 3,539 cards.**
Generation is the limit: ~14.5 tok/s at `-c 32768 -b 512 -ub 256 -ncmoe 8` (wired 13824), prompt
processing 120–140 tok/s, mean 2,503 prompt tokens / 1,205 out tokens (834 words mean). Raising the
context from 16384 to 32768 bought nothing (2-R68 ultra was 105.5 s/card); the 64 s/card estimate in
the task brief was not reproducible — output length drives the time, and the prompt target does not
shorten ultra's output (2 cards at target 600: 975 and 772 words, 120.9 / 99.5 s). Keep target 800.

**3. Gate on the sample: 9/10 pass (90 %), 1 extractive fallback, 1 above-cap cut recovered.**
- 8 pass as produced (words 463–984, support 0.872–0.935).
- 1 above the 1,000-word cap cut at a sentence boundary and re-gated → pass (nixos `agetty`, 984 words after the cut).
- 1 rejected synth → extractive fallback (gentoo `aarch64-unknown-linux-gnu-ld`: synth 694 words, support **0.755 < 0.80** G-L2; the fallback extractive text passes G-L2 at 1.0 but is itself flagged **G-L3** — 8 `--fix-*`/`--be8` literals of the full page fall outside the 12k window — and **G-L4 purpose** because it opens with `Usage:`; the record is kept with the extractive text, `review.status = needs_review`, both failure lists recorded).

**4. Resume, checkpoint, manifest and the fallback path were exercised.**
- Runs of 3 → 6 → 1 records: each resume skipped the done ids (`done 3 → todo 3536`, `done 9 → todo 3530`), and a `--dry-run` after 10 done shows `done 10`, next two items (#11 `afmtodit`, #12 `addgroup`).
- `--checkpoint 2` wrote `state.json` mid-run; state counts equal the release JSONL (`done 10, pass 9, rejected 1, fallback_extractive 1, cut 1`).
- `manifest` rebuilt `manifest.json` / `gate-report.json` / `release.json` / `floors.snapshot.json` / `index.sqlite` with **status delta 0** (re-gated statuses identical to produce-time statuses); manifest file sha256 matches the records file, `release.json.manifest_sha256` matches `manifest.json`, 10 lines / 10 unique ids / all in the selection / index has 10 rows for the release.
- Fallback + cut self-test on a scratch copy: fabricated text → extractive fallback with synth `gate.failures` (`G-L1 below_floor`, `G-L2 0.0`, `G-L3 invented ['--imaginary-flag']`) recorded; unparsable reply → fallback `reason = empty_reply`; 1,123-word anchored text → cut to 986 words → gate pass.

**5. Two findings to carry forward.**
- **A fallback extractive text can fail the gate against the 12k window** (literals of the page after
  char 12,000, e.g. `--be8`, and a `Usage:` first sentence failing G-L4 `purpose`). Per protocol 26 §5
  the record keeps the extractive text with `gate.failures` and `review.status = needs_review`; it is
  not deleted, and a release can filter on `gate.status`. Expect a small share of the 1 %-ish
  fallbacks to land as `rejected` rather than `pass`.
- **Ultra invents option names at about the 2-R42 rate** (1/10 here, 2/53 in 2-R42) — G-L3 catches it,
  the fallback holds the card.

---

## 2. What was built — `probes/lingual/produce_cards_full.py`

| subcommand | what it does |
|---|---|
| `select` | scans `data/cards/*/*/card.json` (12,877 cards), keeps `description.value.available_words >= 400` (3,539), computes the 12k document window (`AN.doc_window_text`) for each, orders round-robin over families (program-sorted inside a family) so a stopped run is balanced, writes `data/lingual/cards-full/selection.json` (rule + counts + ordered list: item_id, snapshot, family, program, available_words, n_options, target_band, window_words/chars, window_short, card_path). 27.6 s. |
| `produce` | resumable loop over the selection minus the done ids. Starts llama-server once (`Server.start`, log → `data/lingual/cards-full/llama-server.log`, PID file), polls `/health`, retries a failed `/completion` once after stopping and restarting the server (and drops `-c` to 16384 if 32768 fails to come up), stops the server at the end (`--keep-server` keeps it, `--no-start-server` uses an external one). Per record: build the prompt item from the card (12k window, `target = min(clamp(round100(aw),400,1000), --target-cap 800)`, 400 floor / 1,000 cap), P-desc-card-v1 system + user template (reuses `produce_pilot.{load_prompt,build_prompt,build_chat,schema_for,parse_json}`), `/completion` with `json_schema`, greedy (`T 0, top_k 1, seed 42`), `n_predict 2400`, one attempt. Then: gate → cut if above cap → re-gate → accept (`pass` / soft `below_floor`) or **extractive fallback**. Each record is appended with one `O_APPEND` `os.write` + `fsync` (one line), the raw reply goes to `synth_attempts.jsonl`, the progress line (`item_id, words, support, gate, pass, fallback, cut, secs, llm_s, tokens, tok/s, failures`) to `progress.jsonl` and stdout. `state.json` is rewritten atomically (tmp + `os.replace`) every `--checkpoint N`. `SIGTERM`/`SIGINT` finish the current record, checkpoint and stop the server. `--limit N` caps this run; `--dry-run` builds and prints prompts only (no server, no writes). |
| `manifest` | reads the appended records and runs `store.build_release` (re-gate with the full peer index, sort, write `records/card.description.jsonl`, `manifest.json`, `gate-report.json`, `release.json`, `floors.snapshot.json`, rebuild `index.sqlite` with `update_current=False`), syncs `state.json` counts and records the status delta vs produce time. |
| `status` | prints state counts, last runs, progress tail, error count. |

**Record shape** (protocol 26 §2 + produce provenance): `record_id` (`ling:<snapshot>/prog:<name>/card.description/r1`),
`kind`, `subject`, `snapshot`, `text`, `lang`, `anchor` (document-window: file/how/chars/chars_full/quote[:400]),
`evidence`, `fields` (`name, family, n_options, available_words`), `document` (the 12k window),
`aspects`, `metrics`, `gate`, `floor`, `text_sha256`, `family`, `release`, `review`, `producer`,
`produce` (item_id, window_words/chars, prompt_chars, target, llm_wall_s, secs, parsed, fallback, cut).

- `producer.method = synth`: `model qwen4-35b-a3b-iq2_s`, `recipe`, `prompt_id P-desc-card-v1`,
  `params`, `n_predict`, `target`, `latency_s`, `tokens{prompt,out}`, `pred_per_s`, `parsed`,
  `cut{applied, words_before, words_after}`.
- `producer.method = extracted` (fallback): `model/prompt_id` null, `fallback{from: synth, reason
  (gate_rejected | empty_reply | empty_text), model, prompt_id, gate_failures, synth_words,
  synth_support, synth_sha256, latency_s, cut}`, `synth_run` (the full attempt record),
  `extractive_cut`; the record also carries `synth{gate{rule_version,pass,status,failures}, metrics,
  text_sha256, text_head}` — the rejected synth's `gate.failures` are on the record as §5 requires.

**Server recipe** (`Server.cmd`): `llama-server -m data/models/qwen4-35b/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf --ple data/models/qwen4-35b/ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf --host 127.0.0.1 --port 8092 -ngl 99 -np 1 -c 32768 -ctk q4_0 -ctv q4_0 --cache-ram 0 --jinja --reasoning-effort low --no-warmup -t 6 -b 512 -ub 256 -ncmoe 8`
(2-R42 §2.2 + §2.1 flags with `-c 32768` on the raised wired limit; `-fa` omitted — the engine disables
it for this arch — and no draft-mtp). Healthy in 6–17 s.

**Sentence-boundary cut** (`cut_to_cap`): `G.split_sentences`, keep sentences while the cumulative
word count fits 1,000 (protocol 26 §3.1); only applied when G-L1 says `above_cap`, then re-gated.
The same cut is applied to an extractive fallback text above 1,000 words.

**Gate**: `ling-gate-v1.1` (2-R67 release variant; for `card.description` anchors > 200 words it is
identical to v1 by construction). Peers (`G.DuplicateIndex`) are seeded from the records already in
the release JSONL and extended with each accepted text, so G-L5 sees the whole run, including across
resumes.

---

## 3. Selection (3,539 cards)

Rule: `description.value.available_words >= 400` — the 2-R68 / protocol 26 §3 conditional floor rule,
no other filter. Universe: 12,877 cards under `data/cards/*/*/card.json` (9 snapshots, 2026-12-26).
A card whose 12k document window is short of 400 words or 2,000 chars is kept and flagged
`window_short` (15 cards: 33–356 window words); its synth is expected to fall back to extractive.

| family | alpine | arch | debian | fedora | gentoo | macos | nixos | opensuse | ubuntu | total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| eligible | 22 | 399 | 394 | 520 | 329 | 403 | 426 | 406 | 640 | **3,539** |

window_ok 3,524, window_short 15. Order: round-robin over families, program-sorted inside a family
(deterministic, no seed). `selection.json` 2.0 MB; the list is the `items[]` array.

---

## 4. Validation run (release `2026-12-26.3`, `ling-gate-v1.1`)

| # | item | words | support | gate | fb | cut | n_prompt | n_out | tok/s | secs |
|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | alpine `adjtimex` | 949 | 0.928 | pass | 0 | 0 | 3,012 | 1,566 | 14.9 | 135.4 |
| 2 | arch `addr2line` | 863 | 0.899 | pass | 0 | 0 | 1,920 | 1,184 | 14.8 | 96.3 |
| 3 | debian `aa-status` | 500 | 0.910 | pass | 0 | 0 | 1,145 | 701 | 15.0 | 56.3 |
| 4 | fedora `ac` | 845 | 0.872 | pass | 0 | 0 | 1,703 | 1,171 | 14.7 | 97.2 |
| 5 | gentoo `aarch64-unknown-linux-gnu-ld` | 947* | 1.000* | rejected* → extractive | 1 | 0 | 2,723 | 1,165 | 14.8 | 102.3 |
| 6 | macos `IOAccelMemory` | 463 | 0.889 | pass | 0 | 0 | 2,757 | 619 | 13.0 | 71.5 |
| 7 | nixos `agetty` | 984 | 0.935 | pass | 0 | 1 | 2,917 | 1,551 | 14.7 | 132.9 |
| 8 | opensuse `agetty` | 870 | 0.894 | pass | 0 | 0 | 2,916 | 1,333 | 14.6 | 117.4 |
| 9 | ubuntu `3cpio` | 956 | 0.880 | pass | 0 | 0 | 3,299 | 1,294 | 14.1 | 121.5 |
| 10 | alpine `arp` | 961 | 0.930 | pass | 0 | 0 | 2,637 | 1,465 | 14.3 | 133.4 |

Mean 106.4 s, median 109.85 s, p90 135.4 s, total 1,064.2 s. Words mean 833.8 (median 947);
support mean 0.914 (min 0.872). Gen 14.5 tok/s mean; prompt 2,503 tokens mean.

\* row 5 is the extractive fallback: words / support / gate are the final record's (extractive text
947 words, support 1.0, gate rejected on G-L3 + G-L4); `n_out` 1,165 and the 102.3 s belong to the
synth reply (694 words, support 0.755, rejected on G-L2).
Server start 6–17 s per run (model load), 0 restarts needed in the validation; the restart path was
not triggered by a real failure.

**Extrapolation** (3,539 × measured): **104.6 h** at the mean s/card, 108.0 h at the median, ≈ 4.4
days. Server starts (~10 s per run) and the checkpoint writes are inside the measured secs; a
`manifest` rebuild is one pass over 3,539 records (~2 min). The 4B + cut alternative stays as 2-R68
measured it (81 h at 30 % → 60 % pass); ultra is the tier that produces 90 % on this sample at 104.6 h.

---

## 5. Operation

Launch (detached; the driver starts and stops llama-server itself and appends its own timestamped
lines to `driver.log`):

```bash
cd /Users/mds/codex-engine
nohup python3 probes/lingual/produce_cards_full.py produce \
  --release 2026-12-26.3 --checkpoint 25 >> data/lingual/cards-full/driver.log 2>&1 &
```

- Stop: `kill -TERM <pid>` — the current record finishes, state is checkpointed, the server is stopped. Re-running the same command resumes from the done ids.
- Smoke: `python3 probes/lingual/produce_cards_full.py produce --limit 5 --dry-run` (no server, no writes).
- After (or at any time on a partial run): `python3 probes/lingual/produce_cards_full.py manifest` — rebuilds the release manifest / gate-report / release.json / floors snapshot / `index.sqlite` from the appended records and prints the status delta (0 on the validation run); `--supersedes 2026-12-26.2` is the default.
- Status: `python3 probes/lingual/produce_cards_full.py status`.
- Flags: `--variant ling-gate-v1.1` (default), `--ctx 32768`, `--threads 6`, `--ncmoe 8`, `--port 8092`, `--timeout 900`, `--target-cap 800` (default; `--no-target-cap` uses the band target), `--keep-server`, `--no-start-server`, `--reselect`.
- `current` is not moved by the driver or by `manifest` (`update_current=False`).

Concurrency: one instance per release/port (state and records are single-writer); the peer index is
built from the release JSONL at start, so a second writer would race on G-L5. `data/lingual/` is
git-ignored; the driver, the report and the JSON artifact are committed.

---

## 6. Open items

- The 15 `window_short` cards (window < 400 words) will almost surely fall back to extractive; they are in the selection and will be recorded as such.
- An extractive fallback is gated against the same 12k window, so literals beyond char 12,000 or a `Usage:` opening can leave the fallback `rejected` / `needs_review` (1 of 1 here). A release adopts `gate.status == pass` only, unless the owner wants the fallbacks reviewed.
- No regeneration on a rejected synth (one attempt, as 2-R68); a T=0.4 retry on the G-L2-only failures was measured only for the short-span kinds (2-R69) and is not in this driver.
- `--target-cap` below 800 did not shorten ultra's replies (2/2 probes still 772–975 words); a shorter output needs a prompt wording change, not a target change.

## 7. Artifacts

- `probes/lingual/produce_cards_full.py` — select / produce / manifest / status.
- `docs/2-research/data/program-surface/LINGUAL-cards-full.json` — selection rule + counts, validation table, timing, extrapolation, target-cap probe, fallback record.
- `data/lingual/cards-full/` — `selection.json` (3,539 items), `state.json`, `progress.jsonl`, `synth_attempts.jsonl`, `driver.log`, `llama-server.log` (git-ignored).
- `data/lingual/releases/2026-12-26.3/` — 10 records (`records/card.description.jsonl`), `manifest.json`, `gate-report.json`, `release.json`, `floors.snapshot.json`; `index.sqlite` rebuilt (git-ignored).
