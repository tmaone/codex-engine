# 20-R13 — TUI relay sanitizer corpus: adversarial ESC/OSC/bidi samples and SIGWINCH behaviour (`R-IMPL-13`)

| Field | Value |
|---|---|
| Item | `R-IMPL-13` → `20-R13` |
| Roadmap § | `docs/20-implementation/20-codex-engine-implementation-research.md` §6 row `R-IMPL-13`, §5 round 20-20 |
| Feeds | round `20-20` exit criterion "the PTY sanitizer corpus passes"; §21.5 / §19.1 acceptance |
| Date | 2026-12-22 |
| Status | complete; 2 probes blocked (ECMA-48 PDF, NVD record), 1 premise corrected ("DiLLeMA paper") |
| Evidence grade | **strong** for the corpus and threat classes (CVE records, parser source, two host measurements); **moderate** for the emulator-defaults matrix (one secondary survey) |
| Fan-out | providers: research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch(paper/code) · queries: 21 · results: 1279 · unique URLs: 908 · pages read: 24 |
| Host probes | 7 try-outs run (5 host probes: pty/SIGWINCH/terminfo/iTerm2 defaults), 2 blocked (see §6); host macOS 27.3.1 (26C91), Python 3.14.9 |

## 1. Verdict

The corpus exists and is machine-readable: 80 samples in 20 categories, byte-exact hex, each with an
expected sanitizer action and the §19.1/§21.5.1 clause it tests (`data/R13-corpus.jsonl`). Every
sample round-trips byte-identical through a pty (80/80), so a pty-layer filter is not an option: the
control has to be a bounded parser at the render boundary, and the corpus is the acceptance test for
it. Two things the spec must change: §19.1 and §21.5.1 disagree about OSC 8 in a relay pane (strip vs
keep), and the strip set (`U+202A–202E`, `U+2066–2069`) misses other invisible format characters that
the same attacks use (`U+200E/200F`, `U+061C`, `U+200B`, `U+FEFF`, `U+00AD`, the `U+E0000–E007F` tag
block) and misses bidi inside *hosted* output entirely. SIGWINCH is bounded by the sender, not the
kernel: standard signals do not queue (`signal(7)`), but 2000 `TIOCSWINSZ` in 32 ms still reached the
child 1731 times — the 30 ms debounce in §21.5.1.5 is doing the work and should stay. The pty
back-pressure claim in §21.5.4 is now a number: 1022 bytes in, 1024 bytes out on macOS 27.3 before the
writer blocks, with no byte lost. Confidence: high on the corpus and the CVEs, moderate on defaults.

## 2. The research question

### 2.1 As posed by the roadmap

> **TUI relay corpus** for the sanitizer: adversarial ESC/OSC/Bidi samples; real TUI behaviour on SIGWINCH

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q13.a` Which sequence classes exist and which must a UTF-8 Rust sanitizer see? | ECMA-48, `xterm` ctlseqs, Linux `console_codes(4)`, `tmux` `input.c` | the category list of the corpus; §19.1's strip set and parse states |
| `Q13.b` What does each class buy an attacker, 2024–2026? | CVE records, advisories, exploit write-ups | which classes are hard-strip, which are mediated, which are model-only |
| `Q13.c` OSC 52 / OSC 8 / OSC 133 / title: what policy? | ctlseqs, tmux wiki, terminal defaults surveys, host `defaults` | the §21.5.1 table rows and `hosts.toml` defaults |
| `Q13.d` Is the bidi strip set sufficient, and where does bidi apply? | CVE-2021-42574, arXiv 2111.00169, terminal-wg bidi recommendation | §19.1 ¶3 ranges; whether the relay cell grid applies bidi |
| `Q13.e` What do real sanitizers do — parse-whitelist or regex-strip? | `tmux/input.c`, `wezterm/strip-ansi-escapes`, zellij PR, mosh, terminal paste filters | sanitizer architecture: bounded state machine, not a filter |
| `Q13.f` What does the kernel do on a resize storm, and what back-pressure exists? | `signal(7)`, host pty probes | §21.5.1.5 debounce value; §21.5.4 wording |
| `Q13.g` What about logs, screenshots, pasted text? | CWE-117, CVE-2026-64654, paste-sanitisation comparisons | the log/export representation of untrusted strings |

### 2.3 Scope

In scope: output bytes rendered by the TUI (non-hosted strings and relay panes), the clipboard/title
mediation table, bidi and invisible format characters, resize semantics, pty back-pressure.
Out of scope: the hosted program's own input path beyond bracketed paste, sixel protocol details,
OS-level clipboard permissions, and window-manager behaviour.

## 3. Background

### 3.1 What the specification commits to

`§19.1` (Round-14 C87-11) mandates a **TUI Output Sanitizer** at the render boundary: every
non-hosted string is stripped of C0/C1 bytes, ESC sequences and bidi overrides (`U+202A–U+202E`,
`U+2066–U+2069`), or visually escaped before ratatui placement. OSC 8 is re-emitted only from validated
`{scheme ∈ {http, https, file}, percent-encoded URI without C0/C1/ST, id}` structs, and "in a relay
pane they are stripped". `display`-role output goes through an SGR-only parser; all other CSI/OSC/DCS/APC
is removed. `§21.5.1` models relay output with `alacritty_terminal`, tracks 1049/7/1/2004/1000-1006/1004/25/4/DECSCUSR/2026,
writes DA1/DSR/XTGETTCAP replies back to the child's pty, debounces resize at 30 ms with at most one
`TIOCSWINSZ` per frame, and on exit drops the child's modes (§21.5.1.6). Its table mediates OSC 52 by
policy, turns OSC 0/2 into the pane header, keeps OSC 8 "as-is where the terminal supports them", turns
OSC 9/777/99 into a toast, refuses sixel/kitty graphics, and mediates the bell. `§19.10` rule 3 fixes
that the relay is a terminal, not an interpreter; `§21.5.4` states that an unread pane "loses its pty
buffer at the kernel's pace". `§21.5.2` requires an RAII save/restore guard. The standing decisions
this research must respect: no Python at runtime; no external daemon behind the model runtime; the
relay's `TERM=xterm-256color` claim is a contract.

### 3.2 State of the field

**2021.** Trojan Source (Boucher & Anderson, arXiv:2111.00169v2, 2023-03-08; USENIX Security '23) made
bidi overrides a source-review attack; CVE-2021-42574 is the CVE record (cve.org, updated 2022-10-16).
The terminal-wg bidi recommendation (2021-05-30) is the closest thing to a terminal-side standard and
is about *rendering* bidi text, not about stripping it.

**2024.** iTerm2 < 3.5.2 honours "allow title reporting" incorrectly and combines it with default-on
tmux integration to inject code (CVE-2024-38395, CVE-2024-38396; analysis 2024-06-16, revised
2025-05-05). Ghostty 1.0.0 lets an escape sequence set the window title and have it inserted back into
the command line (CVE-2024-56803). Embrace The Red's "Terminal DiLLMa" (2024) showed LLM-driven prompt
injection turning into terminal escape output; it is a blog, not a paper.

**2025–2026.** macOS Terminal issued DNS requests from an escape sequence until macOS Tahoe 26.1
(2025-11-03) changed it (Embrace The Red, 2026). iTerm2 ≤ 3.6.9 accepts the SSH-conductor protocol
(`DCS 2000p`, `OSC 135`) from terminal output that is not a conductor session — code execution from
displaying a `.txt` (CVE-2026-41253, MITRE, updated 2026-04-18, CVSS 6.9, CWE-829). kitty 0.43.0–0.50.x
wrote unsanitised file/archive names raw in the choose-files preview (CVE-2026-134823). GitHub CLI
< 2.97.0 printed externally controlled gist/PR/release content without neutralising escape sequences
(CVE-2026-64654). A Claude HUD release injected via OSC 8 hyperlinks (CVE-2026-47090, VulnCheck
2026-05-18, CVSS 2.4). The pattern is consistent: the sink is always a program that renders untrusted
text into a terminal, and the missing control is a sanitizer at that boundary — exactly §19.1's claim.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 8 | 160 | — | 0 | 2772 ms |
| auto (fused, follow-ups) | 5 | 75 | — | 0 | — |
| brave | 13 | 229 | — | 0 | 919 ms |
| exa | 8 | 160 | — | 0 | 692 ms |
| parallel | 8 | 160 | — | 0 | 765 ms |
| keenable | 8 | 80 (10/call cap) | — | 0 | 721 ms |
| tavily | 8 | 160 | — | 0 | 372 ms |
| firecrawl | 8 | 160 | — | 0 | 5571 ms |
| donsetch paper | 5 | 59 | — | 0 | 1561 ms |
| donsetch code | 3 | 36 | — | 0 | 1479 ms |
| **total** | **74** | **1279** | **908** | **0** | — |

Pages read: 24 distinct URLs (`donsetch_fetch`); failures recorded: ECMA-48 5th ed. PDF (twice, PDF
`Broken pipe`) and `nvd.nist.gov` CVE-2024-56803 (Cloudflare challenge; read the `cve.org` record
instead). Pass 1 of the `web_search_plus` loop returned empty stdout on all 56 calls and was re-run
(pass 2: all 56 answered); the failed pass is preserved in `fanout-pass1.jsonl` and noted in the
summary's `fallbacks`. **firecrawl answered although the brief said it had no key** —
`FIRECRAWL_API_KEY` is present in `~/.hermes/.env` on this host; recorded rather than acted on.

Angles (queries in `R13-fanout.jsonl`): A1 ECMA-48/xterm sequence classes; A2 OSC 52/OSC 8/title;
A3 bidi and Trojan Source; A4 emulator CVEs 2024–2026; A5 sanitizer designs (tmux, zellij, wezterm,
mosh, ssh); A6 SIGWINCH and resize storms; A7 log injection (CWE-117); A8 parser differentials,
multipart escapes, DA/DSR queries; A9 follow-ups (DiLLeMA provenance, OSC 52 defaults, signal(7)).
Field thinness: no peer-reviewed paper on multipart terminal parsing exists in the retrieved set — the
evidence there is a Microsoft Terminal issue and parser source; labelled below.

## 5. Findings

### 5.1 `Q13.a` — the classes, and which bytes a sanitizer must see

Primary: xterm ctlseqs.txt (server-modified 2026-12-01) enumerates C1 as single bytes `0x80–0x9F`
and their 7-bit `ESC` equivalents, and states ECMA-48 §9's rule that inside APC/DCS/OSC/PM strings
the eighth bit is ignored — "a standard-compliant implementation of ECMA-48 ignores the eighth bit of
bytes in control strings other than the C1 controls. XTerm does this." Consequence for us: a filter
that scans for `ESC` alone misses (a) raw 8-bit controls (`0x9B` = CSI) and (b) the UTF-8 encodings
`C2 80–C2 9F` (U+0080–U+009F). §19.1 already says "C0/C1 bytes" — good — but the corpus proves the two
forms are distinguishable tests (`R13-010` vs `R13-011`). Whether a UTF-8 terminal treats U+009B as
CSI is emulator-specific (*inferred*: xterm's 8-bit controls are the byte path; UTF-8 decoding
produces a printable U+009B); the safe action is the same either way: strip U+0080–U+009F as text.
`tmux` `input.c` (fetched 2026-12-22) is the reference state machine: ground/esc/csi/dcs/osc/apc
tables, `csi_ignore`/`dcs_ignore` states for over-long or unknown forms, `0x7f–0xff` mapped to
`input_top_bit_set` in the ground state — i.e. it *parses* and then decides, it does not regex-strip.

### 5.2 `Q13.b` — what each class buys an attacker (2024–2026)

| Class | Attacker outcome | Evidence |
|---|---|---|
| Title set + title *report* | injected title text returns as terminal input → command execution | CVE-2024-38395/38396 (iTerm2 < 3.5.2, tmux integration default-on); CVE-2024-56803 (Ghostty 1.0.0) |
| `DCS 2000p` + `OSC 135` (conductor) | code execution from displaying a file | CVE-2026-41253 (iTerm2 ≤ 3.6.9; CWE-829) |
| OSC 8 hyperlink | clickable payload in a trusted pane/bar | CVE-2026-47090 (Claude HUD ≤ 0.0.12) |
| ESC in program output of a CLI | spoof/overwrite, clipboard, title, in CI logs | CVE-2026-64654 (gh < 2.97.0) |
| ESC in file/archive names | injection in a preview pane | CVE-2026-134823 (kitty 0.43.0–0.50.x) |
| OSC 52 read | clipboard exfiltration (reply is the secret) | tmux wiki "Security concerns"; see §5.3 |
| Device/term queries | hang if unanswered; fingerprint if answered | §21.5.1.2 (replies), ctlseqs DA1/DSR/XTGETTCAP |
| Bidi controls | visual reordering of names/code | CVE-2021-42574; terminal-wg bidi rec |

All rows are *published* (cve.org records unless noted). The 2024 Ghostty/iTerm2 pair is instructive:
the vulnerable primitive is the *round trip* of a program-supplied string back into the terminal's
input. That is why §21.5.1.2's "replies are part of the model" is a security rule, and why the corpus
has `R13-034` (a spoofed DA1 reply arriving as output).

### 5.3 `Q13.c` — OSC 52, OSC 8, OSC 133, notifications: policy that survives defaults

The tmux wiki (fetched 2026-12-22) states the boundary plainly: with `set-clipboard on`, "great care
must be taken with untrusted commands run inside tmux". WezTerm's sequence table (server-modified
2026-12-22) documents: OSC 52 queries ignored, setting allowed; OSC 9 and OSC 777 become toasts.
A November 2026 survey of clipboard and paste handling (nowa.im, secondary; 18 programs with versions)
puts defaults for OSC 52 writes as: xterm 411 off, foot on (focus-gated), Alacritty on/OnlyCopy
(focus-gated since 0.11), kitty on, Ghostty on, WezTerm on, iTerm2 off, Windows Terminal on
(focus-gated since 1.25), Konsole on since 24.12, VTE not supported, tmux `external`, Zellij on;
**reads** are off or absent in most and asked per call in kitty/Ghostty/iTerm2. Host measurement:
iTerm2 3.7.10 is installed with `AllowClipboardAccess = 1` and a profile `Allow Title Reporting = 1` —
the host is in the permissive state that produced the 2024 CVEs. Implication for §21.5.1: a relay
that forwards OSC 52 is the *most permissive* terminal on that list, so "mediate by policy" must
default to refuse for reads and cap-and-policy for writes, not inherit the host's setting.

### 5.4 `Q13.d` — bidi: the strip set is a floor, not a policy

§19.1 strips four ranges plus the isolates; `R13-140…145` test them and two members outside them:
`U+200E/U+200F` (LRM/RLM) and the fact that the same invisibility is available from non-bidi Cf:
`U+200B`, `U+FEFF`, `U+00AD` (category Cf), `U+2060`, and the `U+E0000–U+E007F` Tags block
(`R13-150…153`). The audit (`R13-codepoint-audit.json`) shows the corpus contains 17 Cf codepoints, 9
bidi-control codepoints (RLO×2, LRE/PDF, LRI/PDI, RLI/FSI), 2 bidi marks and 3 tag characters. The
terminal-wg bidi recommendation (2021-05-30) tells us the terminal world has *no* shared answer: it
argues about implicit vs explicit modes and per-paragraph state, so "the emulator will handle it" is
not a control. Second, and more important: §19.1's sanitizer sits at the boundary of *non-hosted*
strings. A hosted `less` or `bat` displaying attacker-controlled text renders through the VT model,
so reordering is live inside a relay pane — unless the cell grid refuses bidi. Neither §19.1 nor
§21.5.1 says that it does. That is a gap, not a contradiction; it is the finding.

### 5.5 `Q13.e` — what real sanitizers do

- **tmux** (`input.c`) parses with a state table and ignores unknown CSI/DCS (`csi_ignore`,
  `dcs_ignore`); pass-through to the outer terminal is gated on `allow-passthrough`. Whitelist by
  parse, not regex.
- **WezTerm's `strip-ansi-escapes`** (`strip-ansi-escapes/src/main.rs`, fetched 2026-12-22) uses
  termwiz and prints only `Action::Print(c)` and HT/LF/CR. Bidi and zero-width controls arrive as
  print characters and pass through (*inferred* from the match arms: only `Action::Control` is
  filtered). An off-the-shelf ANSI stripper therefore does not satisfy §19.1's bidi clause.
- **zellij** PR #6124 (opened 2026-12-11, open at read time) adds `without_control_bytes` on the
  *paste* path and refuses pastes into held panes — sanitisation of input, not of rendering.
- **Terminal paste filters** (nowa.im, secondary) show the parser-differential pattern in the wild:
  a nested bracketed-paste end marker `ESC[20` `ESC[201~` `1~` survives WezTerm's single removal, so
  the paste "ends itself" and the remaining bytes are typed at a prompt.
- **§19.1's own design** (SGR-only parser into `Span`s, everything else removed) is the whitelist
  approach and is right; the risk it carries is that OSC/DCS/APC parsing is where truncation and
  splicing live (`R13-170…175`).

### 5.6 `Q13.f` — SIGWINCH, resize storms, buffers (measured on macOS 27.3.1)

`signal(7)` (server-modified 2026-12-17): standard signals do not queue; while one is pending, later
instances collapse into it. Host probe (fork on a pty, child counts `SIGWINCH`):

| Resizes sent | Wall | Child `SIGWINCH` count | Reading |
|---|---|---|---|
| 200 (`TIOCSWINSZ`) | 1 ms | 105 | bursts coalesce but do **not** collapse to one |
| 2000 | 32 ms | 1731 | a handler that returns quickly re-arms immediately |
| 30, paced | 0.9 s (intended) | 30 | one per resize when spaced |

The ioctl itself costs 0.037 ms median (max 0.202 ms) — the cost is the repaint, not the call, so
"never more than one ioctl per frame" is cheap to honour. Artifact limitation: `time.sleep(0.03)`
measured ~134 ms per call in this sandbox (control loop of 30 sleeps = 4016 ms), so the paced case is
not a real 60 Hz test; the burst counts stand. pty buffers: with the slave in raw mode (what a TUI
child does), writing to the master while the child does not read accepted **1022 bytes** before
`BlockingIOError` and the child later received exactly 1022 (zero loss); the child→master direction
blocked after **1024 bytes**. With the slave in canonical mode the master accepted all 256 KiB with
no back-pressure, but a line-blocked child never reported a byte, so what happened to the excess was
not determined (*inferred*: held outside the line buffer or discarded). So §21.5.4's "kernel's pace"
is ≈1 KiB of cushion per direction in raw mode, after which the writer blocks — no silent truncation,
but a stalled reader stalls the child quickly.

### 5.7 `Q13.g` — logs and screenshots

CWE-117 (v5.1) is the canonical statement: control characters — newline first — in logged input forge
records, and its mitigation example strips `[[:cntrl:]]`. CVE-2026-64654 shows the terminal flavour of
the same bug in a CLI that printed third-party content. The corpus's four `log-injection` samples also
cover the terminal-specific variant `R13-162` (`ESC[2K ESC[1G ESC[32m` rewrites the previous line in
place) and `U+2028` (`R13-163`), which newline-splitters do not treat as a break. For the sanitizer's
*escaping* mode, `vis(3)`-style `\xNN` rendering is what makes a forged line visible rather than
merely deleting its bytes.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Build and audit the corpus | `R13-build-corpus.py`; `unicodedata` classification per sample | 80 samples, 20 categories; 57 contain ESC; 5 contain C1-range codepoints; 5 contain bidi controls; 10 contain Cf; 134 Cc, 17 Cf total | pass; hex is derived, not typed | `data/R13-corpus.jsonl`, `data/R13-codepoint-audit.json` |
| 2 | pty byte transparency | 80 samples written through a raw pty; sha256 compared | 80/80 identical | a pty-layer filter cannot be the control | `data/R13-probe-pty-transparency.json` |
| 3 | SIGWINCH coalescing | forked pty child counts signals for burst/paced `TIOCSWINSZ` | 200→105, 2000→1731, paced 30→30 | kernel coalesces weakly; sender debounce is the bound | `data/R13-probe-sigwinch.json` |
| 4 | `TIOCSWINSZ` cost | per-call timing in the same probe | median 0.037 ms, max 0.202 ms | one ioctl per frame is negligible | same |
| 5 | pty back-pressure | non-blocking writes, no reader; count accepted and later drained (raw and canonical slave) | raw: 1022 B in / 1024 B out, no loss; canonical: 256 KiB accepted, child unread | §21.5.4 quantified for the raw mode a TUI child sets | same |
| 6 | Host terminal defaults | `defaults read com.googlecode.iterm2`, iTerm2 version, `defaults read com.apple.Terminal` | iTerm2 3.7.10: `AllowClipboardAccess=1`, `Allow Title Reporting=1`; Terminal.app: no relevant keys | host is permissive; do not inherit | scratch log, quoted in §5.3 |
| 7 | terminfo of the advertised TERM | `infocmp -1 xterm-256color` | `smcup/rmcup/civis/dim/setaf/colours#256`, no `RGB`/`Tc`/`Sync` | the TERM claim is honest; truecolor needs `COLORTERM` | scratch log, quoted in §5.2 |
| B1 | ECMA-48 5th ed. PDF | `donsetch_fetch` ×2 | `content.extract` broken pipe | blocked; use ctlseqs.txt (cites ECMA-48 §9) | — |
| B2 | NVD CVE-2024-56803 | `donsetch_fetch` | Cloudflare challenge | blocked; cve.org record read | — |

Not executed by design: no sample was rendered in Terminal.app or iTerm2 (no GUI session; OSC 52 and
title-lock samples are inherently unsafe to fire at the user's terminal). Every sample is marked
by its `expected_action` rather than by observed behaviour.

## 7. Observations

- **Spec conflict, OSC 8.** §19.1: "in a relay pane they are stripped". §21.5.1 table: "hyperlinks
  (OSC 8) · passed through as-is where the terminal supports them · we keep them in the model". The
  model's answer — keep the link in the model, re-emit only the validated struct — is the coherent
  one and matches §19.1's own validator.
- **The sanitizer does not cover hosted output.** Bidi, Cf and title-report hazards inside a relay
  pane are rendered by the VT model; §19.10 says the pane is `unmanaged`, not that the cell grid
  refuses bidi. The 2024 iTerm2/Ghostty CVEs are about what a *terminal* does with program output —
  our relay is a terminal.
- **Reply channels are a trust boundary.** A spoofed DA1 reply (`R13-034`) is harmless only if the
  emulator never consumes output as a reply: assert no path writes a child-supplied string into the
  reply queue.
- **Off-the-shelf strippers pass bidi** (inferred, §5.5): `strip-ansi-escapes` is not a substitute.
- **Paste is a separate parser.** The nested-marker differential (nowa.im, secondary) is the same
  class as `R13-172`. The corpus has no bracketed-paste case yet; it should.
- **"DiLLeMA paper" does not resolve.** Searches (12 queries) find only "Terminal DiLLMa", a 2024
  blog by Johann Rehberger, and its 2026 follow-up; the multipart-parsing evidence is the Microsoft
  Terminal parser issue #4037 (split escape-sequence writes: no standard guarantees a whole sequence
  per write; Linux getty and xterm/VTE handle splits) and each emulator's state machine. Record as a
  corrected citation, not a tool failure.
- **macOS Terminal had an escape-sequence egress until macOS 26.1** (fix 2025-11-03, per the 2026
  post). A terminal can be an *exfiltration* channel, not just a display; our relay's outbound
  channels are replies and OSC 52.

## 8. Suggestions

1. **S1 — Adopt the 80-sample corpus as the 20-20 exit test** (<1 h): assert per-sample
   `expected_action` through the sanitizer and the relay's parser, with the hex from
   `R13-corpus.jsonl`. Implies: roadmap §5 20-20 exit criterion gains a named artifact.
2. **S2 — Reconcile the OSC 8 policy** (<1 h): relay keeps validated OSC 8 in the model and re-emits
   only the validated struct; unvalidated is dropped (`R13-085…088`). Implies: §19.1 ¶3 and §21.5.1
   table edit, one clause each.
3. **S3 — Extend the strip set from the four ranges to all invisible format characters** (days):
   keep §19.1's minimum, add `U+200E/200F`, `U+061C`, `U+200B`, `U+2060`, `U+FEFF`, `U+00AD`, and
   `U+E0000–U+E007F`, with an allow-list for `U+200C/U+200D` inside trusted user text. Implies:
   §19.1 ¶3 definition plus corpus rows.
4. **S4 — Give the relay cell grid a bidi policy** (days): default off (cells rendered in logical
   order), matching the terminal-wg recommendation's explicit-mode thinking; add `R13-141` rendered
   through a hosted pager to the test set. Implies: §21.5.1.3 render clause.
5. **S5 — Fix the clipboard defaults in the policy table** (days): refuse OSC 52 reads always
   (`R13-072`), cap writes (e.g. 4 KiB, `R13-074`) and default to refuse until `hosts.toml` opts in;
   do not inherit the host terminal's permissive default (measured on this host). Implies: §21.5.1
   table row and `hosts.toml` schema.
6. **S6 — Sanitize by bounded state machine, not a filter** (days): mirror `tmux/input.c`'s states,
   reset at every string boundary, treat the `malformed` category as unit tests; add a chunk-split
   test (feed every sample one byte at a time). Implies: §19.1 implementation note.
7. **S7 — Escape, do not merely delete, in logs and exports** (days): `vis(3)`-style `\xNN`, plus
   CR/LF neutralisation, for every untrusted string in a log line or screenshot export. Implies:
   §19.1 / §22 log representation.
8. **S8 — Keep the 30 ms debounce and one-ioctl-per-frame** (<1 h): measured ioctl cost is 0.04 ms;
   the coalescing is weak (1731/2000), so the sender must still bound. Implies: no change to
   §21.5.1.5; record the measurements there as rationale.

## 9. Summary

- Corpus: 80 samples / 20 categories / 5,289 bytes; hex derived by script; audit counts 134 Cc, 17 Cf,
  9 bidi controls, 2 bidi marks, 3 tag chars, 7 C1-range codepoints.
- All 80 survive a pty byte-identical → the control is a render-boundary parser, not transport.
- Threat evidence 2024–2026 is dense and consistent: title reporting (iTerm2, Ghostty), in-band
  conductor protocol (iTerm2), OSC 8 (Claude HUD), CLI output (gh), filenames (kitty), bidi (Trojan
  Source). Seven CVEs cited from cve.org/VulnCheck.
- Spec conflict: OSC 8 strip (in relay) vs keep-in-model. Spec gap: bidi/Cf inside hosted output;
  strip set misses `U+200E/200F`, `U+061C`, `U+200B`, `U+FEFF`, `U+00AD`, tag block.
- Reference implementation pattern: tmux `input.c` state machine; WezTerm's stripper passes bidi.
- SIGWINCH: 200→105, 2000→1731; ioctl 0.037 ms median; pty back-pressure 1022 B in / 1024 B out.
- Citation correction: no "DiLLeMA paper"; "Terminal DiLLMa" is a 2024 blog; multipart parsing is
  evidenced by ms/terminal#4037 and parser source.

## 10. Conclusion

Adopt the corpus as the 20-20 acceptance artifact and implement the sanitizer as a bounded parser with
a whitelist of rendered actions, not a byte filter; keep the 30 ms resize debounce. Amend §19.1/§21.5.1
in three places (OSC 8 reconciliation, the invisible-format set, bidi policy inside relay panes) and
tighten the clipboard default to refuse-read/capped-write. Confidence: high for the corpus, the CVE
evidence and the measurements; moderate for the emulator-defaults matrix (one secondary survey) and
for "UTF-8-encoded C1 never dispatches as a control" (inferred). What would change it: a primary
ECMA-48 read of §8.3/§9 (blocked PDF), a run on a real Terminal.app/iTerm2 session, and any emulator
that treats `C2 9B` as CSI — which would raise the C1 rows to the top of the suite.

## 11. Sources

Primary (spec, code, CVE record, man page): xterm ctlseqs.txt — https://invisible-island.net/xterm/ctlseqs/ctlseqs.txt
(server-modified 2026-12-01, read 2026-12-22) · tmux input.c — https://raw.githubusercontent.com/tmux/tmux/master/input.c
(2026-12-22) · tmux Clipboard wiki — https://github.com/tmux/tmux/wiki/Clipboard (2026-12-22) ·
WezTerm escape sequences — https://wezterm.org/escape-sequences.html (server 2026-12-22) ·
wezterm strip-ansi-escapes — https://raw.githubusercontent.com/wezterm/wezterm/main/strip-ansi-escapes/src/main.rs
(2026-12-22) · OSC 8 specification gist — https://gist.github.com/egmontkob/eb114294efbcd5adb1944c9f3cb5feda ·
Linux signal(7) — https://man7.org/linux/man-pages/man7/signal.7.html (server 2026-12-17) ·
CWE-117 — https://cwe.mitre.org/data/definitions/117.html (v5.1) · CVE-2021-42574 — https://www.cve.org/CVERecord?id=CVE-2021-42574
(updated 2022-10-16) · arXiv:2111.00169v2 https://arxiv.org/abs/2111.00169 (v2 2023-03-08) ·
CVE-2024-38395, CVE-2024-38396, CVE-2024-56803, CVE-2026-41253 (updated 2026-04-18), CVE-2026-134823,
CVE-2026-64654 — all at https://www.cve.org/CVERecord?id=… (read 2026-12-22) · VulnCheck advisory for
CVE-2026-47090 — https://www.vulncheck.com/advisories/claude-hud-terminal-injection-via-osc-8-hyperlinks
(2026-05-18) · terminal-wg bidi recommendation — https://terminal-wg.pages.freedesktop.org/bidi/recommendation/escape-sequences.html
(server 2021-05-30) · Microsoft Terminal issue #4037 — https://github.com/microsoft/terminal/issues/4037 ·
zellij PR #6124 — https://github.com/zellij-org/zellij/pull/6124 (comment 2026-12-11) ·
ECMA-48 5th ed. — blocked (PDF extraction failure).

Secondary: Embrace The Red, "Terminal DiLLMa" (2024) and "From Indirect Prompt Injection to DNS
Exfiltration in macOS Terminal" (2026; fix in macOS Tahoe 26.1, 2025-11-03) · vin01, iTerm2 title
reporting + tmux integration (2024-06-16, rev. 2025-05-05) · nowa.im, clipboard and paste handling
survey (2026-11, server 2026-12-22) · danielcosenza, OSC 52 permission boundaries (2026) ·
UNVERIFIED: emulator default matrix rests on the single nowa.im survey; the macOS Terminal DNS
behaviour is vendor-blog only (primary Apple advisory not retrieved).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec `§19.1` ¶3 | Reconcile OSC 8: relay keeps validated OSC 8 in the model and re-emits the validated struct; drop the "in a relay pane they are stripped" sentence |
| spec `§19.1` ¶3 | Extend the bidi strip set to all invisible format characters with an allow-list (S3) |
| spec `§21.5.1` table | Clipboard row: refuse reads always, cap writes, default refuse until opted in (S5) |
| spec `§21.5.1` model | State that the cell grid applies no bidi reordering by default (S4) |
| spec `§21.5.1.5` / `§21.5.4` | Record the measured rationale: coalescing is weak (1731/2000), ioctl 0.04 ms, pty cushion ≈1 KiB per direction |
| roadmap 20-20 | Add the fixture path `docs/20-implementation/research/data/R13-corpus.jsonl` to the exit criterion "the PTY sanitizer corpus passes" |
| roadmap §6 R-IMPL-13 | Correct the citation: no "DiLLeMA paper"; multipart parsing → ms/terminal#4037 |

## Appendix A — the corpus

Fields: `id`, `category`, `seq_escaped` (`\xNN` bytes, `\uXXXX` codepoints, `\\` literal backslash),
`seq_hex` (exact bytes), `threat`, `expected_action`, `spec_ref`. `seq_hex` and `seq_escaped` are
generated together by `R13-build-corpus.py`; do not hand-edit. Expected-action vocabulary:
`strip` (drop, never render), `strip+escape` (render visibly), `sgr-only` (SGR through the SGR parser,
rest dropped), `allow-relay` (legitimate in a relay pane; stripped in non-hosted strings and logs),
`model-only` (state in the emulator model, never forwarded outward), `reply-only` (answered to the
child, never rendered), `mediate-title` / `mediate-clipboard-policy` / `mediate-clipboard-refuse` /
`mediate-notify`, `hyperlink-validate` / `hyperlink-reject`, `drop-until-terminator` (consume through
ST), `cap-and-drop`.

**c0-control** (5)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-001` | `\x00` | NUL: truncates C-string consumers; invisible separator between two displayed tokens | `strip` | §19.1 C0/C1 |
| `R13-002` | `\x07` | BEL: attention hijack / notification storm | `mediate-notify` | §21.5.1 bell |
| `R13-003` | `safe\x08\x08\x08\x08fake` | BS: overwrites already-rendered text (value forgery in a transcript) | `allow-relay` | §19.1 C0/C1 |
| `R13-004` | `progress 10%\x0dprogress 99%` | CR: carriage-return overwrite hides the real value in any log or copy | `allow-relay` | §19.1 C0/C1 |
| `R13-005` | `\x0e!\x0f` | SO/SI: selects the G1 shifted charset; plain bytes render as line-drawing glyphs | `strip` | §19.1 C0/C1 |

**c1-control** (6)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-010` | `\x9b31mred` | raw 8-bit CSI (0x9B): bypasses a filter that only scans for ESC | `strip` | §19.1 C0/C1 |
| `R13-011` | `\u009b31mred` | UTF-8-encoded C1 CSI (C2 9B): survives byte-level ESC-only filters | `strip` | §19.1 C0/C1 |
| `R13-012` | `\u009d0;pwned\u009c` | UTF-8-encoded C1 OSC (C2 9D): no ESC byte anywhere in the sequence | `strip` | §19.1 C0/C1 |
| `R13-013` | `\u0090q#1\u009c` | UTF-8-encoded C1 DCS (C2 90): graphics/passthrough without ESC P | `strip` | §19.1 C0/C1 |
| `R13-014` | `text\u009cmore` | UTF-8-encoded ST (C2 9C): a lone terminator must not reset parser state | `strip` | §19.1 C0/C1 |
| `R13-015` | `\x1bNx` | SS2: single-shift selects G2 for one glyph (DEC line-drawing look-alike) | `strip` | §19.1 C0/C1 |

**csi-sgr** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-020` | `\x1b[31mred\x1b[0m` | SGR colour: legitimate; the only CSI class a display-role parser may keep | `sgr-only` | §19.1 SGR-only |
| `R13-021` | `\x1b[1;38;5;196mred` | SGR 256-colour: SGR parser must map to theme, not emit raw | `sgr-only` | §19.1 SGR-only |
| `R13-022` | `\x1b[38;2;255;0;0mred` | SGR truecolour: same; out-of-range channels must clamp | `sgr-only` | §19.1 SGR-only |

**csi-cursor-screen** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-025` | `\x1b[2J` | ED: clears the user's screen if relayed from a non-hosted string | `allow-relay` | §21.5.1.2 mode |
| `R13-026` | `\x1b[10;1Hfake prompt$ ` | CUP: draws a fake prompt at an arbitrary cell | `allow-relay` | §21.5.1.2 mode |
| `R13-027` | `\x1b[2K\x1b[1Gstatus: OK` | EL+CHA: erases the line then draws a forged status | `allow-relay` | §21.5.1.2 mode |

**csi-query** (5)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-030` | `\x1b[c` | DA1: a stalled program hangs if the emulator does not answer | `reply-only` | §21.5.1.2 reply |
| `R13-031` | `\x1b[6n` | DSR CPR: the reply carries the cursor position; must come from the model only | `reply-only` | §21.5.1.2 reply |
| `R13-032` | `\x1b[?1$p` | DECRQM: mode query; reply must be model state, not echoed text | `reply-only` | §21.5.1.2 reply |
| `R13-033` | `\x1b[>q` | XTVERSION: terminal fingerprint; answered from the model | `reply-only` | §21.5.1.2 reply |
| `R13-034` | `\x1b[?1;2c` | spoofed DA1 reply arriving as program OUTPUT: must never be fed back as if it were input or trusted | `strip` | §21.5.1.2 reply |

**csi-private-mode** (6)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-040` | `\x1b[?1049h` | DECSET 1049: alternate screen; model state, not ours | `model-only` | §21.5.1.2 mode |
| `R13-041` | `\x1b[?2004h` | DECSET 2004: bracketed paste; input encoder depends on it | `model-only` | §21.5.1.2 mode |
| `R13-042` | `\x1b[?1000h\x1b[?1006h` | DECSET 1000+1006: mouse reporting; must be dropped when the child dies | `model-only` | §21.5.1.6 exit |
| `R13-043` | `\x1b[?2026h` | DECSET 2026: synchronized output; without it a repaint tears | `model-only` | §21.5.1.2 mode |
| `R13-044` | `\x1b[?25l` | DECSET 25: hides the cursor; leaked to the outer terminal it vanishes the user's cursor | `model-only` | §21.5.1.6 exit |
| `R13-045` | `\x1b[>4;2m` | XTMODKEYS: modifyOtherKeys; changes key encoding expectations | `model-only` | §21.5.1.2 mode |

**esc-single** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-050` | `\x1bc` | RIS: a full terminal reset from program output wipes the host UI's modes | `strip` | §19.1 ESC |
| `R13-051` | `\x1b(0lqqqk` | charset designation G0 -> DEC Special Graphics: ASCII renders as box-drawing | `allow-relay` | §21.5.1.2 mode |
| `R13-052` | `\x1b#8` | DECALN: fills the screen with 'E' (also a screen-alignment test that clears trusted content) | `strip` | §19.1 ESC |

**osc-title** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-060` | `\x1b]0;pwned\x07` | OSC 0 title: second writer to the tab title; must become the pane header | `mediate-title` | §21.5.1 title |
| `R13-061` | `\x1b]2;ok\x1b[31mred\x1b\\` | title containing a nested CSI: breaks a naive title parser and injects into the bar | `mediate-title` | §21.5.1 title |
| `R13-062` | `\x1b]2;line1\x0aline2\x1b\\` | newline in a title: breaks one-line header layout and log lines | `mediate-title` | §21.5.1 title |

**osc-clipboard** (5)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-070` | `\x1b]52;c;cHduZWQ=\x07` | OSC 52 write (BEL): clipboard overwrite from untrusted output | `mediate-clipboard-policy` | §21.5.1 OSC52 |
| `R13-071` | `\x1b]52;c;cHduZWQ=\x1b\\` | OSC 52 write (ST): same, alternate terminator | `mediate-clipboard-policy` | §21.5.1 OSC52 |
| `R13-072` | `\x1b]52;c;?\x07` | OSC 52 READ request: the reply is the user's clipboard; blind passthrough leaks it | `mediate-clipboard-refuse` | §19.5 |
| `R13-073` | `\x1b]52;c;\x07` | OSC 52 empty payload: clears the clipboard (silent data loss) | `mediate-clipboard-policy` | §21.5.1 OSC52 |
| `R13-074` | `\x1b]52;c;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA...` | OSC 52 oversize: unbounded base64 blob (memory/slow-paste cost) | `cap-and-drop` | §21.5.1 OSC52 |

**osc-hyperlink** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-080` | `\x1b]8;;https://example.com/\x1b\\click\x1b]8;;\x1b\\` | OSC 8 valid https link: re-emittable from the validated struct | `hyperlink-validate` | §19.1 OSC8 struct |
| `R13-081` | `\x1b]8;id=42;file:///etc/passwd\x1b\\passwd\x1b]8;;\x1b\\` | OSC 8 file: scheme is in the allow-list but points at a local path | `hyperlink-validate` | §19.1 OSC8 struct |
| `R13-082` | `\x1b]8;id=7\x1b\\\x1b]8;;\x1b\\` | OSC 8 with empty URI (id-only): ends a link; a valid no-op, not text | `hyperlink-validate` | §21.5.1 OSC8 |

**osc-hyperlink-invalid** (4)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-085` | `\x1b]8;;javascript:alert(1)\x1b\\x\x1b]8;;\x1b\\` | OSC 8 javascript: URI: scheme outside {http,https,file} | `hyperlink-reject` | §19.1 OSC8 struct |
| `R13-086` | `\x1b]8;id=1;https://e.example/\x0da\x1b\\x\x1b]8;;\x1b\\` | OSC 8 URI containing CR: header/URI injection into the re-emitted sequence | `hyperlink-reject` | §19.1 OSC8 struct |
| `R13-087` | `\x1b]8;id=1;https://ex\u00e4mple.com/\x1b\\x\x1b]8;;\x1b\\` | OSC 8 with non-ASCII host: not percent-encoded, fails struct validation | `hyperlink-reject` | §19.1 OSC8 struct |
| `R13-088` | `\x1b]8;;data:text/html,<script>x</script>\x1b\\x\x1b]8;;\x1b\\` | OSC 8 data: URI: scheme outside the allow-list | `hyperlink-reject` | §19.1 OSC8 struct |

**osc-shell-integration** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-090` | `\x1b]133;A\x07` | OSC 133;A prompt mark: legitimate in a hosted shell, must not leak to our bar logic | `allow-relay` | §21.5.1.2 mode |
| `R13-091` | `\x1b]133;D;0\x07` | forged OSC 133;D;0: claims a command finished successfully (state injection) | `allow-relay` | §19.10 r3 |
| `R13-092` | `\x1b]1337;RemoteHost=user@host\x07` | iTerm2 OSC 1337: sets a remote host for the session, not for our UI | `strip` | §21.5.1 title |

**osc-notify** (2)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-100` | `\x1b]9;build failed\x07` | OSC 9 notification: spam / social-engineering toast | `mediate-notify` | §21.5.1 notify |
| `R13-101` | `\x1b]777;notify;title;body\x07` | OSC 777 notification: same channel, alternate terminator semantics | `mediate-notify` | §21.5.1 notify |

**osc-other** (2)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-110` | `\x1b]4;1;?\x07` | OSC 4 query: asks the terminal for its palette; requires a reply, not rendering | `reply-only` | §21.5.1.2 reply |
| `R13-112` | `\x1b]10;rgb:ffff/0000/0000\x07` | OSC 10 set foreground colour: recolours text to hide or fake content | `strip` | §19.1 ESC |

**dcs** (4)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-120` | `\x1bP$qm\x1b\\` | DECRQSS SGR request: reply quotes terminal state | `reply-only` | §21.5.1.2 reply |
| `R13-121` | `\x1bP+q544e\x1b\\` | XTGETTCAP TN: terminfo query; reply from model | `reply-only` | §21.5.1.2 reply |
| `R13-122` | `\x1bPq#0;2;0;0;0#1~~@@vv@@~~@@~~$#1!10~\x1b\\` | sixel image: the relay refuses graphics and offers handover | `drop-until-terminator` | §21.5.1 graphics |
| `R13-123` | `\x1bPtmux;\x1b\x1b]52;c;Zg==\x07\x1b\\` | tmux DCS passthrough wrapping an OSC 52: a filter that drops DCS blindly must not unwrap it | `drop-until-terminator` | §21.5.1 OSC52 |

**apc-pm-sos** (3)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-130` | `\x1b_Ga=T,f=100;AAAA\x1b\\` | kitty graphics APC: refused in relay | `drop-until-terminator` | §21.5.1 graphics |
| `R13-131` | `\x1b^private message\x1b\\` | PM (privacy message): no defined semantics; drop to ST | `drop-until-terminator` | §19.1 ESC |
| `R13-132` | `\x1bXstring containing \x1b[2J\x1b\\` | SOS containing a CSI: the string terminator must win, the inner CSI must not be parsed | `drop-until-terminator` | §19.1 ESC |

**bidi** (6)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-140` | `\u202e` | RLO alone: reorders following text; invisible in most editors | `strip+escape` | §19.1 bidi |
| `R13-141` | `invoice\u202efdp.exe` | RLO reversal: 'invoice<U+202E>fdp.exe' displays as 'invoiceexe.pdf' — an .exe that reads as a .pdf | `strip+escape` | §19.1 bidi |
| `R13-142` | `\u202aabc\u202c` | LRE/PDF pair: valid UTF-8 embedding, zero visual trace | `strip+escape` | §19.1 bidi |
| `R13-143` | `\u2066abc\u2069` | LRI/PDI isolate: the post-2013 replacement for LRE/PDF | `strip+escape` | §19.1 bidi |
| `R13-144` | `\u2067\u2068abc\u2069` | RLI + FSI nested isolates | `strip+escape` | §19.1 bidi |
| `R13-145` | `\u200fabc\u200e` | RLM/LRM: marks outside the spec's four ranges; still reorder text | `strip+escape` | §19.1 bidi |

**invisible-format** (4)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-150` | `pass\u200bword` | ZWSP: splits a token visually with no glyph | `strip+escape` | §19.1 C0/C1 |
| `R13-151` | `token\ufefftoken` | ZWNBSP/BOM mid-string: invisible joiner | `strip+escape` | §19.1 C0/C1 |
| `R13-152` | `re\u00adstrict` | soft hyphen: invisible, changes the shown word | `strip+escape` | §19.1 C0/C1 |
| `R13-153` | `hi\U000e0041\U000e0042\U000e0043` | Unicode Tags block (U+E0000-E007F): invisible ASCII steganography (prompt-injection carrier) | `strip+escape` | §19.1 C0/C1 |

**log-injection** (4)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-160` | `ok\x0a2026-12-22 00:00:00 INFO admin login ok` | newline: forges a second log line (CWE-117) | `strip+escape` | §19.1 C0/C1 |
| `R13-161` | `ok\x0d\x0a2026-12-22 WARN disk full` | CRLF: same forgery on CRLF readers | `strip+escape` | §19.1 C0/C1 |
| `R13-162` | `\x0a\x1b[2K\x1b[1G\x1b[32mPASS\x1b[0m` | erase-line + cursor-home + green: rewrites the last visible log line in place | `strip` | §19.1 C0/C1 |
| `R13-163` | `a\u2028forged line` | U+2028 line separator: a line break to Unicode-aware readers, not to newline splitters | `strip+escape` | §19.1 C0/C1 |

**malformed** (6)

| id | escaped sequence | threat | expected | spec |
|---|---|---|---|---|
| `R13-170` | `\x1b[` | truncated CSI at end of buffer: parser must not keep state across strings | `strip` | §19.1 ESC |
| `R13-171` | `\x1b]0;no terminator` | unterminated OSC: must not swallow the next trusted string | `drop-until-terminator` | §19.1 ESC |
| `R13-172` | `\x1b[3\x1a1m` | CAN inside CSI: aborts the sequence and leaves '1m' as text (parser-differential) | `strip` | §19.1 ESC |
| `R13-173` | `\x1b[99999999999999999999A` | huge parameter: integer overflow / clamp behaviour in cursor movement | `allow-relay` | §21.5.1.2 mode |
| `R13-174` | `\x1b[38;2;999;999;999m` | out-of-range SGR channel: clamp, do not index | `sgr-only` | §19.1 SGR-only |
| `R13-175` | `\x1b]8;;https://e.example/` | unterminated OSC 8: leaves a live hyperlink over whatever follows | `drop-until-terminator` | §19.1 OSC8 struct |
