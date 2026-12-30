# Security, writes, budgets and testing

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


## 19. Security and privacy

> **In brief** — *Concept:* who may do what: the trust boundary, agent identity and grants, path containment, execution, secrets, audit and reversibility, elevation, out-of-scope, multi-user sessions, hosted programs · *Basis:* C4; the source's security constraints; the environment variable visibility probes · *Stance:* least privilege per agent; path containment by root; secrets are handles; every change audited and reversible · *Implementation:* grants as records (roots, operations, exec, network); 10-second audited reveal for a secret in the UI · *Edges:* not yet reviewed; the trust model of hosted TUIs is the newest subsection

### 19.1 Trust boundary

The daemon is a same-user process. That is a *convenience* boundary, not a security one: any process
running as the user can read the files directly. The boundary that matters is between the **agent**
(an untrusted client by default, because its instructions come from a model and from content it
reads) and the **user's files**. Everything below is about that boundary.

| Asset | Threat | Control |
|---|---|---|
| Config files | an over-eager agent edits the wrong key, or clobbers the file | grants, dry-run, anchored patches, CAS, snapshots, undo, audit (V56 is the failure record: a 1.9 KB settings file replaced by `{"env":{}}`, 15 bytes, valid JSON, silent) |
| Secrets in configs | leaked into the index, a preview, a log, or an embedding | `@secret` classification before indexing (§19.5) |
| The machine's execution surface | `exec` used as a shell | argv-only, allowlist, no interpolation, timeout, cap (§19.4) |
| Path containment | `..`, absolute paths, symlinks out of a root | canonicalise then prefix-check, directory-anchored open (V45), `E_UNSAFE_PATH` |
| The user's attention | confirmation fatigue | confirm only where a grant requires it; everything else is audited and reversible |
| Untrusted file content | prompt injection via file text | content is data: returned masked or as strings, never executed, never interpreted as an instruction (§19.3) |

**Round-14 (C87-11).** A mandatory **TUI Output Sanitizer** sits at the render boundary: every
non-hosted string (paths, config values, comments, tool stdout, `--help`) is stripped of C0/C1
control bytes, ESC sequences and Unicode Bidi overrides (`U+202A–U+202E`, `U+2066–U+2069`) or
visually escaped before ratatui placement. OSC 8 hyperlinks are re-emitted only from validated
`{scheme ∈ {http, https, file}, percent-encoded URI without C0/C1/ST, id}` structs; in a relay pane
they are stripped. `display`-role tool output (`bat`, `delta`, `glow`, `eza`) goes through an
SGR-only parser into `Span`s; all other CSI/OSC/DCS/APC is removed.

### 19.2 Agent identity and grants

```toml
# ~/.config/codex/agents/hermes.toml
id = "hermes"
token_file = "~/.config/codex/agents/hermes.token"    # 0600, one random 32-byte token
roots = ["~/.config/fish", "~/.config/zsh", "~/Library/Application Support/Codex"]
write = true
exec = { allow = ["git", "jq"], max_output = "1MB", timeout_ms = 10000 }
network = false
confirm = "outside_roots"      # never | outside_roots | always
```

- Identity is *(uid, token)*: the uid the kernel reports for the socket peer, plus the token
  presented by the bridge — never `clientInfo.name`, which any client can claim. One bridge process
  per agent config, launched with that config. In `machine` mode the token file lives in the user's
  own `~/.config/codex/agents/`, so a token can only ever name an agent *of that user* (§19.9).
- Defaults for an unknown agent: `write = false, exec = false, network = false`, roots = none
  (nothing readable outside `fn.*`). A first-time client gets a refusal naming the file to create.
  **A network peer is an agent too** (§37.4): its requests carry a grant (capability, scope,
  local user, expiry) and the same default-deny applies; `network = false` means the agent cannot
  use the network either.
- `write = true` grants writes **inside** the roots only; a write outside is `E_GRANT_DENIED`, and
  `confirm = "outside_roots"` is what turns a refusal into a confirmation request for a specific
  path instead.
- The user's own TUI/CLI is not grant-limited (it is the user), but still goes through validation
  and snapshotting — the safety is in the write path, not in the caller.

**The handshake is cheap and durable (v1.1, from C77).** One token in a per-agent file, obtained
once, is what keeps arbitrary processes out of the daemon; it is *preserved* across a daemon
restart, an upgrade, a dropped connection and a client restart — the token, the agent name and
the session survive, so a killed client comes back and asks for its jobs (`contract.watch`,
§16.12) without a fresh handshake. Re-authentication is not requested on reconnect; it is
requested when the token is unknown, expired or revoked (D15's grant model, unchanged). The grants
that go with the token persist the same way.

### 19.3 Path containment

```
1 reject if the path is not under one of the granted roots, lexically.
2 canonicalise: resolve every symlink component (realpath).
3 reject if the canonical path is not under canonical(root).  (V45: escapes via symlink are refused)
4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU).
5 fstat: reject non-regular files, nlink > 1 without --break-link, size over cap.
6 classify the target against the managed rules (§24.8) before touching it.
```

The ordering matters: canonicalising after opening is a TOCTOU hole, lexically checking before
canonicalising lets `~/link → /nix/store` through. Both mistakes are common; both are in the tests.

**Round-14 (C87-3).** Containment is descriptor-anchored: each granted root is opened once as an
`OwnedFd`; traversal is component-by-component `openat(dirfd, seg, O_NOFOLLOW | O_DIRECTORY |
O_CLOEXEC)` (or Linux `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)`), ending at
`openat(parent_fd, leaf, O_NOFOLLOW | O_CLOEXEC)`. Canonical paths come from `F_GETPATH` (macOS) /
`/proc/self/fd` (Linux); deny sets and leases key on `(st_dev, st_ino)` + NFC case-folded parent on
case-insensitive volumes. The lexical pre-check is removed. Refusal is **by mount type**, not by errno (v3.0, D145): a network or
FUSE mount is identified from the mount table and fails closed with `E_UNSAFE_PATH` unless
`--allow-network-fs` (CAS-only) is passed. A `flock` returning `ENOLCK`/`EOPNOTSUPP` still fails closed,
but on Linux NFS `flock` returns `EAGAIN` on contention exactly as a local lock does and the directory
`fsync` is a no-op, so the errno test alone never fires (P4).

### 19.4 Execution

- `exec` and `bin.*` take argv, never a shell string. There is no `sh -c`, no `eval`, no globbing by
  us.
- The child gets an environment built from a fixed list (`PATH` from the daemon's own, `HOME`,
  `LANG`, `TERM` when a TTY is requested) — not the caller's, not the graph's.
- Binary allowlist per grant; `max_output` (default 256 KB) truncates with a marker; timeout kills
  the process group.
- Output that is returned to the model is labelled as untrusted text in the card (`@desc_origin =
  "tool_output"`), because a tool's stdout is a classic injection vector.

**Round-14 (C87-4, C87-11, C87-37).** The child environment is the toolcard-declared allowlist
(§14.4 plane values for the toolchain, `LC_ALL=C` for parsing-sensitive calls) minus every
`@secret` cell unless the contract explicitly binds an `@secret:<handle>` with matching grant;
`max_output` is `min(grant cap, global 256 KB)`. Every agent-initiated `exec`/`tool` runs in an OS
sandbox: Linux Landlock + `PR_SET_NO_NEW_PRIVS` + seccomp net-deny when `network = false`; macOS
restricted `posix_spawn`/Seatbelt and an fd-inheritance allowlist. Children spawn in their own
process group (`setpgid(0, 0)`) under the job shim; tree kill uses cgroup-v2 `cgroup.kill` (Linux)
or `proc_listchildpids`/kqueue (macOS). Outputs for generic `CommandProxy` prefer `-z`/`-0`/JSON
codecs; relative names starting with `-` are prefixed `./` when a card lacks verified `--` support.

### 19.5 Secrets

- Classification at parse time, per key name (`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`,
  `PRIVATE_KEY`, `AUTH`) and per value shape (PEM blocks, `sk-…`, `ghp_…`, `AKIA…`, long
  base64/hex runs). The node gets `@secret = true`.
- Effects: `@value` previews are masked (`sk-…` → `••••••`), the value is excluded from tantivy
  text and from vectors — *before* embedding, not after, because a secret's embedding is a
  fingerprint that survives redaction — audit lines record a hash, never the value, and `resolve`
  returns the mask unless the caller is the user's own CLI with `--reveal`.
- No secret is ever requested through elicitation form mode; that is forbidden by the current MCP
  revision (V43) and the rule is the same.
- `recall` must not be a oracle for secret values: a query that matches a masked node returns the
  card with a mask and `@secret`.

**Round-14 (C87-5, C87-4).** Every chunk (parsed or unparsed), journal record, snapshot and audit
line passes the shared `SecretScrubber` before indexing/logging; the denylist covers `.netrc`,
`.pgpass`, `*.pem`, `*.key`, `id_*`, `.aws/credentials`, `.docker/config.json`, `kubeconfig`,
`*.kdbx`; matches become `<REDACTED:secret>` and the chunk is marked non-embeddable. Raw `fs.*`
reads by an agent run the same redaction over files that have a writable config adapter and are
masked unless the caller is the user with `--reveal`; an agent needs an explicit `fs.raw` grant to
read plaintext. `@secret:name` handles are delivered by inherited read-only fd/`memfd`, never argv;
env injection only when the card declares it and the user consents. State and cache roots are
`0700`, files `0600`, checked at startup.

### 19.6 Audit and reversibility

Append-only JSONL at `state/audit.jsonl`, one line per attempt (allowed or refused):
`{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings}`. Rotated at 16 MB,
five kept. `codex audit --since 1h --path config` reads it. Combined with snapshots (§24.6), every
successful write is undoable and every refused one is explainable after the fact. This is the
answer to "why did my config change at 3am" — a question the source never asks but which the
agent-facing design makes inevitable.

**Round-14 (C87-30).** `audit.jsonl` and `.session` records carry `prev_hash` (BLAKE3), making
both tamper-evident hash chains verified by `codex audit --verify` / `codex session check`.

### 19.7 Elevation

Never a root daemon (D17), and in the default case nothing is elevated at all: the daemon runs in
user space, the agent never holds root, and the one place `sudo` is expected is the one-time
installation the user runs (the Nix installer) — after which package management works rootless;
the second is a deliberate choice to install as a system service (§18.3). At most one elevation,
at most once (C78). `codex-elevated` is a separate small binary invoked through `sudo` with
an argv allowlist (a fixed set of subcommands: `set`, `append`, `remove`, `file-replace`), no shell,
no path wildcards, every argument validated by the same `codex-write` gate. It writes the audit
line through the user's daemon when it can (identifying itself as `agent="elevated"`). This gives
`/etc` writes a path that is auditable and still refuses blindly following symlinks.

**Round-14 (C87-4).** `codex-elevated` loses `file-replace`: it accepts only validated adapter
edits on a compiled-in system-path allowlist (`/etc/shells`, `/etc/paths.d/*`, `/etc/manpath.d/*`,
`/etc/hosts`, `/Library/LaunchDaemons/dev.codex.*`, `/etc/systemd/system/codex.*`), scrubs all
`CODEX_*`/`XDG_*` env, refuses symlinks on every component, never loads user config/plugins, and
never connects to the user's daemon socket as root. It emits its audit record to stdout or a
root-owned `/var/log/codex-elevated.jsonl` for the unprivileged caller to ingest.

### 19.8 Out of scope

No network listener in v1 (stdio + UDS only, V44). No sandboxing of the daemon itself. No protection
against a same-user process that reads the files directly — it does not need us for that.

### 19.9 Multi-user sessions (C4)

The isolation rule for the machine daemon, stated so that the `machine` mode of §6.2 is not a hole:

| Between | Rule |
|---|---|
| a worker and its user | the worker runs as that uid, socket `0600` in a `0700` dir; nothing else can connect to it |
| a worker and `codexd` | `codexd` accepts only peers whose uid is not root and matches the worker's declared uid; the check is on every request, from the kernel, not from a header |
| user A's session and user B's files | `E_FORBIDDEN`: a session's roots are its own uid's home plus T0. Another home is outside roots even when the mode bits would allow reading it (§19.3 rule 1) |
| user A's session and user B's index | T2 entries never leave the worker that built them; `codexd` indexes T0 only and holds no user text |
| an agent and its user | grants are stored under that user's config, keyed `(uid, agent_id)`, and cannot be copied to another uid |
| the audit log | per user, in that user's state dir; `codexd`'s own log holds only machine-level events |

The T0 index is shared because it is identical for everyone — and because it contains only system
content, sharing it reveals nothing about any user. That is the whole reason the split is by tier.

No cross-user queries, no "list all users", no shared aliases, no shared history. If a later version
wants a shared component view it is an explicit, opt-in export, not a default.

**Round-14 (C87-18, C87-30).** `machine` mode's `_codex` broker is retired everywhere: each user's
daemon `mmap`s read-only shared model weights and T0 seed indexes from a machine cache (populated
by package install or an optional `codex seed-sync`), so sharing goes through the OS page cache with
no broker process or cross-user IPC; `D21`'s broker split and `Q18` are closed (D21 amended). Peer
credential checks are connect-time `SO_PEERCRED`/`getpeereid` plus `SO_PEERPIDFD`/`LOCAL_PEERTOKEN`,
not per-request identity claims. The `Epoch { t0, user }` split keeps user mutation rates private.

### 19.10 Hosted programs (C17)

A host pane (§21.5) runs a third-party program as the user — `lazygit` on the user's repo, `fresh`
on a file, `htop` on the machine. That program is **outside the write gate**: its edits are not
planned, snapshotted or reversible by §24, and the pane says so (`unmanaged` badge on its header).
Four rules keep that honest and bounded:

1. **Launch is audited.** `(tool, argv, cwd, start, exit, duration)` is one audit record, even
   though the file effects are the tool's own.
2. **No secret passes through by default.** A `@secret` value is not injected into a host pane's
   environment; the tool resolves its own credentials from the same files it would read anyway.
3. **The relay is a terminal, not an interpreter.** Keystrokes go to the child's pty verbatim
   (subject only to the global key map, §21.3); nothing typed into a host pane is evaluated by the
   graph or by `codex-lang`.
4. **The host registry may opt a tool back in.** A recipe can declare `tools.<x>.wrap = true` and
   route the tool's writes through the gate only when the tool has a hook that allows it — off by
   default, per tool, recorded.


---

# Part III — The system end to end

*Chapters 20–23: the execution chain end to end · the terminal workspace · sessions and the journal · the agent surface*

**What this part answers.** the system as it runs: the twelve stages of one request from entry to undo, the workspace the person works in (panes, bars, find, glyphs, themes, motion), what is recorded and how it is queried, and the agent's turn end to end.

**Boundary.** Narrative and interface, not mechanism. The algorithms are Part IV; the components' contracts are Part II.

**Commentary.** Read chapter 20 first: it is the one place where the parts meet, and the stage table says which chapter answers each row.

---

## 24. Subsystem: write path

> **In brief** — *Concept:* the write path: the operations, the gate, anchored plans, validation, the exact commit sequence, history and rollback, coalescing, and refusals · *Basis:* C12 on anchors; the fsync probes (fsync vs F_FULLFSYNC) · *Stance:* no byte reaches disk unvalidated; a snapshot precedes every commit; status `committed` means durable, status `accepted` means validated in the overlay (bounded commit ≤ 250 ms) · *Implementation:* write to temp, fsync, rename, then record the snapshot and the intent (D20) · *Edges:* managed files (nix store, Homebrew kegs, cfprefsd, apt units) are refused with a reason

This is the only subsystem that can destroy user data, and the only one the source called
"complexity" (T3). It is specified as an ordered gate: each step either produces the next artifact
or refuses with a reason.

### 24.1 Operations

| Op | Meaning | Example | Refusals specific to it |
|---|---|---|---|
| `set path = value` | replace the value at the cell | `set shell.fish.config.paths = [...]` | value fails the node's declared type |
| `set path += value` | append to a list value (or add a key to a map) | `set shell.fish.config.paths += "/opt/homebrew/bin"` | value not a list/map; key already present (map: use `=`); duplicate element (warning, no write) |
| `set path -= value` | remove from a list / delete a key | `set shell.fish.config.paths -= "/usr/local/bin"` | element absent (warning, no write) |
| `rollback path` | re-apply the previous value (`-n` steps) | `rollback shell.fish.config.paths` | no history; file changed since (conflict) |

Not in v1: creating a new file (`fs.x = …` → `E_NOT_WRITABLE` with hint: `codex new`), renaming,
chmod/chown (hint: `bin.chmod` through `exec`), writing to binary plists, deleting files.

### 24.2 The gate

```
1 resolve      cell path → node, source file, adapter, anchor            or E_NOT_FOUND
2 recognize    op supported by the adapter for this node kind            or E_UNSUPPORTED_FORMAT
3 authorize    grant covers root + op + value size (+ confirm if asked)   or E_GRANT_DENIED
4 plan         adapter.plan → Patch{anchor, base_hash, replacement, warnings}  or E_ANCHOR_GONE
5 validate     adapter.validate(old, new, patch) — see §24.4             or E_VALIDATION
6 overlay      value visible to reads immediately; state = Dirty          (ack returns here)
7 commit       §24.5, serialised per file, coalesced
8 publish      snapshot, history, epoch++, index delta, audit line
```

Steps 1–5 are synchronous and must fit in the ≤ 5 ms ack (NFR3) for config files under 1 MB. A
file above the parse cap (default 4 MB, configurable) is refused with `E_TOO_LARGE`; the cap is a
performance boundary, not a correctness one.

**Round-14 (C87-2, C87-6).** The acknowledgement is explicit: `status: "committed"` means durable;
`status: "accepted"` means validated in the overlay (bounded commit ≤ 250 ms). Single-cell
MCP/CLI `mutate` defaults to a synchronous `committed` reply (≤ 50 ms p50, ≤ 250 ms p99); the 25 ms
async coalescing window is restricted to explicit batch contracts. Dirty overlay entries are
isolated per `(client_id, patch_id)` (Read Committed for peers, Read-Your-Writes for the writer);
a failed async commit emits `write.failed`. `NFR3` now distinguishes `plan+validate ≤ 5 ms` from
`durable commit ≤ 50 ms p50 / 250 ms p99`.

### 24.3 Plans are anchored, not positional

A `Patch` is:

```
Patch {
  file:        PathBuf,
  base_hash:   Blake3,            // of the whole file at plan time
  anchor:      Anchor,            // structural: (kind, selector), e.g. ("variable_assignment", "PATH")
  replace:     ByteRange,         // derived at commit from a fresh parse, then verified
  replacement: String,            // the exact bytes to splice, including indentation
  warnings:    Vec<Warning>,      // multiple writers, ambiguity, deprecated form
  result_hash: Blake3,            // computed during validation
}
```

Why anchored: a queued patch must survive another patch to a different key of the same file, and
must fail cleanly (not write at a stale offset) when a third party edited above it. Offsets are a
*derived* property of (anchor, current content) — never stored across an await.

**Multiple writers.** `PATH` in fish is frequently set by `fish_add_path` lines, a `set -gx PATH`
and possibly `conf.d/` files. The planner returns all anchors it finds, picks the one that is
effective last, and emits a `multi_writer` warning naming the others. It does not silently pick
one. Where the value is genuinely ambiguous, `E_AMBIGUOUS` with candidates is the answer.

**Creating a missing key.** Defined once, per format, so that no adapter invents a house style:
JSON/TOML — insert as the last member of the enclosing object/table, copying the indentation and
separator style of its last member; fish — append a `set -gx NAME value` line after the last
top-level statement; INI/dotenv — append `key = value` at end of section/file, with the file's
existing `=` spacing; YAML — refused in v1 (§7.3).

### 24.4 Validation before any byte reaches disk

`validate(old_bytes, new_bytes, patch)` must pass all of:

| Check | Rule | Failure |
|---|---|---|
| W1 reparse | the adapter parses `new_bytes` with zero errors | `E_VALIDATION`, with the span |
| W2 semantic | `resolve(new_doc, target) == requested value` (type-strict; `"4"` ≠ `4`) | `E_VALIDATION` |
| W3 untouched region | token-level diff of everything outside `replace` is empty; reparse gives the same node shapes there | `E_VALIDATION` — this is the guard against "the writer reformatted my file" (V56) |
| W4 line endings | per-line endings preserved; mixed endings stay mixed (the reference implementation's behaviour, V54) | refuse rather than normalise |
| W5 BOM / encoding | a leading BOM is preserved; non-UTF-8 is refused, not transcoded | `E_ENCODING` |
| W6 size | result ≤ parse cap, file ≤ 4 MB | `E_TOO_LARGE` |
| W7 mode | the target is a regular file, not a device/fifo/socket, nlink ≤ 1 unless the user confirms (hardlink: writing would break the link) | `E_UNSAFE_PATH` |

### 24.5 Commit: the exact sequence

*(Round 14, C87-1, C87-3, C87-37 — the corrected sequence. The previous target-`flock` ordering is
withdrawn.)*

1. **Take the sidecar lock**: a never-unlinked lockfile under `state/run/locks/<blake3(canonical
   path)>.lock` keyed by `(parent_dev, parent_ino, NFC-folded basename)`, `O_CREAT` + `flock`
   (non-blocking retry 250 ms). `flock` on the target inode is not used: `rename` would unlink it.
2. **Re-read and hash.** If `!= base_hash` → `E_CONFLICT` (§9.4). Re-verify `(st_dev, st_ino)` of
   the target against the open fd.
3. **Create the temp in the same directory** with `openat(parent_fd, ".codex.<pid>.<rand>.tmp",
   O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600)`. A non-writable parent is
   `E_DIR_NOT_WRITABLE` (opt-in `--in-place` snapshots first); stale dead-PID `.codex.*.tmp` files
   are swept at startup and on commit error.
4. **Write the new bytes first**, then copy metadata — a 0600 creation mode must not win, but
   `fchmod` must not follow `system.posix_acl_access`:
   - Linux: fd-based `fchown` (best-effort, ignore `EPERM`) → **`fchmod` first** →
     `flistxattr`/`fgetxattr`/`fsetxattr` only `user.*` and `system.posix_acl_access` **last**;
     `EOPNOTSUPP` is a clean no-op; `security.*` failures warn, never abort.
   - macOS: check `st_flags & (UF_IMMUTABLE | SF_IMMUTABLE)` (refuse with `E_FORBIDDEN` + `chflags`
     hint); `COPYFILE_STAT | COPYFILE_ACL`; copy xattrs skipping `com.apple.provenance`,
     `com.apple.decmpfs`, `com.apple.macl`.
5. **Durability**: `fcntl(tmp_fd, F_BARRIERFSYNC)` on macOS (~0.5–1 ms ordering barrier; **v3.0 measured**: `F_BARRIERFSYNC` 432 µs p50 vs `F_FULLFSYNC` 3,805 µs; APFS write 4.95/7.99 ms p50/p99; Linux commit ext4 3.136/4.230 ms, xfs 0.830/1.795 ms, NFS 2.746/9.073 ms with a no-op directory `fsync`) /
   `fdatasync` on Linux.
6. **Snapshot both** `old_hash` **and** the post-commit `new_hash` content-addressed in
   `state/snapshots/` (a CoW `clonefile(2)`/`FICLONE` fast path for files > 1 MB on APFS/Btrfs/XFS (**v3.0 measured**: ext4 returns `EOPNOTSUPP`; `RWF_ATOMIC` is `EOPNOTSUPP` on every Linux device tested),
   falling back to `.zst` on `EXDEV`/ext4). The post-commit bytes are the ancestor required by the
   three-way rollback of §24.6.
7. **`renameat(parent_fd, tmp, parent_fd, leaf)`**, then `F_FULLFSYNC` on the parent directory
   (macOS) / `fsync` (Linux).
8. **Verify**: re-read, hash, compare to `result_hash`. A post-rename mismatch is an **external
   concurrent modification**: emit `overwritten_by_other` + `E_CONFLICT_POST_COMMIT` with the
   snapshot handle — never auto-restore over the third party's file (the old auto-clobber is
   withdrawn).
9. **Publish**: record `{epoch, old_hash, new_hash, agent, ts, op}`; `epoch += 1`; insert
   `(canonical_path, new_hash, expires_at = now + 2 s)` into `own_writes` **before step 7** (the
   insertion is part of the commit contract; step 9 only publishes); invalidate the node and its
   ancestors; enqueue the index delta; append the audit line; emit a change event.

### 24.6 History and rollback

- `@history` is per cell: `[{epoch, value, agent, ts}]`, ring depth 8 in memory, older entries
  read from the snapshot log on demand.
- `rollback path` computes a patch that sets the cell back to the previous value — a *re-application
  intent*, planned against current content (D20). If the previous value no longer fits the file's
  current shape, it fails with `E_CONFLICT` rather than writing.
- `rollback --file path@hash` restores whole-file bytes from a snapshot, through §24.4 validation and §24.5 steps 1–9
  so that the restore is as safe as any other write. It is a **three-way** restore (v1.1, from
  C81): the base is the snapshot, the current file is compared with it, and edits made by anyone
  else since our write are kept — a revert of *our* change, not a wipe of the file. If the three
  versions conflict on the same hunk, the rollback stops with `E_CONFLICT` and shows the hunk.
- Rollback does not undo *side effects* (a `brew` install, an `exec`). It is stated in the CLI help
  because the word "rollback" carries an expectation the graph cannot meet for commands.

**Round-14 (C87-1, C87-6) — the three-way rollback is well-defined.** `rollback --file path@hash`
runs the full §24.4 validation (`W1–W7`) and §24.5 steps 1–9, including the sidecar lock and CAS.
Its inputs are `merge3(ancestor = new_bytes, ours = old_bytes, theirs = disk_now)` — the ancestor is
the **post-commit** snapshot of step 6, `ours` the pre-commit snapshot, `theirs` the file now; the
merged bytes must re-parse through the adapter (`E_VALIDATION` on structural corruption even when
`diff3` finds no hunk conflict). If a hunk conflicts, stop with `E_CONFLICT` and show it. Undo/rollback
of side effects follows the `CompensationClass` of §15.5; `txn~undo` replays only committed per-item
compensations. The old "steps 4–9" and "base is the snapshot" text is superseded.

### 24.7 Coalescing, ordering, and what the ack means

The reply to `mutate` is:

```json
{"ok": true, "status": "accepted", "patch_id": "p_7f3", "path": "shell.fish.config.paths",
 "new_value_preview": ["./local/bin", "/opt/homebrew/bin"], "commit_by": 1734700000,
 "warnings": []}
```

`status` ∈ `accepted` (acked, not yet on disk) · `committed` (on disk and verified) · `unchanged`
(target already had this value; no write) · `conflict` · `rejected`. Single-cell `mutate` now replies `committed` synchronously by default (≤ 50 ms p50); `accepted` is
returned only for explicit batch contracts (round 14, C87-2).

### 24.8 Refusals, and what the caller is told instead

| Condition | Code | Hint the caller gets |
|---|---|---|
| Target resolves into `/nix/store` (symlinked dotfile) | `E_MANAGED` | "managed by home-manager: the value comes from <flake path>; edit the module, or `set --detach` to break the link (next activation will move your file to *.backup)" (V33) |
| Target is a macOS preferences domain | `E_MANAGED` | "owned by cfprefsd; use `defaults write <domain> <key> -<type> <value>`" (V34) |
| `/usr/bin/...`, SIP-protected | `E_FORBIDDEN` | "protected by SIP; not writable even as root" (V35) |
| Under `/etc`, `/Library`, `/usr/local/etc` and not ours | `E_NEEDS_ELEVATION` | exact `sudo codex-elevated set …` command line (D17) |
| Homebrew keg file (`/opt/homebrew/...`, `@managed_by=brew`) | `E_MANAGED` | "package-owned; the owning config is <path>; this file will be replaced on upgrade" |
| T0 file whose owner is `root` and mode `0444` | `E_NOT_WRITABLE` | the owner/mode and the elevation hint |
| File has a pre-existing parse error in the adapter | `E_PARSE` | span + "refusing to edit a file that does not parse; quoting this range would lose text" (V56) |
| Format has no writable adapter (YAML, binary plist, CSV) | `E_UNSUPPORTED_FORMAT` | the format and the read-only status |
| Path escapes its root after symlink resolution | `E_UNSAFE_PATH` | the resolved target and the root (V45) |
| Value fails the node's declared type | `E_VALIDATION` | expected type and the declaring schema |
| Node is `@secret` | `E_SECRET_MASKED` | "value is a credential; plaintext read/write requires an explicit `--reveal` in the TUI" |
| Target is a hard link (nlink > 1) | `E_UNSAFE_PATH` | "nlink=2; replacing breaks the link; pass `--break-link` to proceed" |
| Another process holds the lock | `E_BUSY` | retry after n ms |
| Value would exceed cap | `E_TOO_LARGE` | the cap and the actual size |

### 24.9 §24A File Write Gate and §24B Resource/API Mutation Gate (round 14, C87-20)

§24 is two gates sharing one envelope (authorization, audit, txn, compensation):

- **§24A File Write Gate** — the anchored CST patch pipeline of §24.2–§24.8: content-hash CAS,
  metadata-preserving atomic rename, snapshot, three-way rollback.
- **§24B Resource/API Mutation Gate** — for imperative OS mutations (`container.*`, `defaults
  write`, `launchctl`, `net.reconfig`, `pkg` installs, `dev.edit.agent` transforms): state-query
  precondition, logical resource lease (`container:docker:<name>`, `defaults:<domain>:<key>`,
  `net:dns:<service>`), read-only diff/simulation, consented argv under a child sandbox,
  postcondition verification, and a compensating inverse (or explicit `compensable: false`).
  §12.7, §10.4, §14.7 and §11.6 route through §24B; `mutate`/`exec`/script assignments are
  single-node `Contract` sugar through the same §28 lease table. §24B refusals use the §17.3 error
  taxonomy (`E_UNSAFE_PATH`, `E_DIR_NOT_WRITABLE`, `E_TCC_DENIED`, …).

## Annex C — Non-functional requirements

> **In brief** — *Concept:* the non-functional requirements in prose: the qualities the system must have beyond function · *Basis:* probes from the research annexes; the numeric budgets live in §I · *Stance:* each NFR is measurable and cites the bench that would show it · *Implementation:* NFR1–NFR64, the newest from the grounding, plane, motion and contract rounds · *Edges:* this chapter has not been reviewed; its numbers are inherited from host measurements

Budgets are stated with the point at which they are measured, because a latency number without a
measurement point is decoration.

| ID | Requirement | Target | Measured at |
|---|---|---|---|
| NFR1 | Cold start | daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall | process start → first response |
| NFR2 | Read latency | cached `@value` ≤ 1 ms p50 · first parse of a 50-line config ≤ 5 ms | inside daemon, after warm-up |
| NFR3 | Write latency | plan+validate ≤ 5 ms p99 · synchronous `committed` ≤ 50 ms p50 / ≤ 250 ms p99 · `accepted` ack ≤ 5 ms | ack = tool reply; commit = rename complete |
| NFR4 | Offline | every feature works with no network except explicit opt-ins: description fetch (D9), `ensure` installs (§15.4), `net.addr.public`/`net.probe` (§14.7), catalogue refresh (§13.9), model download (§29.2), `self-update` (§18.5) — all off by default in a sandboxed config | air-gapped run of the test suite |
| NFR5 | Footprint at idle | private RSS ≤ 60 MB (index pages mapped, not resident); no model session held when idle > 30 s | 5 min after last query |
| NFR6 | Disk | model ≤ 200 MB (jina code q ≈ 162 MB, V22); reranker optional and separate (≥ 1.1 GB); index ≤ 400 MB at 300k nodes (1-bit-only lite ≤ 165 MB; int8 rescore opt-in) | `du` of the cache dir |
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §19.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one self-contained binary per platform linking only OS base libraries (macOS dynamic system libs are unavoidable; mirror `dlopen`-free builds where possible, replace `libudev` with pure-Rust netlink); optional `codex-elevated` helper; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§J) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |
| NFR13 | Endpoint-side composition (C5) | a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500 | endpoint bench against a 100k listing |
| NFR14 | Lite model (C14) | `lite` tier RSS ≤ 300 MB and disk ≤ 300 MB; `full` tier is uncapped by policy but must still load lazily | RSS after first query, per tier |
| NFR15 | Session isolation (C4) | a session of uid A cannot read, list, recall or mutate any path of uid B: 0 leaks over the adversarial suite | test: two uids, planted file in B's home |
| NFR16 | Supported configurations | the matrix of §I.4 is what CI runs; a configuration not in the matrix is "works if it works", not supported | CI matrix |
| NFR17 | Workspace responsiveness (C18, C22) | input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only | test rig with a synthetic 60 Hz pty producer | 
| NFR18 | Host pane overhead (C17) | keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback | bench, 80×24 and 200×50 panes |
| NFR19 | Bar budget (C20) | a bar refresh ≤ 2 ms p95 amortised, no segment blocks the UI thread > 50 ms; every segment's worst-case cost stated in its registry entry | bench at 1 s tick with the default segments, 10k-file repo |
| NFR20 | Find modal (C21) | keystroke → first results ≤ 30 ms p95 over 300k index entries; no typing stall on a cold index (results stream per section) | bench with the 300k fixture |
| NFR21 | Colour fidelity (C22) | every screen is usable with 16 colours (meaning never carried by colour alone); truecolor → 256 → 16 degradation is automatic | golden tests at the three depths |
| NFR22 | Restore after handover (C17) | the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM | scripted kill at each stage, then `stty sane` check and a fresh TUI start |
| NFR23 | Journal append (C24) | step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close | bench with a 1 kHz step generator |
| NFR24 | Journal crash (C25) | at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic | SIGKILL at random points; `session check` reports one truncation |
| NFR25 | Journal query (C26) | card read ≤ 1 ms per file; 10k cards filtered ≤ 100 ms warm; a 1k-step session loads ≤ 90 ms | fixture of 10k sessions |
| NFR26 | Journal size (C25) | card ≤ 8 KiB fixed; a 1k-step session ≤ 1 MB of JSONL typical | size of the fixture sessions |
| NFR27 | Metric sampling (C32) | ≤ 1% CPU at 1 Hz for the default set; zero samples when no widget or segment reads the series | idle vs widget-open measurement |
| NFR28 | Bars after C28 | bar redraw with the new segments stays ≤ 2 ms p95 amortised (extends NFR19) | bench with the default layout |
| NFR29 | Session memory (C24) | a closed session is evicted by LRU; working set capped at 200 MB by default | 10 sessions loaded, then a new query |
| NFR30 | Depth compositing (C33) | with a scrim and gradients on, a 200×60 truecolour frame stays ≤ 4 ms p95; gradient ramps recomputed on resize/theme change, not per frame | frame-time bench, full screen |
| NFR31 | Pointer (C36) | hit-test ≤ 50 µs over the hit list; a click's focus change is visible in the next frame; never enables `?1003h` any-motion reporting | input bench + escape-sequence capture |
| NFR32 | Fonts (C39) | embedded font payload ≤ 16 MB compressed; no font bytes are written unless `fonts install` runs; tier resolution ≤ 5 ms at startup | binary size check; strace-style write audit |
| NFR33 | Theme query (C36, C40) | the OSC 4/10/11 probe is non-blocking with a ≤ 150 ms fence, skipped on a non-TTY; the UI never waits on it to draw | startup trace on kitty/iTerm2/tmux/Terminal.app |
| NFR34 | Plane view (C46) | opening the view with 200 variables ≤ 50 ms; resolving one variable's chain ≤ 1 ms; a staged edit reflected in the tree in the next frame | bench on a 200-var environment |
| NFR35 | Env discovery (C47) | card lookup ≤ 20 ms warm; no `strings` scan or man parse at startup; a `strings` scan is capped (default 32 MB) and opt-in | cold-start trace; card index benchmark |
| NFR36 | Env secrets (C44) | no secret value appears in the session journal, the audit log, the echo or any log line; reveal ≤ 10 s | grep of a session that used a secret; audit inspection |
| NFR37 | Env writes (C45) | `launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so | audit log review; fault injection |
| NFR38 | Intent planning (C50) | `intent.plan` for ≤ 10k enumerated items, without any model call, ≤ 500 ms p95; the model, if used, only parses text | bench on a 10k-file fixture |
| NFR39 | Intent evidence (C50e) | an agent-visible enumeration is ≤ 20 items and ≤ 4 KB by default, pageable via `intent.<id>.items`; no file contents in evidence | token count of a plan response |
| NFR40 | Intent verification (C50d) | count/predicate checks over the enumerated set ≤ 100 ms; a failing postcondition stops the DAG before the next step | bench with 10k items |
| NFR41 | Capability probe (C50c) | `command -v` + `--version` + `man -w` per candidate ≤ 100 ms; an on-demand runner is budgeted ≤ 2 s cold, else install | probe timing; runner measurement |
| NFR42 | Intent consent (C50d) | no `ensure` install and no destructive step without confirmation (a human or an agent grant); `stale` plans never run | audit log; fault injection |
| NFR43 | Toolchain (C51) | id resolution ≤ 5 ms; capability→providers lookup ≤ 20 ms warm | bench on a 100-capability registry |
| NFR44 | Grounding a tool (C52) | probe (version + `--help` + man + completions) ≤ 500 ms p95 per tool; asserting the card ≤ 50 ms; no network unless install | bench on 20 tools |
| NFR45 | First start (C52c) | system-layer probing runs in the background, ≤ 2 s for the baseline set, never blocks the prompt | startup trace |
| NFR46 | Optional model (C52d) | never on the startup path; ≤ 2 GB resident; only invoked when the grammar parser fails or a field is missing; the graph is correct without it | run with model disabled; schema validation |
| NFR47 | Service install/status (C53) | `codex service status` ≤ 200 ms (one manager query, cached); `install --print` ≤ 50 ms | bench |
| NFR48 | Daemon handoff (C53c) | drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file) | fault injection at each step |
| NFR49 | Daemon segment (C54) | 4 Hz percent, 10 Hz spinner, 1 Hz wait; ≤ 1 redraw/frame diff; zero redraws when idle | frame counter; CPU sample |
| NFR50 | Motion (C55) | every animation completes within its token (≤ 600 ms); reduced mode produces identical information; no flash > 3 Hz | snapshot tests on a virtual clock |
| NFR51 | Rendering (C55) | a diff frame ≤ 4 KB; full repaint only on resize; governor degrades animation if frame budget > 16 ms | probe measurement (61 B one-cell diff) |
| NFR52 | Update safety (C53c) | no interrupted job, no lost staged plan, rollback ≤ 30 s | chaos test killing the new generation |
| NFR53 | Subdomain toolset (C56a) | a default toolset plan is produced ≤ 200 ms from the TOML seed; install commands shown with size before consent | seed parse + install dry-run timing |
| NFR54 | Dev detection (C56a) | OS baseline presence detected in ≤ 50 ms (`xcode-select -p`, `cc --version`, `dpkg -s`); cached per toolchain id | bench |
| NFR55 | Dev cells (C56c) | `dev.lang.<id>.version` ≤ 20 ms warm (cached from the tool card §11.4); `dev.files` views parse ≤ 100 ms per MB | bench |
| NFR56 | Toolset install (C56) | consent screen lists every package, size and licence; install is one job; timeout 600 s per tool | audit log |
| NFR57 | Type recognition (C58) | `type."<path>"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file | bench on 1,000 files |
| NFR58 | Seed size (C58) | compiled type seed ≤ 2 MB; catalogue schema + seeds ≤ 5 MB; full Homebrew/nixpkgs dumps live in cache, evictable | build artifact size |
| NFR59 | Catalogue refresh (C59) | per-manager refresh ≤ 60 s p95 (Homebrew formula.json 32.9 MB, nixpkgs sweep 15 s); background job, incremental | bench |
| NFR60 | Nix sweep (C60) | full meta sweep ≤ 30 s warm, ≤ 15 MB memory for the record dump; never on the prompt path | bench |
| NFR61 | Contract validation (C61) | schema validation ≤ 5 ms per 100 nodes; a contract is rejected before queueing if invalid | bench |
| NFR62 | Arbitration (C61b) | conflict check ≤ 1 ms per node against active write sets; queue position visible ≤ 100 ms | bench |
| NFR63 | Slot suggestion (C63) | candidate list for a slot ≤ 30 ms p95 from cache, ≤ 200 ms cold; popup ≤ 5 candidates | bench on 100k-entry fs fixture |
| NFR64 | Result delivery (C61) | streamed events at ≤ 10 Hz; full chain in the txn ≤ 1 MB; evidence ≤ 4 KB per node by default | bench |


| NFR65 [round 15] | Runtime memory tiers | soft targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; aim, report, degrade in order, never a hard gate | resident-set sample after 5 min; `model.degraded` events |
| NFR66 [round 15] | Asset integrity | every asset verified by sha256 from a manifest before load; atomic store; licence recorded; no executable model formats; offline-first | manifest verification test + offline run |
| NFR67 [round 15] | Learning locality | learned data stays on the machine by default; export/import only on explicit action; no telemetry upload | egress audit; export test |
| NFR68 [round 15] | Deletion | user delete propagates to cases, preferences, recipes, embedding caches, shadow evals and adapters by the next compaction (≤ 24 h); a deletion receipt is recorded | planted-fact test across stores |
| NFR69 [round 15] | Learning budgets | learned store ≤ 150 MB per user by default; distillation runs only on the idle CPU budget; interactive latency unaffected | store size; idle-CPU tracer |
| NFR86 [v3.7] | Ledger validation | whole-ledger `validate`: 0 schema errors, `claim_id` recomputed == stored on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0 | `claims/cli.py validate`; two idempotent re-runs |
| NFR87 [v3.7] | Ledger parity | every record of every store reconstructs from its claims with 0 mismatches (26,463 cards, 174,961 doc records, 3,210 services, 7,801 `/etc` entries, 3,874 packages, 712 capability pairs, 89 capabilities) | parity script over the stores |
| NFR88 [v3.7] | Ledger scale | 2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never a file scan | ledger stats; timed queries |
| NFR89 [v3.7] | Produce cost | 4B cards at 106.4 s/card (3,539 eligible ≈ 104.6 h); the design is verified on the holdout before any long produce (D206) | the produce driver's per-card timing |
| NFR90 [v3.7] | Gate quality | mean sentence support ≥ 0.80 over sentences ≥ 0.6, 0 invented terms (G-L3), literal support (G-L7); the short-anchor rule only where the anchor is < 200 words | `lingual/gate.py` on the holdout suite |
| NFR91 [v3.7] | Census closure | a capability landscape is claimed only when universe, designed set, covered cells, residue, negatives, level census and field completeness are printed by code from the store | the landscape builder's census report |
| NFR92 [v3.7] | Surface proof | the probe fails the build if any class lacks a universe census, a coverage diff, its negative claims or a declared mode | `harvest/vm/surface_probe.py` verify step |
| NFR93 [v3.7] | VM verify | non-empty floors, superset of the container snapshot, structural checks, a 20-program spot re-read, root-only fields marked, leak check; any failure fails the build | `harvest/vm/verify.sh` |

## Appendix H — Where verification changed the design

Full evidence in `02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §25.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §25.5).
5. **MCP's stable revision is stateless 2026-07-28** (V40–V44) → tools take handles as arguments,
   confirmation is a bound one-shot token, subscriptions go through `subscriptions/listen`, and
   `ttlMs`/`cacheScope` are mandatory (D18).

Round 3's verification corrected a description rather than a decision: what looked like a Plan 9
title bar is acme's tag line and the histogram window is `stats(8)` (V67) — the spec's Plan 9 hint
was reworded accordingly. Rows V72–V78 record the session-format and metric facts (§22, §21.14) and
the host probes they rest on (`02-research/data/metric-widget-probes.json`).

Also corrected without changing a decision: Nim's YRC has no Lean proof (V2); "Nushell 0.117 made
cell paths first-class" is false (V8 — the model predates it); the nu crates are not practical to
embed (V16); `serde_yaml` is archived (V18); fastembed has no `jina-code-embeddings-0.5b` and no
binary quantisation (V22); nucleo's 6× is against skim, not fzf (V23); `tui-textarea` is
unmaintained (V26); `atomic-write-file` does not carry xattrs (V27, V36); JDK 27's structured
concurrency is a preview (V7); `codex` is taken on crates.io and GitHub (V58).

---

## Annex I — Performance budgets

> **In brief** — *Concept:* what is eager, lazy and background; targets by operation; footprint arithmetic; supported configurations; model tiers · *Basis:* host probes (process counts, walk speeds, embedding costs, frame costs) · *Stance:* no number is quoted without its measurement; the machine's idle cost is zero redraws · *Implementation:* targets are per operation; the default target set is stated for the supported configurations · *Edges:* not yet reviewed; §I.5's model tiers are the oldest part

### I.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.

### I.2 Targets by operation

| Operation | p50 | p99 | Notes |
|---|---|---|---|
| daemon cold → first `resolve env.PATH` | ≤ 80 ms | ≤ 250 ms | includes process start and skeleton |
| CLI `get env.PATH` | ≤ 25 ms | ≤ 60 ms | process start → exit |
| cached `@value` inside daemon | ≤ 1 ms | ≤ 5 ms | no parse |
| first parse, 50-line fish/TOML | ≤ 5 ms | ≤ 15 ms | adapter + AST |
| `children` of a 5,000-entry dir | ≤ 20 ms | ≤ 60 ms | listing only, no stat spam |
| mutate ack | ≤ 5 ms | ≤ 15 ms | validation included |
| commit (ack → verified) | 30–60 ms | ≤ 250 ms | coalescing window 25 ms |
| `recall` fuzzy-only | ≤ 5 ms | ≤ 15 ms | 300k paths |
| `recall` lexical | ≤ 15 ms | ≤ 40 ms | tantivy |
| `recall` hybrid (warm model) | ≤ 90 ms | ≤ 200 ms | one query embed + scan + RRF |
| `recall` hybrid (cold model) | — | ≤ 2.5 s | first load of the ONNX session |
| rerank 25 docs | ≤ 120 ms | ≤ 300 ms | optional, off by default |
| index build, 300k nodes | background, hours | — | why §25.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.

### I.3 Footprint arithmetic

| Item | Size | Basis |
|---|---|---|
| 1-bit vector tier, 300k × 768 | 28.8 MB | 96 B/vector (V48) |
| int8 archive tier (optional), same | 230 MB | 768 B/vector |
| tantivy index, 300k short docs | ~60–120 MB | measured at M2 |
| path dictionary, 300k paths | ~15 MB | 50 B/path |
| embedding model (jina code q) | ≈ 162 MB on disk | V22 |
| reranker (optional) | ≈ 1.1 GB fp32 | V22 |
| idle private RSS | ≤ 60 MB | mmapped index pages excluded |
| snapshot store | ≤ 200 MB, LRU | configurable |

### I.4 Supported configurations and the default target set (C2)

The note's point: the defaults must exist as *declared targets* — "any system + nix should be the
default option" — while what a given machine has is what we actually work with. Both halves are
written down so neither is a surprise.

**The default target set** (what "the default option" means when nothing is detected):

| Axis | Default target | Fallback when absent |
|---|---|---|
| OS | macOS (arm64) · Linux (x86_64) | other architectures: build-time supported, untested, `@support = "untested"` |
| Package manager | **Nix** (`any system + nix`) | what is present, in order: nix → brew → apt; none present → `pkg.*` still exists, every manager `@status = "absent"` |
| Shell | fish as the *shell adapter* exemplar; `shell.default` always the machine's real one | zsh → bash → whatever `/etc/shells` lists |
| Format set | plist, JSON, JSONL, YAML, TOML, XML, INI, dotenv, CSV/TSV | an unknown format is `Opaque` + text, never an error |

**The support matrix** — CI runs exactly these; anything else is "works if it works" (NFR16):

| Row | macOS 26/27 arm64 | macOS x86_64 | Linux x86_64 | Linux aarch64 |
|---|---|---|---|---|
| nix | supported (reference) | degraded — brew-primary (nixpkgs 26.11 dropped x86_64-darwin; §13.8) | supported (reference) | supported |
| brew | supported | supported | supported (Linuxbrew) | supported |
| apt | — | — | supported | supported |
| no manager | works (degrades) | works | works | works |

So there are two layers of defaults — the *target* (nix, macOS/Linux, fish exemplar) and the
*fallback chain* (detect and degrade) — and a machine logs which one it got in one place: `status()`
reports `support = {os, arch, pkg_manager, mode}`, and every capability query answers against what
was detected. A test for this is cheap and non-negotiable: with `pkg.managers` all absent, every
read path still answers and every `pkg.*` cell is a typed absence rather than an exception.

### I.5 Model tiers (C14) — **superseded by §26.8 / §30.6 / D125 / D134** (round 14–15)

The note wants the best available model *and* a fallback that a 200–300 MB machine budget can
carry. Both are policy, and the policy is a tier:

| Tier | Model | RAM target | Disk | When |
|---|---|---|---|---|
| `full` | the latest/best jina embedding model available at build time (v0.2 baseline: `jina-embeddings-v2-base-code`, 768d; upgraded as jina releases) | uncapped by policy; must still load lazily and unload idle | as published | default on a workstation |
| `lite` | the quantised 161M encoder at int8/1-bit (`jina-embeddings-v2-base-code` q, 768d) plus the 1-bit index | **≤ 300 MB RSS** | ≤ 300 MB | default on a laptop under memory pressure, and the CI target |

- A tier is a *named pair* `(model_id, dim, quant)` in the index namespace (D14) — switching tiers
  does not corrupt the other index, and `status()` reports which is loaded and how much it costs.
- `lite` is a hard gate, not an aspiration: if it exceeds 300 MB, the model does not ship as lite
  (it falls back to the next smaller jina encoder, or to BM25-only with `@semantic = "unavailable"`).
- The `full` tier exists so the "no compromises" statement (T6) has a place to live without
  contradicting T7's refusal of an 8 GB model: no compromise *inside the declared budget*, and the
  budget is a tier the user picks.
- Reranker stays optional in both tiers (§I.3's 1.1 GB line is why).

### I.6 Runtime memory tiers (round 15, D134)

Soft targets for the whole resident working set (weights + runtime arenas + KV cache at the
configured context + resident index pages), sampled after 5 minutes of use; never a hard limit.

| Tier | Soft target | Composition | Degrade order on pressure |
|---|---|---|---|
| `slim` | **400–700 MB** | small int8 embedder (32–162 MB) + optional slim LLM (0.35–0.5 GB) | LLM off → embedder only |
| `standard` (default) | **2.0–2.5 GB** | code embedder 162 MB + lazy reranker 80–150 MB + 0.8B/2B Q4 LLM (0.5–1.3 GB) | reranker off → LLM to 0.8B → LLM off |
| `max` | **4–5 GB upper soft bound** | EmbeddingGemma-2 Q8 (~0.3 GB) + bge-reranker-v2-m3 int8 (0.57 GB) + 2B/4B Q4 LLM or 0.8B + LoRA (1.3–2.7 GB) + runtime | LLM 4B → 2B → 0.8B → off; reranker last |

- The numbers are **targets with hysteresis**: crossing a target emits `model.degraded` and
  applies the next degrade step; falling below 90 % for 60 s restores it. `status` and
  `eng.metrics.models` report the tier, the sampled working set and the target.
- The **max tier may become the default** when the NL/NLI fidelity of the local model justifies it
  (§30.9, D134); the tier is a configuration, not a statement about the machine.
- The base daemon without a model still obeys NFR5 (≤ 60 MB idle), which is therefore not the
  runtime tier figure.

## Annex J — Testing

> **In brief** — *Concept:* how the invariants are proved: the invariant list, the fixture corpus, fuzzing and conformance tests · *Basis:* the verification log's format work; the adapter contract of §7.3 · *Stance:* every adapter has fixtures; every invariant has a test that would notice its violation · *Implementation:* a fixture corpus per format, differential fuzzing against the real tool, conformance for the language · *Edges:* not yet reviewed

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.

### J.1 Invariants

| # | Invariant | Test |
|---|---|---|
| INV1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| INV2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| INV3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| INV4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| INV5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| INV6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §9.4) | injected race |
| INV7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| INV8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| INV9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| INV10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |
| INV11 | `codex-lang` evaluation is deterministic and bounded: step, depth, heap (32 MiB) and deadline limits return `E_BUDGET` instead of diverging or OOM | property + adversarial script |
| INV12 | No plane or scope value on a `@secret` cell is ever written to a journal, snapshot, index, log or preview; precedence is a poset and `UserLogin`/`UserShell` are incomparable | planted-secret grep + precedence matrix |
| INV13 | Two contracts writing overlapping canonical `ResourceKey`s never run concurrently; no AB-BA deadlock under virtual-clock stress; no lease is released while its holder lives | scheduler stress model |
| INV14 | A three-way rollback preserves third-party hunks and its merged bytes pass `W1–W7`; `E_VERIFY` after rename never clobbers | injected race + adapter round-trip |
| INV15 | A destructive action is verified by two independent witnesses, and any effect outside the declared `EffectSignature` fails the node | fixture + fault injection |
| INV16 | A session file torn at any byte recovers by truncation to the last valid record; a digest footer at close detects tampering | truncation sweep |
| INV17 | A plan-cache hit re-validates its `PlanKey` + `GraphAnchor`; a stale anchor always re-grounds | anchor-mutation test |
| INV18 | `sys.*` has one schema and one published ID across macOS and Linux; a missing source is `unknown` with a reason, never 0 or absent | cross-platform fixture table |

### J.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§25.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.

### J.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).

## Annex M — Round 14 review record (five-lens audit, v2.5)

> **In brief** — *Concept:* the complete record of review round 14: five lens reports over the 645,435-byte specification, 62 lens findings and a 37-item master decision menu, all **Option A accepted** · *Basis:* `docs/1-specification/04-review/out/lens1_soundness_formalism.md` … `lens5_master_synthesis.md`, run on `google/gemini-4-neon` at the Google AI Studio Flex tier (session `codex-spec-v2-1-round14`, 2026-12-22, ~$2.32) · *Stance:* every finding is absorbed in the body; nothing is rejected; what is scheduled later is named · *Implementation:* each C87 item is applied where its `Affected Slice & §` column points; the body blocks carry the reference `(round 14, C87-n)` · *Edges:* the verbatim reports (including evidence quotes) are the evidence record in `docs/1-specification/04-review/out/`

### M.1 Method and disposition

Five sequential cached passes sent the canonical specification (five chunks concatenated in
`MANIFEST.json` order) with a fixed `system` prompt and the static `session_id`
`codex-spec-v2-1-round14`: four lens passes (Lens 1 formalist soundness, Lens 2 OS/platform,
Lens 3 concurrency/security/Rust, Lens 4 elevation/enablers/horizon) and a synthesis pass that
received the four reports appended after the spec prefix. **All 37 master decision items (`C87-1`
to `C87-37`) are accepted at Option A.** Every Option B in the menus below is recorded but not
taken. No finding was rejected. Items that Option A itself places later are noted in §M.6.

### M.2 Executive cross-pass reflection (verbatim from Lens 5)

#### Cross-pass reflection

Four independent audit passes across all five specification slices converge on four systemic fault lines, three decisive architectural unifications, and four high-leverage enablers.

1. **Bare-Metal & Concurrency Soundness Fractures (`[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]`):** Every lens independently flagged fatal POSIX/kernel bugs inside the two subsystems that carry `P2` and `P6`: the write gate (`§24.5`) and daemon lifecycle (`§18.5`, `§28.4`). `flock(target_fd)` loses mutual exclusion across atomic `rename(2)`; `mv -n` is prescribed as a dry-run (`§1.8`, `§15.5`, `§27.5`, `§27.13`) even though it mutates disk; macOS durability is inverted (`F_FULLFSYNC` on the best-effort journal in `§22.5`, plain `fsync` on the authoritative write gate in `§24.5`); three-way rollback (`§24.6`, `D122`) lacks the post-commit ancestor bytes required for a 3-way merge and skips `§24.4` validation; `launchd` `KeepAlive.SuccessfulExit=false` parks the daemon on exit-0 upgrade handoff (`§18.4`–`§18.5`); reparented live jobs return `ECHILD` to `waitpid` (`§18.5`, `§28.4`); forward `state.db` migration bricks two-generation rollback (`§18.5`); and PTY live handover (`§21.5.2`) assumes an impossible POSIX fd migration while invoking non-async-signal-safe teardown from signal handlers. None of these can be patched locally during implementation without rewriting the underlying contracts.
2. **Accretion Schisms Across Editions 1 → 2.1 (`[SOUNDNESS]` `[INTRA-LINK]` `[CROSS-LINK]`):** Thirteen cumulative rounds plus the Edition-2 re-cut left five core subsystems specified twice or thrice under mutually incompatible contracts: (a) workspace crates, binaries (`coded` vs single binary `NFR9`), config format (`config.toml` vs `config.yaml`), and macOS paths (`§6` vs `§18.3` vs `§22.3` vs `§29`); (b) execution IR (`Plan` `steps[]` in `§15.5` vs `Contract` `nodes[]` in `§16.2`–`§16.3` vs `Chain` in `§27.1`, disjoint priority enums in `§16.2` vs `§28.1`, 12 uncatalogued `E_*` codes, and an incomplete 7-tool MCP table in `§17.2`); (c) precedence (`@layers` total order in `§7.8` vs `@planes` branching poset in `§10.1` vs `env.*` write refusal in `§9.6`); (d) root taxonomy (`sys` single-root mandate in `§7.14`/`D126` vs 22 peer roots and three divergent `sys` path tables across `§7.13`, `§7.14`, and `Annex L`); and (e) retrieval (`§25` vs `§26` chunk sizes, 2 vs 3 model tiers, `NFR6` disk overflow, 6×–50× rerank latency overflow, and mathematically unreachable RRF score bands `max 0.0361` vs `0.8/0.5` in `§26.4`/`§26.13`).
3. **Security Trust-Boundary Bypasses at Subsystem Seams (`[SOUNDNESS]` `[CROSS-LINK]` `[BLINDSPOT]`):** Locally sound controls fail under composition. Allowing `exec` on `git`/`jq` with raw `argv`/`stdin_path` (`§17.2`, `§19.2`) bypasses path containment (`§19.3`), `@secret` masking (`§19.5`), and the write gate (`§24`); raw `fs.*` reads bypass config-level `@secret` masking (`§7.5`); unparsed 40-line config chunks (`§25.2`) leak secrets into embeddings (`D16`); snapshots/`state.db` lack `0600`/`0700` modes (`§24.5`, `§29.2`); eager index-time `--help` probing executes untrusted T2 `$PATH` binaries (`§11.4`); `§21.7.2` leaks other users' job counts (`busy · 3 jobs · 2 users`, violating `NFR15`); `PlanKey` omits `uid`, `grant_digest`, `cwd`, and `date` (`§27.10`, `§27.15`); and macOS TCC (`LaunchAgent` lacks Terminal's Full Disk Access/Automation grants) plus APFS case-insensitivity/NFD normalization break Walk A and string-keyed deny/lease tables (`§1.8`, `§14.4`, `§19.3`, `§28.2`).
4. **Structural Elevations & Near-Zero-Cost Enablers (`[ELEVATION]` `[ENABLER]`):** Four architectural consolidations dramatically shrink complexity while increasing capability: (a) partitioning the 70+ week roadmap (`Annex D`) into three concentric rings (Headless Kernel → Grounding/Intent Pack → Replaceable Workspace Client); (b) replacing the `_codex` multi-user broker daemon (`D21`) with read-only OS page-cache `mmap` sharing; (c) unifying `mutate`, leases, and contracts behind one phased `Contract<S>` ADT, one `(DevIno)` `ResourceCoordinator`, and split File/API mutation gates (`§24A`/`§24B`); and (d) harvesting already-paid primitives — typed toolcard `EffectSignature` (`derive_effects`), universal `BLAKE3` `PlanDigest` + hash-chained logs, kernel-native cgroup v2/`kqueue` process trees + `clonefile`/`FICLONE` CoW snapshots, `eng.metrics.*` self-observability over `@hist` rings, and graph/journal workflows (`sys.diff`, `session~extract-chain`, `chain.check_portability`, `comp@doctor`, and a CI Spec Referential-Integrity Linter enforcing `P15`).

---

### M.3 Cross-reference & naming patch table (all rows applied)

#### Patch table

| Slice | Location | Current | Correct |
|---|---|---|---|
| 00 | `§1.4` | ``14 root domains by v0.12 (`fs env bin config shell pkg comp ctx fn jobs dev container net` + `hist`)`` | Canonical registered root domains table matching `§7.5` (remove `hist`, which is facet `@hist`, not a domain) |
| 00 | `§1.9` (table) | 8-part Edition 1 map (`Part 0`–`Part VII`, chapters `1–31`) | 4-part Edition 2.1 map (`Part I` `§1–§5`, `Part II` `§6–§19`, `Part III` `§20–§23`, `Part IV` `§24–§29`, `Annexes A–L`) |
| 00 | `§1.9` (Reading paths) | `Walk A (0.8)` | `Walk A (§1.8)` |
| 00 | `§1.11` | `Annexes A–H and K` | `Annexes A–H, K and L` |
| 00 | `Annex A` (`Domain` row) | 10 domains (`env`..`jobs`) | Complete registered domain list reconciled with `§7.5`/`§7.14` |
| 00 | `Annex A` (`Toolchain` row) | `(§11.1–19.2)` | `(§11.1–§11.2)` |
| 00 | `Annex E` (In brief) | `decisions, D1–D117` | `decisions, D1–D133` |
| 00 | `Annex E` (opening prose) | `Status is pending for every row: none of these has been confirmed... v0.1 exists` | `Status reflects user review per round (pending / agreed / explained / reversed / superseded).` |
| 00 | `Annex E` (second `D108` row) | `D108 \| (revised v0.12) Nix offered once via the upstream installer...` | Renumber to `D133`; mark original `D108` status `superseded by D133` |
| 01 | `§6.1` | `round-trip property test (P1–P3)` | `round-trip property test (INV1–INV3, Annex J.1)` |
| 01 | `§7.2` (prose) | `Proposals, not grammar: a where clause, arithmetic, and variables are deliberately absent from v1 (D2)... embed Rhai (V25)` | Delete stale `D2`/Rhai bullet (superseded by `D23`, `§7.11`, `§8`) |
| 01 | `§7.14` (tree) | `filevault/lecture` | `filevault/luks` |
| 01 | `§7.14` (table) | `/sys/kernel/security/lsm, ufw/nft, mmcli? — mokutil` | `/sys/kernel/security/lsm, ufw/nft, mokutil` |
| 01 | `§7.14` (table) | `ip route` (Linux `sys.net.*` row) | `ip -j route` (with text fallback, matching `§7.14` prose and `D129`) |
| 01 | `§9.6` | `writes to env.* do not exist in v1` | `bare env.X = v without a plane target is refused (E_AMBIGUOUS); target a writable plane per §10.4` |
| 01 | `§10.1`, `§10.4`, `§10.6` | `~/.config/codex/config.yaml` | `~/.config/codex/config.toml` (matching `§6.3`, `§7.10`) |
| 01 | `§10.3` | `env.TMPDIR@user` | `env.TMPDIR@user-shell` (or `@scope["user-shell"]` per `C87-27`) |
| 02 | `§12.7` | `every container operation goes through the write gate (§25.2)` | `every container operation goes through the API mutation gate (§24B)` |
| 02 | `§12.10` | `§11.1–19.2` | `§11.1–§11.2` |
| 02 | `§13.1` | `the refresh is a job (§22.9)` | `the refresh is a job (§28.1)` |
| 02 | `§13.9` | `evictable like any other cache (§22.9)` | `evictable like any other cache (§6.3, §28.1)` |
| 02 | `§14.6` | `(§11.2's grounding rules apply)` | `(§11.4–§11.5's grounding rules apply)` |
| 02 | `§14.7` | ``ip route` (text — **`ip -j route` does not exist**; only `ip -j addr\|link\|neigh` are JSON)` | ``ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129)` |
| 02 | `§14.7` | `net.proc.<pid> \| ... \| nethogs \| 2 s \| none` | `net.proc.<pid> \| ... \| nethogs -t \| 2 s \| root / CAP_NET_RAW (Linux)` |
| 02 | `§16.5` | `this is the preview §14.6 shows` | `this is the preview §14.5 shows` |
| 02 | `§16.7` | `becomes a job row (§22.9)` | `becomes a job row (§28.3–§28.4)` |
| 02 | `§16.10` | `with evidence capped (§15.6)` | `with evidence capped (§15.8, NFR39)` |
| 02 | `§18.3` | `a dedicated _codex service user, a root-owned state directory` | `a dedicated _codex service user, a _codex-owned state directory` (matching `§6.3`) |
| 03 | `§21.6` | `iostat -d -w 1 (macOS/Linux)` | `iostat -d -w 1 (macOS); /proc/diskstats (Linux)` |
| 03 | `§21.8` | `codex-dark`, `codex-light`, `tokyonight-night` (9 variants) | Reconcile to `§21.18.3` 25-theme curated set (`tokyo-night-night`, etc.) |
| 03 | `§22.7` | `already the plan for fs search, §7.3` | `already the plan for fs search, §7.7` |
| 03 | `§22.10` | `audit log (§24.6)` | `audit log (§19.6)` |
| 03 | `§23.1` | `returns E_GRANT` | `returns E_GRANT_DENIED` (matching `§17.3`) |
| 04 | Part IV opener | `27.14, 28.5 and 26.10` | `§27.14, §28.1–§28.4 and §26.10` (`§28.5` does not exist) |
| 04 | `§24` (In brief) | `the ack means durable` | `status: "committed" means durable; status: "accepted" means validated in overlay` |
| 04 | `§24.2` (step 5) | `see 11.4` | `see §24.4` |
| 04 | `§24.6` | `itself through steps 4–9` | `itself through §24.4 validation and §24.5 steps 1–9` |
| 04 | `§25.2` | `(sidecar, see 12.5)` | `(sidecar, see §25.5)` |
| 04 | `§26.10` | `under the 50 ms target of §I` | `under the 90 ms p50 target of §I.2` |
| 04 | `§26.12`–`§26.13` | `### 26.13` precedes `### 26.12` | Reorder sequentially (`26.12` then `26.13`) |
| 04 | `§27.14`–`§27.15` | `### 27.15` precedes `### 27.14` | Reorder sequentially (`27.14` then `27.15`) |
| 04 | `§27.14` | `is sketched in §12` | `is sketched in §27.10` |
| 04 | `§27.15` (items 1, 2, 4, 6, 7, 9) | `R207`, `R208`, `R209`, `R210`, `R211`, `R212` | `R206`, `R212`, `R207`, `R208`, `R209`, `R210` (matching `Annex B`) |
| 04 | `§28.1` | `interactive`, `normal`, `maintenance` | Unified 4-level priority enum: `interactive`, `foreground`, `background`, `maintenance` (matching `§16.2`) |
| 04 | `§28.3` | `E_LOCKED`, `E_UNAVAILABLE` | `E_BUSY`, `E_UNAVAILABLE` (adding `E_UNAVAILABLE` to `§17.3` and removing phantom `E_LOCKED`) |
| 04 | `§29.1` | `coded` (binary), 5 binaries, 10 divergent crate names | `codex` single multicall binary (`codex daemon run`, per `§18.1`/`NFR9`) + `codex-elevated`; reconcile crate names with `§6.1` |
| 04 | `§29.2` | `journal/sessions/*.jsonl`, `index/` and `models/` inside macOS `Application Support` | `sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` (`§22.3`); evictable `index/`/`models/`/`seeds/` under `cache` (`§6.3`) |
| 04 | `§29.4` | `a digest footer per record` | `a digest footer at session close` (matching `§22.3`) |
| 04 | Annexes opener | `A–K`, `D1–D125`, `Q1–Q93` | `A–L`, `D1–D133`, `Q1–Q94` |
| 04 | `Annex B` (In brief) | `R1–R185` | `R1–R212` |
| 04 | `Annex B` (`R57`, `R76`, `R95`, `R132`, `R140`, `R148`, `R162`, `R179`) | `§22.1–16.2`, `§21.16.1–15.16.2`, `§10.1–17.2`, `§18.1–20.2`, `§18.5–20.6`, `§12.1–20.2`, `§13.2–21.3`, `§14.2–23.3` | `§22.1–§22.2`, `§21.16.1–§21.16.2`, `§10.1–§10.2`, `§18.1–§18.2`, `§18.5–§18.6`, `§12.1–§12.2`, `§13.2–§13.3`, `§14.2–§14.3` |
| 04 | `Annex B` (`R69`, `R89`, `R171`) | Active requirements (`no icon fonts`; `6 families`; `Determinate receipt`) | Mark `superseded by R86/D55`, `superseded by R91/D59`, and `superseded by R178/D133` |
| 04 | `Annex B` (`R185`) | `Linux sources without JSON (ip route text, ss, nmcli)` | `Linux sources without JSON (ss, nmcli; ip -j route JSON with text fallback)` |
| 04 | `Annex B` (`R202`) | `(§8 of Annex G)` | `(Annex G.4)` |
| 04 | `Annex D` (`M1`) | `P1–P6, P10 pass` | `INV1–INV6, INV10 pass` |
| 04 | `Annex F` (In brief & `Q2`, `Q11`, `Q30`) | `Q1–Q92`; stale `D2` / `single` border defaults | `Q1–Q94`; mark `Q2`/`Q11` closed (`D23`, `§8`) and `Q30` closed (`D55`, `rounded`) |
| 04 | `Annex G.1` (13 rows + tail) | `§8.1–10.4`, `§22.1–16.2`, `§22.3–16.4`, `§21.16.1–15.16.2`, `§21.13.2–15.13.3`, `§10.1–17.3`, `§11.1–19.2`, `§18.1–20.2`, `§12.1–20.2`, `§13.2–21.4`, `§16.1–22.2`, `§14.2–23.4`, `§14.5–23.6`; stops at `R185`/`NFR16`/`D30` | Fix all 13 second-endpoint chapter numbers; add rows for `R186–R212`, `NFR17–NFR64`, and `D31–D133` |
| 04 | `Annex G.2` (`T3`) & `G.3` | `R4, R5, R6, R7`; `§7.8–9.12` | Remove nonexistent `R7` (or restore in `Annex B`); fix `§7.8–§7.12` |
| 04 | `Annex H` (footer) | `*End of v0.3. Review comments... iteration 4.*` | Remove stale v0.3 footer |
| 04 | `Annex I` (`§I.4`) | `macOS x86_64 \| nix \| supported` | `macOS x86_64 \| nix \| degraded (nixpkgs 26.11 dropped x86_64-darwin; Homebrew-primary per §13.8)` |
| 04 | `Annex J.1` | Invariant IDs `P1`–`P10` (collides with Principles `P1`–`P15`) | Rename to `INV1`–`INV10` (plus `INV11`–`INV18`) |
| 04 | `Annex K` | `Annexes A–K`; `§14.1–23.6` | `Annexes A–L`; `§14.1–§14.6` |
| 04 | `Annex L.4`, `L.7`, `L.8` | `§23.7` (4×); `MAC for USB`; `socketfilterfw --getglobalstate (admin?)` | `§14.7`; `bus:port / vid:pid:serial` for USB; `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` (`user` read / `root` write) |
| 04 | `Annex L.8` (mapping) | `sys.identity.{hostname,model,serial,uuid,chassis} → sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board`; `sys.fonts`, `sys.time` "unchanged" | Map `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.{hostname,model,serial,uuid,chassis}`; `sys.software.fonts` → `sys.fonts`; `sys.locale.time` → `sys.locale.tz` |

---

### M.4 Master decision menu (`C87-1`–`C87-37`, Option A accepted for every row)

#### Decision menu

### Tier 1 — Soundness, Security & OS Correctness (Must Fix Before Coding)

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-1** | `[SOUNDNESS]` `[BLINDSPOT]` | L1-4, L2-1, L2-5, L2-11, L3-1, L4-6 | 01 `§6.2`; 03 `§22.5`, `§22.10`; 04 `§24`, `§24.2`, `§24.5`–`§24.7`, `§29.4`, `P2`, `D4`, `D5`, `D20`, `D122`, `R8`, `R9`, `R194`, `NFR3`, `NFR10` | `flock(target_fd)` loses exclusion across `rename(2)`; `fchmod` after `system.posix_acl_access` corrupts Linux `ACL_MASK`; `fcopyfile` fails on macOS kernel xattrs/`UF_IMMUTABLE`; `F_FULLFSYNC` is inverted onto the best-effort journal instead of the write gate; `E_VERIFY` auto-restore clobbers concurrent third-party writes; and 3-way rollback lacks post-commit ancestor bytes and skips `W1–W7` validation. | Lock a never-unlinked sidecar lockfile keyed by canonical path; use `openat(O_CREAT\|O_EXCL\|O_NOFOLLOW)` temp file; copy metadata Linux (`fchown` → `fchmod` first → `flistxattr`/`fsetxattr` `user.*` + `posix_acl_access` last, ignore `EOPNOTSUPP`) and macOS (check `UF_IMMUTABLE`, skip `com.apple.provenance`/`macl`); `F_BARRIERFSYNC` temp + `F_FULLFSYNC` parent dir; treat post-rename `E_VERIFY` mismatch as `overwritten_by_other` (never auto-clobber); snapshot both `old_hash` and `new_hash` and run `merge3(new_bytes, old_bytes, disk_now)` through `§24.4` `W1–W7` + `§24.5` steps 1–9. | Keep `flock(target_fd)` with a mandatory `fstat` vs `lstat` inode-recheck retry loop; fix Linux `fchmod`-first ordering and macOS `F_FULLFSYNC`; disable auto-restore on `E_VERIFY`; limit `rollback --file` to exact-CAS byte restore (`E_CONFLICT` if changed) until dual-snapshot 3-way merge lands. |
| **C87-2** | `[SOUNDNESS]` | L1-4, L3-3, L4-6 | 01 `§9.1`–`§9.4`; 02 `§17.2`; 04 `§24.2`, `§24.5`, `§24.7`, `P3`, `D4`, `D5`, `D18`, `R8`, `NFR3` | `§9.3` records `own_writes` before `rename` while `§24.5` records it in step 9 after `rename` (causing false external-change events) with no eviction TTL; meanwhile shared-session dirty overlay reads leak uncommitted writes to other clients/stateless MCP agents before `E_CONFLICT` aborts commit. | Insert `(canonical_path, new_hash, expires_at=now+2s)` into `own_writes` strictly before `renameat` and consume on first matching event; isolate dirty overlay entries per `(client_id, patch_id)` (Read-Committed for peers, Read-Your-Writes for writer); default single-cell MCP/CLI `mutate` to synchronous `committed` reply (`≤ 50 ms` p50), restricting 25 ms async coalescing to explicit batch contracts. | Fix `own_writes` pre-rename insertion + 2 s TTL; keep shared overlay but tag uncommitted values `@dirty = true` and forbid agents/contracts from planning CAS patches against `@dirty` nodes; emit `write.failed` subscription events on post-ack abort. |
| **C87-3** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-7, L3-1, L3-16, L4-13 | 02 `§14.4`, `§19.3`; 04 `§28.2`, `R180`, `NFR15`, `P7` | `§19.3` has an intermediate-directory symlink TOCTOU between `realpath()` and `open(parent)`, and its lexical pre-check rejects macOS `/tmp` → `/private/tmp`; string-prefix deny sets (`§14.4`) and leases (`§28.2`) are bypassed by APFS case-insensitivity (`/ETC`), NFD/NFC normalization, `/System/Volumes/Data` firmlinks, and Linux bind mounts. | Canonicalize grant roots once at load; replace `§19.3` steps 1–4 with root-`OwnedFd`-anchored `openat2(RESOLVE_BENEATH \| RESOLVE_NO_SYMLINKS)` (Linux ≥ 5.6) / component-wise `openat(O_NOFOLLOW \| O_DIRECTORY)` (macOS); canonicalize paths via `F_GETPATH`/`/proc/self/fd` and key deny sets and leases by `(st_dev, st_ino)` + NFC case-folded parent keys on CI mounts. | Canonicalize grant roots before lexical check, use `cap-std` ambient-free directory handles for writes, and normalize deny-set/lease strings with `realpath` + ASCII/Unicode case-folding on macOS. |
| **C87-4** | `[SOUNDNESS]` | L3-2, L3-9, L4-11, L4-13 | 01 `§7.5`; 02 `§14.4`, `§17.2`, `§19.2`, `§19.4`, `§19.5`, `§19.7`, `P14`, `D15`, `D16`, `D17` | Arbitrary `argv`/`stdin_path` on allowlisted `exec` binaries (`git -c core.fsmonitor=...`, `jq . ~/.ssh/id_rsa`) bypasses grants, `@secret`, and `codex-write`; raw `fs.*` reads bypass config-level `@secret` masking; `§19.4` fixed child env contradicts `§14.4` plane inheritance; and `codex-elevated` exposes `file-replace`, connects to user sockets as root, and inherits user `CODEX_*`/`XDG_*` env under `sudo`. | Bind `exec` grants to typed switch/capability profiles banning hook/config flags (`-c`, `--exec`) and enforce path containment on path-typed args + `stdin_path`; wrap agent subprocesses in OS sandboxes (Linux Landlock + `NO_NEW_PRIVS` + seccomp net-deny; macOS restricted `posix_spawn`/Seatbelt); apply secret-file denylist + adapter masking on agent `fs.*` reads; unify child env to toolcard-declared allowlists; remove `file-replace` from `codex-elevated`, scrub `CODEX_*`/`XDG_*`, restrict to a compiled-in system path allowlist, and emit audit lines to stdout/root log (never connect to user socket as root). | Require explicit per-subcommand regex/flag allowlists in `agents/<id>.toml`, block `stdin_path` outside granted roots, deny raw `fs.*` reads on config-adapter-owned files for agents unless granted `fs.raw`, reconcile `max_output` precedence (`min(grant, global)`), and scrub env + drop user-socket audit write in `codex-elevated`. |
| **C87-5** | `[SOUNDNESS]` `[INTRA-LINK]` | L3-8, L3-13, L4-11 | 01 `§10.7`; 02 `§16.2`, `§19.5`; 03 `§22.6`; 04 `§24.5`, `§25.2`, `§26.7`, `§27.5`, `§29.2`, `P14`, `D16`, `NFR7`, `NFR36` | Unparsed 40-line config chunks (`§25.2`) skip parse-time `@secret` classification and embed raw credentials; secret detection rules diverge across `§10.7`, `§19.5`, and `§22.6`; snapshots/`state.db`/`index` lack `0600`/`0700` modes (world-readable under umask `0022`); and `@secret:name` handle delivery to `tool` nodes at spawn is unspecified. | Introduce a single `codex-redact` `SecretScrubber` (file-path denylist + key/value/URI-cred/entropy scanner) mandatory before *every* tantivy/ONNX chunk (parsed or unparsed), journal record, and audit line; enforce `0700` on state/cache roots and `0600` on all files with startup permission check; define `SecretDelivery` per toolcard preferring inherited pipe/`memfd` fd (`--password-fd`), banning `argv` expansion unconditionally. | Exclude unparseable files from vector indexing entirely (lexical path-only), share `§19.5`'s regex/key rules across `§10.7` and `§22.6`, enforce `0700`/`0600` creation modes on state/cache dirs, and disallow `@secret` handles in `tool` nodes until fd-based delivery is implemented. |
| **C87-6** | `[SOUNDNESS]` `[PERFECTION]` | L2-4, L4-5 | 00 `§1.8`; 02 `§15.5`, `§16.5`, `§19.4`; 04 `§24.6`, `§27.5`, `§27.8`, `§27.13`, `P2`, `P6`, `D73`, `R112`, `R113` | `mv -n` is no-clobber, not dry-run (mutating disk during `mode: dry-run` and failing cross-FS/`EXDEV` + GNU coreutils ≥ 9.3 exit-1 divergence); literal `~/` in shell-less `argv` (`§27.13`) fails `ENOENT`; and naive "reverse the DAG" undo clobbers destination files when an `iterate` node fails midway. | Mark `mv`/`cp`/`rm`/`fdupes`/`jdupes` as `dry_run: null` and compute dry-run purely via engine `stat`/collision/`st_dev` diff; add mandatory `~` expansion + absolute path materialization in `§27.5`; log per-item committed compensations `{item_id, inverse_op, pre_state_witness}` in `state.db` so `txn~undo` reverses only completed items; unify `§24.6`/`§15.5` via a 3-value `CompensationClass`. | Ban `mv -n` from `dry_run`, expand `~` before spawn, detect `EXDEV` at plan time, and restrict `iterate` auto-undo to sequential execution with a completed-index cursor stored in `state.db`. |
| **C87-7** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-3, L3-5, L4-7 | 02 `§18.2`, `§18.4`, `§18.5`; 03 `§21.11`; 04 `§28.4`, `D88`, `D89`, `D90`, `R135`, `R137`, `R140`, `NFR48`, `NFR52` | Under `launchd` `KeepAlive.SuccessfulExit=false`, exiting 0 during upgrade parks the daemon; `SCM_RIGHTS` self-spawn orphans supervision and leaks listening fds on macOS (no `MSG_CMSG_CLOEXEC`); exiting the old daemon before `/health` leaves rollback with no socket owner; and reparented live jobs return `ECHILD` to `waitpid` while raw PID matching suffers PID reuse. | On macOS `launchd`, quiesce → flip `current` → `launchctl kickstart -k` (keeping `launchd` supervision and `Sockets`); for unsupervised/OpenRC `SCM_RIGHTS`, keep the old daemon alive holding the listening fd until `HEALTHY` arrives and receive fds single-threaded before spawner init + immediate `FD_CLOEXEC`; gate `Type=notify-reload` on systemd ≥ 253; spawn adoptable jobs via a tiny persistent `codex job-shim` writing `{pid, start_time, exit_code, signal}` to `.status` + control socket. | Drop live job adoption across daemon upgrades in v1 (enforce drain-or-defer strictly per `D89`, refusing upgrade while non-checkpointable jobs run); use `launchctl kickstart -k` on macOS and systemd `.socket` + `FDSTORE=1` on Linux, dropping `SCM_RIGHTS` entirely. |
| **C87-8** | `[BLINDSPOT]` `[SOUNDNESS]` | L1-11, L4-8 | 01 `§6.2`; 02 `§17.1`, `§18.5`; 04 `§29.2`, `D21`, `D89`, `D118`, `R137`, `NFR52` | Running forward `state.db` migrations during `codex daemon check` (`§18.5` step 1) bricks rollback to generation `N` if generation `N+1` fails `/health`; and `D118` lockstep refusal breaks active `codex worker` sessions when `codexd` upgrades in `machine` mode. | Enforce Expand-and-Contract SQLite schema compatibility across `N`/`N+1` AND snapshot `state.db` (`VACUUM INTO state.db.pre-<ver>`) before running `daemon check` on the copy, restoring on rollback; coordinate `UPGRADE_DRAIN` (or eliminate multi-process `machine` mode per `C87-18`). | Snapshot `state.db` before upgrade and run `daemon check` read-only on the live store (migrating only after `/health` passes on a staging DB copy); mark `machine` mode post-v1 (`Q18`). |
| **C87-9** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-10, L3-4, L4-13 | 02 `§16.2`, `§16.6`, `§17.2`; 04 `§27.12`, `§28.2`, `§28.4`, `D112`, `R175`, `NFR5` | Per-node lease acquisition allows AB-BA deadlocks across nested/parallel contracts; TTL lease expiry while an external subprocess still mutates disk causes split-brain corruption; string paths miss cell-view aliases (`shell.fish.config` vs `config.*`); and `CLOCK_MONOTONIC` diverges across sleep on Linux (pauses) vs macOS (`CLOCK_MONOTONIC` includes sleep while `CLOCK_UPTIME_RAW` pauses). | Resolve write sets to canonical `ResourceKey`s (`DevIno` / `CanonicalPrefix` / `PkgManager` / `Container`), acquire all-or-nothing in strict `Ord` order at stage boundary, replace TTL expiry on active jobs with RAII lease guards + monotonic `fencing_token: u64` (never releasing until process group is reaped), and explicitly bind security/deadline expiries to sleep-inclusive clocks (`CLOCK_BOOTTIME`/`CLOCK_MONOTONIC` macOS) and lease heartbeats/idle timers to awake clocks (`CLOCK_MONOTONIC` Linux/`CLOCK_UPTIME_RAW` macOS) + OS sleep hooks. | Serialize all write-bearing contracts globally in FIFO priority order in v1 (eliminating multi-key AB-BA deadlocks), hold leases until child exit, and use wall-clock UTC for token/deadline expiry with a 5 s clock-jump guard. |
| **C87-10** | `[SOUNDNESS]` | L3-6, L4-11 | 02 `§11.4`, `§11.5`; 04 `§27.5`, `P8`, `D81`, `D85`, `D123`, `R188` | Background index-time `--help` execution (`§11.4`) runs arbitrary untrusted binaries in T2 user-writable `$PATH` directories; sourcing shell completion scripts runs arbitrary code; and adversarial `--help`/man text passes span-slicing (`§11.5`) to poison `tool.<bin>.dry_run` with destructive flags. | Restrict automatic index-time `--help` probing strictly to T0/T1 root- or package-verified binaries inside an empty-env, no-net, read-only sandbox (500 ms cap, non-idempotent binary denylist); parse completion scripts statically via AST only (never `source`); require `documented` (seed) or `verified` (disposable-temp-dir tested) provenance before invoking a tool's `dry_run` flag during `mode: dry-run`. | Disable automatic background `--help` execution completely; build initial cards passively from curated seeds, carapace specs, and man pages (`mandoc`), running `--help` only on explicit per-binary user invocation or consent. |
| **C87-11** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-2, L3-7, L3-16, L4-11 | 01 `§7.7`; 02 `§19.1`; 03 `§21.1`, `§21.5.1`–`§21.5.3`, `§21.9`, `§21.15`, `D32`, `R45`, `R46`, `R55`, `NFR18`, `NFR22` | `Ctrl+Shift+O` live re-attachment of a running PTY child to `/dev/tty` is impossible in POSIX; `tcsetpgrp` raises `SIGTTOU`; RAII teardown inside `SIGTERM`/`SIGHUP` handlers is async-signal-unsafe UB; single-task PTY read/reply deadlocks and splits escape sequences on cancel; `mode = "auto"` silently escalates to full TTY handover; and raw OSC 8 / `display`-tool ANSI / Bidi overrides allow escape/confirmation-diff spoofing. | Split `Ctrl+Shift+O` into live fullscreen-relay zoom vs spawn-time TTY handover; ignore `SIGTTOU` around `tcsetpgrp`; handle `SIGTERM`/`SIGHUP` via `signalfd`/`kqueue`/self-pipe with a lock-free async-signal-safe raw `termios`+`write(2)` emergency fallback; split PTY relay into reader + non-cancellable atomic-frame writer with rate-limited reply queue (≤ 50/s, cap 64); require explicit confirmation before handover escalation; re-emit validated OSC 8 structs and run an SGR-only + C0/C1/Bidi sanitizer on all `display`-role and non-hosted TUI text. | Make spawn-time handover the only handover mode (remove live re-attach and `mode = "auto"` silent escalation); strip OSC 8 entirely in relay; sanitize all non-hosted TUI strings to printable Unicode + SGR color attributes only. |
| **C87-12** | `[SOUNDNESS]` | L3-10 | 04 `§25.4`–`§25.6`, `§26.6`, `D13`, `D14`, `NFR12` | Mutating or compacting mmapped vector sidecar files (`vec/<model>.bin`) during concurrent `recall` scans causes Rust undefined behavior and `SIGBUS` crashes. | Partition the vector store into strictly immutable, read-only (`0400`) mmapped base segments swapped via `ArcSwap<VecSnapshot>` plus an in-memory/WAL delta buffer merged into fresh immutable segments on compaction (atomic `rename`). | Read vector sidecars via `pread(2)` or into an owned heap `Vec<u8>` (28.8 MB for 1-bit at 300k nodes fits trivially in RAM) instead of `mmap`, eliminating `SIGBUS`/aliasing UB completely. |
| **C87-13** | `[SOUNDNESS]` `[BLINDSPOT]` | L1-11, L2-12, L4-13 | 01 `§9.3`; 04 `NFR1`, `NFR11` | Recursive `notify` watching over `$HOME` (`fs`) exhausts Linux `fs.inotify.max_user_watches` (`ENOSPC`), violates `NFR1`/`NFR11`, misses `IN_Q_OVERFLOW` recovery, and silently detaches file watches (`IN_IGNORED`) on atomic `rename(2)`. | Replace recursive `$HOME` watches with demand-driven **parent-directory** watches strictly for materialized config/env/pkg directories and open panes, enforcing a Linux watch budget (`min(2048, max_user_watches / 8)` with LRU eviction to stat-on-read), default ignore globs (`.git`, `target`, `node_modules`), and unified `IN_Q_OVERFLOW`/FSEvents stale-epoch rescan. | Watch only explicitly registered config/env/pkg directories (never `fs` recursively) and verify `fs.*` cells by `stat` on read with a 1 s cache TTL. |
| **C87-14** | `[SOUNDNESS]` `[CROSS-LINK]` | L1-6, L1-11, L3-14 | 01 `§9.2`; 02 `§17.4`; 04 `§27.10`, `§27.15` (item 4), `R207`, `D132` | `PlanKey` omits `(uid, grant_digest, cwd, aliases_digest, toolchain_id, temporal_bucket)`, enabling cross-agent cache poisoning and stale `"recent"`/`"yesterday"` date plans after midnight; meanwhile keying on global `epoch` thrashes both the plan cache and `§17.4` `children` pagination cursors (`E_STALE_CURSOR`) on unrelated file churn. | Define `PlanKey = (norm_intent, norm_slots, uid, grant_digest, cwd, aliases_digest, toolchain_id, card_versions, Option<(NaiveDate, Tz)>)` validated against a scoped `GraphAnchor { read_cells, enumerated_dirs }`; key `children` cursors on per-directory `(dev, ino, mtime, listing_hash)` or subtree epoch instead of global epoch. | Disable cross-session/cross-agent plan caching in v1 (scope cache strictly to `(session_id, local_date)` with `GraphAnchor` re-validation) and snapshot sorted directory keys (capped at 5,000 per `NFR11`) for `children` pagination. |
| **C87-15** | `[SOUNDNESS]` `[INTRA-LINK]` | L1-9, L4-9 | 04 `§25.5`, `§26.4`, `§26.10`, `§26.13`, `NFR6`, `D130`, `R205`, `Annex I.2`–`I.3` | Under `§26.4` RRF (`k=60`, weights `1.0/0.4/0.8`), maximum possible score is `2.2/61 = 0.0361`, making `§26.13` bands (`≥ 0.8`, `0.5–0.8`) mathematically unreachable; reranking 20–30 pairs at `9.1–76 ms/pair` takes `182–2,280 ms` (6×–50× over `§26.10`'s `30 ms` budget); and 1-bit + int8 + tantivy + `paths.dict` sums to `334–394 MB` vs `NFR6`'s `250 MB` cap. | Add an explicit isotonic/Platt calibration pass mapping `(rrf_norm, margin, rerank_logit?) → p_relevant ∈ [0, 1]` before applying `0.8/0.5` bands; cap interactive rerank shortlist at `K = 8` (`jina-turbo` streamed asynchronously after `≤ 35 ms` RRF cards, reserving `bge-v2-m3` for `--deep`); reconcile `NFR6` to `≤ 400 MB` (or 1-bit-only default `≤ 165 MB`, int8 opt-in) and align `§26.10` to `Annex I.2` (`≤ 90 ms` p50). | Drop numeric `0.8/0.5` band thresholds until calibrated on the M2/M3 eval set (report rank + signal agreement); keep reranker off by default (`D11`/`Q8`); drop the int8 archive tier by default so total index stays `≤ 165 MB` under `NFR6`. |
| **C87-16** | `[SOUNDNESS]` `[CROSS-LINK]` | L3-14, L4-11 | 01 `§4.2`, `§6.2`, `§8.3`, `§8.8`, `§9.2`; 02 `§19.9`; 03 `§21.7.2`, `NFR11`, `NFR13`, `NFR15` | `§21.7.2` priority 6 prints `busy · 3 jobs · 2 users`, leaking other users' activity (`NFR15`); a single global `u64` epoch in `machine` mode leaks cross-uid mutation rates; `StreamHandle` (`§4.2`) has no count cap, idle TTL, or close protocol; and `codex-lang` lacks a heap cap (allowing a 30-step string-doubling OOM DoS). | Change `§21.7.2` priority 6 to `busy (shared queue)` with zero user/job counts; split epochs into `Epoch { t0: u64, user: u64 }`; cap `StreamHandle`s at `≤ 16`/client with 30 s idle TTL and disconnect cleanup; add `EvalBudget { max_steps, max_depth, max_heap_bytes: 32 MiB, deadline }` checked on every `codex-lang` allocation and loop back-edge. | Change `§21.7.2` text to `busy`; defer `machine` mode (`Q18`) so single-user epochs cannot leak cross-uid; cap `StreamHandle`s at 8/client and bound `Value` allocations at 16 MiB for MCP calls. |

---

### Tier 2 — Architectural Elevations & Sub-Element Refinements

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-17** | `[ELEVATION]` `[CROSS-LINK]` | L4-1 | 00 `§1.4`; 01 `§6.1`; 03 `§21`; 04 `Annex B` (`R1–R212`), `Annex D` (`M0–M8.5`) | Coupling a full VT100 PTY multiplexer, 15-font/25-theme studio, and motion governor (`R44–R93`, `R142–R147`) into the same build train as the graph, write gate, and MCP agent core inflates delivery past 70 developer-weeks and delays the core `P1–P3` value proposition. | Partition architecture and milestones into three concentric rings with strict IPC seams: **Ring 1 (v1.0 Headless Kernel)**: graph, write gate, `codex-lang`, contracts/scheduler, journal, CLI/REPL, MCP; **Ring 2 (v1.1 Grounding & Intent)**: toolcards, `dev`/`container`/`net`, seeds/Nix, hybrid recall, NL→Contract; **Ring 3 (v1.2 Replaceable Workspace)**: full TUI, PTY relay, micro-panes, themes/fonts/motion. | Keep all milestones in one release spec, but reorder `Annex D` so `M0–M4` + `M1.5` + `M8.5` (headless kernel + contracts) ship as `v1.0-core` before `M5.5–M5.9` (workspace/TUI studio). |
| **C87-18** | `[ELEVATION]` `[SOUNDNESS]` | L2-14 | 01 `§6.2`–`§6.3`; 02 `§18.3`, `§19.9`, `D21`, `Q18` | `machine` mode adds a `_codex` LaunchDaemon, second UDS layer, cross-process embed broker hop, and macOS Homebrew/Keychain mismatches solely to share model weights and T0 indexes that read-only `mmap` already shares in the OS page cache. | Collapse `personal` and `machine` into one per-user daemon architecture everywhere: each user's daemon `mmap`s read-only shared model weights and T0 seed indexes from a machine cache dir (zero broker process, zero cross-user IPC), retiring `D21`'s broker split and closing `Q18`. | Keep `D21` as an optional post-v1 deployment mode (`Q18`), fix `§18.3` `_codex` state ownership, and correct `§19.9` to state connect-time `SO_PEERCRED`/`getpeereid` verification. |
| **C87-19** | `[ELEVATION]` `[SOUNDNESS]` `[INTRA-LINK]` | L1-5, L3-13, L4-4 | 02 `§15.5`, `§15.8`, `§16.2`–`§16.3`, `§16.6`, `§16.9`, `§16.12`, `§17.2`–`§17.3`; 03 `§22.7`, `§23.1`; 04 `§27.1`, `§28.1`, `§28.3`, `D109`, `Q84`, `R19`, `R111`, `R116`, `R172–R177` | `Plan` (`§15.5` `steps[]`), `Contract` (`§16.2` `nodes[]`, missing `anchor`/`schedule`/`budget`, untrusted `satisfiable` bool), and `Chain` (`§27.1` redundant `edges[]`) drift across three incompatible schemas; `§17.2` omits `intent.*`, `contract.*`, and `session.*` MCP tools; priorities (`4` vs `3`) and `E_*` codes (`12` missing, `E_GRANT`/`E_LOCKED` phantoms) disagree across chapters. | Define one phased ADT `Contract<Skeleton \| Resolved \| Anchored>` in `codex-proto` separating node `kind` from semantic `capability` (making `satisfiable` structural, deleting `§15.5`'s `steps[]` and `§27.1`'s `edges[]`); unify 4 priority classes (`Interactive > Foreground > Background > Maintenance`); consolidate all `E_*` codes in `§17.3` with total `ErrorCode → ContractErrorClass` mapping; expand `§17.2`'s MCP manifest to include `intent_plan`, `contract_resolve/apply/watch`, `session_find/get`. | Keep `§16.2` JSON envelope verbatim, add `anchor`/`schedule`/`budget` fields, add a normative lowering table `Plan → Contract`, fix `E_*` and priority mismatches, and list `intent.*`/`contract.*`/`session.*` in `§17.2`. |
| **C87-20** | `[ELEVATION]` `[CROSS-LINK]` | L2-15, L3-11, L4-4, L4-6 | 01 `§6.1`; 02 `§10.4`, `§12.7`–`§12.8`, `§14.7`, `§16.6`; 04 `§24.2`–`§24.5`, `§28.2`, `P2`, `R159` | Imperative OS mutations (`container`, `defaults`, `launchctl`, `net.reconfig`, `pkg`) are claimed to pass through `§24`'s file-patching write gate despite lacking CST anchors or byte patches; `dev.edit.agent` transforms (`sed`/`sd`/`ast-grep`) bypass `codex-write`; and `mutate` bypasses `§28.2`'s contract lease table. | Split `§24` into **§24A File Write Gate** (anchored patch, CAS, metadata rename, snapshot) and **§24B Resource/API Mutation Gate** (state precondition, logical resource lease, dry-run diff, consented argv, postcondition, compensating inverse); route `dev.edit.agent` transforms through temp-copy/stdin→`§24A`; unify `mutate` and contracts under one `(DevIno)` `ResourceCoordinator` in `§28`. | Document `§24B` as an explicit imperative mutation contract for `container`/`defaults`/`launchctl`/`net`/`pkg`, route `mutate` through the scheduler's lease table before `§24.5`, and add a `codex-write` post-transform hook for `dev.edit.agent`. |
| **C87-21** | `[SOUNDNESS]` `[PERFECTION]` | L1-1, L1-2, L1-3, L4-10 | 00 `Annex A`; 01 `§7.1`–`§7.2`, `§7.10`–`§7.12`, `§8.2`–`§8.4`; 02 `§10.3`, `§15.1`, `§15.5`, `§16.3`; 03 `§21.3`, `§21.11`, `D3`, `D23`, `R31`, `R32`, `R34`, `R39`, `NFR12` | `enum Value` omits `Size`, `Duration`, `Percent`, `Date`, `Regex`, `Range`, `Closure` and mixes pure data with session handles; `§7.2`/`§8.2` BNF hardcodes 8 domains, drops `@facet`, per-segment `?`, `~` actions/operators, `.("fish")`, `_` lambdas, `agent:<id>` facets, collides `?` 3 ways and `-` with subtraction; `§8.4` child-before-verb fallback lets untrusted config keys hijack verb calls; `§7.10` implicit prefix resolution poisons lexical scoping; and postconditions use unparseable pseudo-English (`before + n`). | Split `DataValue` vs `EvalValue` with explicit dimensional variants and partial `TryOrd` (replacing "total" claim); publish one unified EBNF in `§8.2` with open registry-resolved `root`, per-segment `?`, `~action`, whitespace-delimited `-`, and `? <text>` vs bare `?` disambiguation; require `v.verb()` or `v \|> verb` (forbidding silent child-before-verb fallback on `Map`/`Node`); restrict `§7.10` implicit cwd/prefix resolution to interactive prompt expansion only; formalize a pure `codex-lang` Predicate AST with explicit `pre: { ... }` capture bindings. | Extend `enum Value` in place, patch `§8.2` missing productions, limit bare `v.verb` fallback to non-associative types (`List`/`Table`/`Str`/scalars), keep `§7.10` aliases explicit in scripts, and document `pre.<name>` binding semantics for postconditions. |
| **C87-22** | `[SOUNDNESS]` `[INTRA-LINK]` | L1-8, L2-6, L2-13, L4-2 | 00 `§1.4`; 01 `§7.5`, `§7.12`–`§7.14`; 02 `§12.7`, `§14.7`; 04 `R14`, `R185`, `R191`, `R198`–`R201`, `R204`, `NFR1`, `D99`, `D117`, `D120`, `D126`, `D128`, `D129`, `Annex L` | `§7.14` (`sys` single root) contradicts 22 scattered peer namespaces (`§7.5`, `D99`, `D117`, `§21.6`, `§21.9`); `§7.13`, `§7.14`, and `Annex L.4`/`L.8` assign three different paths to the same leaves and collide 4 ways on `sys.net.ports` (hardware ports vs listening sockets); eager `sys` snapshots (> 4.5 s / 23.45 s) violate `NFR1` (80 ms); and `§14.7`/`R185` still deny `ip -j route`. | Adopt a Two-Space Root Registry (`sys.*` host state + `eng.*` engine meta-objects, with ergonomic root aliases `fs`/`env`/`net`/etc.), OR formally amend `D126`/`R201` to keep peer roots with `sys` for host inventory; delete `§7.13`'s duplicate table; publish one canonical `sys` ID table reconciling `§7.14` and `Annex L` (renaming hardware inventory to `sys.net.hardware_ports`, listening sockets to `net.listeners`, standardizing `@extra`); run `sys` static snapshot as a post-bind async background job (preserving `NFR1 ≤ 80 ms`); update `§14.7`/`R185` to `ip -j route`. | Keep peer domains as-is (amending `§7.14` Rule 4), remove duplicate `sys.net.*` leaves from `§7.14`, fix `Annex L.8` mapping + `§14.7` `ip -j route`, and make `sys` init background-async. |
| **C87-23** | `[SOUNDNESS]` `[CROSS-LINK]` | L1-10, L2-6, L3-13, L4-12 | 00 `§1.7`; 01 `§6.1`–`§6.3`, `§7.10`; 02 `§10.1`, `§10.4`, `§10.6`, `§18.1`, `§18.3`; 03 `§22.3`; 04 `§25.4`, `§29.1`–`§29.4`, `NFR8`, `NFR9`, `D41` | `§6.1` vs `§29.1` disagree on 18 of 21 crate names; `§29.1` splits into 5 binaries (including typo `coded`) vs single-binary `NFR9`/`§18.1`; `NFR8` demands static binaries impossible on macOS and incompatible with `dlopen`/`libudev` on musl; `§10` uses `config.yaml` vs `§6.3` `config.toml`; and `§29.2` dumps multi-GB `index/`/`models/` + `run/codexd.sock` inside macOS `Application Support` (bloating Time Machine and risking 104-byte `sun_path` overflow). | Standardize on **two** binaries (`codex` multicall + `codex-elevated`), one merged Cargo workspace manifest, and `config.toml` everywhere; rewrite `NFR8` as self-contained binary linking only OS base libs (replace `libudev` with pure-Rust netlink); keep evictable `index/`/`models/`/`seeds/`/`catalogs/` in `~/Library/Caches/codex` (`com_apple_backup_excludeItem`), durable state in `~/.local/state/codex` (or `Application Support`), and short sockets in `$TMPDIR/codex/d.sock` (macOS, ~49 B prefix) / `$XDG_RUNTIME_DIR/codex/d.sock` (Linux, `/tmp/codex-$UID/d.sock` `0700` fallback). | Reconcile `§29` directly to `§6.1`/`§6.3`/`§18.1` (`codex` + `codex-elevated`, `config.toml`, XDG/Apple cache vs state split, short runtime socket), fix `coded` → `codexd` and `NFR8` static wording. |
| **C87-24** | `[PERFECTION]` | L3-12 | 01 `§4.2`; 03 `§21.10`, `§22.5`; 04 `§24.5`, `§25.5`, `§28.1`, `§29`, `NFR2`, `NFR3`, `NFR5`, `NFR17`–`NFR18`, `NFR23`, `NFR62`, `NFR64` | `§29` mandates `"Rust on tokio"` without pool isolation, actor ownership, or backpressure limits; running blocking `flock`/`F_FULLFSYNC`/SQLite/ONNX/scans on tokio workers breaks `NFR2`/`NFR3`/`NFR17`/`NFR62`, and unbounded IPC push queues let a paused client OOM the daemon (`NFR5`). | Specify four isolated execution planes in `§29` (2–4 thread tokio IPC/timers; bounded `rayon` CPU pool; dedicated OS threads for commit, SQLite WAL, and journal batching; dedicated ONNX worker with capped `intra_op`), cancellation-safe actor handoff via `mpsc`+`oneshot`, `ArcSwap`/`DashMap` read hot paths, and 256-frame bounded subscriber queues transitioning slow consumers to `Lagged { epoch, seq }`. | Document mandatory `spawn_blocking` isolation for disk/SQLite/ONNX work and add a 256-frame per-subscriber drop-and-resync bound in `§29.3`. |
| **C87-25** | `[PERFECTION]` `[CROSS-LINK]` | L2-13, L2-16 | 01 `§7.13`; 02 `§10.5`; 03 `§21.6`–`§21.7`; 04 `D8`, `Annex L.4` | APFS volumes share container pools and purgeable space (`df` double-counts free space); `cfprefsd` buffers writes so plist `mtime` lags, and `defaults write -dict-add` cannot edit nested dicts; Linux `disk.fill` over `f_bfree` misreports 95% at `ENOSPC`; and `ps eww`/`/proc/pid/environ` observe initial `execve` env only. | Expose APFS `container_id` + `purgeable_bytes`/`available_important_bytes`; use `defaults export` + short TTL (1–5 s) for reads and `defaults import <domain> -` (after CAS) for nested dict/array writes; compute Linux `mount.used` from `f_bavail`; replace `df` subprocesses with direct `statvfs(2)`/`getfsstat(2)`; tag `§10.5` runtime env entries `@observed_at = "exec"`. | Document APFS pool caveat and `@observed_at = "exec"`, align `D8` with `§7.13` (`defaults export` read + short TTL), and fix Linux `f_bavail` formula in `§21.6`. |
| **C87-26** | `[SOUNDNESS]` `[PERFECTION]` `[ENABLER]` | L1-13, L4-14 | 00 `§1.6`, `§1.9`, `Annex E`; 04 `Annex B`, `Annex D`, `Annex F`, `Annex G`, `Annex H`, `Annex J`, `Annex K`, `Annex L`, `P15` | `P1–P10` collides between Constitution Principles (`§1.6`) and Write-Path Property Tests (`Annex J.1`); `D108` is duplicated with conflicting Nix installers; superseded requirements (`R69`, `R89`, `R171`) stay active; `§27.15` R-citations are off by one; 15+ remapped section ranges and `Annex G.1` are broken/incomplete; and `Annex J` lacks invariants for language, planes, leases, 3-way rollback, multi-witness verification, session recovery, and `sys` parity. | Apply every row of Section 2's patch table; rename `Annex J.1` invariants to `INV1–INV10` and add `INV11–INV18` covering all post-v0.1 subsystems; build a CI **Spec Referential-Integrity Linter** (extending `Annex K`) checking every `§N.M`, range, ID table, `E_*` code, and `Annex G.1` coverage on every commit. | Apply Section 2's patch table mechanically and rename `Annex J.1` `P1–P10` → `INV1–INV10` (deferring `INV11–INV18` and the CI linter to v2.2). |

---

### Tier 3 — Force-Multiplier Enablers & Cross-Chapter Unifications

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-27** | `[ELEVATION]` `[INTRA-LINK]` `[CROSS-LINK]` | L1-7, L2-6, L4-3 | 00 `§1.8`; 01 `§7.4`, `§7.8`–`§7.9`, `§8.6`, `§9.6`, `§10.1`–`§10.5`; 02 `§11.4`, `D24`, `D60`–`D64`, `D82`, `R35`, `R94`–`R101` | `@layers` (`§7.8`) and `@planes` (`§10.1`) duplicate configuration precedence, misstate a branching poset (`user-login` ∥ `user-shell`, `agent` ∥ `shell`) as a linear chain, collide dynamic `@<plane>` facets (`env.TMPDIR@agent:claude`) with closed `@facet` names (`§7.4`), misstate `launchctl setenv` as reaching `gui/<uid>`, cannot express `PATH` prepend/append, and fragment provenance across five separate enums. | Unify `§7.8` and `§10.1` into one **Scope Stack Poset** addressed via structured facet `env.TMPDIR@scope["program"]` (or `@layers.<scope>`) with per-cell merge semilattice (`LastWins`, `ListPrepend`/`Append`, `SetUnion`, `Constrain`); remove `launchctl setenv` from `gui/<uid>` claims (LaunchAgent plist only); collapse all five provenance vocabularies into one `@prov { confidence, origin, source_ref, observed_at, tool_version? }`. | Keep `§7.8` (file layers) and `§10` (env planes) separate, but fix `§10.1` to declare a DAG poset, retire bare `@user` in `§10.3`, quote `agent:<id>` facets (`@"agent:claude"`), and correct `launchctl setenv` in `§10.4`/`R99`/`D64`. |
| **C87-28** | `[ELEVATION]` `[INTRA-LINK]` | L1-9, L4-9 | 02 `§11.5`; 04 `§25`, `§26`, `D11`, `D27`, `D85`, `D125`, `R41`, `R196`, `NFR14`, `NFR46`, `Q59`, `Annex I.5` | Unreviewed `§25` and new `§26` specify the same recall pipeline with conflicting chunk sizes (`512` vs `64–128`), kind-mixing rules, eval sets (`250` vs `200–500/kind`), and three competing model-tier definitions (`full`/`lite` in `§I.5`, `minimal`/`balanced`/`generous` in `§26.8`, and `1.7B` `llama.cpp` in `§11.5`). | Merge `§25` and `§26` into one authoritative Discovery & Retrieval chapter (keeping `§25`'s card schema, sidecar layout, and `pkg.describe` rules, and adopting `§26`'s per-kind ranking, build-time classifier, and unified 3-tier ONNX/parser stack `D125`), marking `D27`/`R41`/`§I.5` superseded. | Keep both chapters with an explicit boundary (`§25` = storage/cards/fetch, `§26` = signals/fusion/models), delete duplicated model/chunk/eval text from `§25` and `§I.5`, and point `§11.5`/`Q59` at `D125`'s 3 tiers. |
| **C87-29** | `[ENABLER]` `[CROSS-LINK]` | L1-12 | 01 `§8.6`; 02 `§11.4`, `§15.5`, `§16.2`; 04 `§27.5`, `§27.15` (items 4, 7, 10), `§28.2`, `R207`, `R209`, `D131`, `D132` | Typed switch schemas (`ExistingPath`, `CreatablePath`), toolcards, and typed contracts are already paid for, yet `GraphAnchor` read sets, `§28.2` prefix leases, `§15.5` risk classes, parallel commutativity, and `R209` "no undeclared effects" checks are modeled as four separate mechanisms. | Add `effect: EffectSignature` (`read_path`, `write_path`, `create_path`, `delete_path`, `pkg_mutate`, `net_io`, `pure`) to toolcard option schemas and implement one pure `derive_effects(&Contract<Resolved>) -> EffectSummary` feeding `GraphAnchor`, prefix leases, parallel commutativity, risk class, and `R209` post-execution delta audits. | Derive read/write path sets from existing `ExistingPath`/`CreatablePath` switch types in `§8.6` to populate `§28.2` leases and `§15.5` risk classes, leaving `R209` undeclared-effect auditing to manual node annotations. |
| **C87-30** | `[ENABLER]` `[CROSS-LINK]` | L3-9, L3-15 | 02 `§15.9`, `§16.10`, `§17.2`, `§18.5`, `§19.2`, `§19.6`; 03 `§22.3`, `§23.3`; 04 `§24.6`, `§27.15`, `D15`, `D132`, `R210` | The engine computes separate ad-hoc digests (`blake3` for files/snapshots, `sha256` for session footers, ununified `confirm_token` plan vs single-file hashes, `idem_key` fingerprints) and tracks peers/jobs by raw PID. | Standardize on `BLAKE3` everywhere (adding `prev_hash` chaining to `audit.jsonl` and `.session` for tamper-evident verification); define one canonical `PlanDigest(Blake3)` reused for `confirm_token` (generalized to `Mutation \| Contract` and consumed atomically in `state.db`), `idem_key` fingerprint, `PlanKey`, and PROV-O/OpenLineage export; pair `SO_PEERCRED`/`getpeereid` with `SO_PEERPIDFD` (Linux) / `LOCAL_PEERTOKEN` (macOS). | Generalize `confirm_token` in `state.db` to support both `Mutation` and `Contract` scopes and unify on `BLAKE3` for `PlanDigest` and `idem_key`, deferring log hash-chaining and `SO_PEERPIDFD`. |
| **C87-31** | `[ENABLER]` `[SOUNDNESS]` | L2-17, L2-18 | 00 `§1.8`; 02 `§15.5`–`§15.6`, `§16.7`; 03 `§21.6`, `§21.11`; 04 `§24.5`, `§28.3`, `NFR3`, `NFR27` | Process-group `SIGKILL` leaks `setsid()`-escaped descendants and 1 Hz polling misses short-lived children in `fg`; meanwhile snapshots and multi-GB move staging copy/compress bytes even on CoW filesystems (APFS/Btrfs/XFS). | Track job process trees natively via transient `systemd --user` cgroup v2 scopes (`cgroup.procs`, `cpu.stat`, leak-free `cgroup.kill`; `PR_SET_CHILD_SUBREAPER`+`pidfd` fallback) on Linux and `kqueue EVFILT_PROC NOTE_TRACK` + `proc_listchildpids` on macOS; add a CoW `clonefile(2)`/`FICLONE` fast path in `§24.5` snapshots and large-file undo staging (falling back to `.zst` on `EXDEV`/ext4). | Add `clonefile(2)`/`FICLONE` opt-in fast path for large-file snapshots (> 1 MB) and walk descendant PIDs via `proc_listchildpids`/`/proc` on cancel without requiring systemd transient scopes. |
| **C87-32** | `[ELEVATION]` `[ENABLER]` `[BLINDSPOT]` | L4-15 | 02 `§17.2`, `§18.6`; 03 `§21.14.1`; 04 `§29.5`, `Annex C` (`NFR1–NFR64`), `Annex I` | 64 quantitative NFR budgets have no runtime introspection surface beyond coarse `status` fields, leaving resolver stalls, watcher storms, lease contention, and frame drops invisible to users and agents. | Expose read-only engine telemetry cells under `eng.metrics.*` (`resolvers.<domain>`, `watchers`, `leases`, `recall`, `tui`) reusing `§21.14.1`'s `@hist` ring primitive so existing widgets and `codex-lang` profile the engine live. | Add structured latency/watcher/lease counters to `status --verbose` JSON output without adding new graph cells or `@hist` rings. |
| **C87-33** | `[ENABLER]` | L4 Enabler Catalogue | 01 `§7.8`–`§7.9`, `§7.12`, `§7.14`, `§8.6`, `§10.3`, `§10.5`; 02 `§11.2`, `§11.4`, `§12.5`, `§13.8`, `§16.12`; 03 `§21.6`, `§22.2`, `§22.6`; 04 `§27.8`, `§27.10`, `§27.15`, `R130`, `R210` | Eight high-value user/agent capabilities are already paid for by existing snapshots, CST validators, planes, toolchain locks, sessions, and PROV-O exporters yet remain unexposed. | Register as built-in pure routines/verbs (Ring 2): `sys.diff(t1, t2)` / `comp.<name>@drift`, `session.<id>~extract-chain`, `chain.check_portability(<toolchain-id>)`, `cell@dependents` blast radius, `comp.<name>@doctor`, `contract.compare(planA, planB)`, `txn.<id>~bundle` redacted incident export, and `host.help` passive micro-pane trigger. | Ship only `comp.<name>@doctor` and `txn.<id>~bundle` in v1.1 (highest operational debugging leverage) and record the remaining six as post-v1.1 extension recipes. |

---

### Tier 4 — Strategic Blind Spots & Horizon Hardening (v2.2 → v3.0)

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-34** | `[BLINDSPOT]` `[SOUNDNESS]` `[CROSS-LINK]` | L2-8, L4-13 | 00 `§1.8`; 02 `§14.7`, `§15.3`, `§15.5`–`§15.6`, `§18.1`, `§18.3`; 04 `§27.13` | On macOS, a `LaunchAgent` daemon does not inherit Terminal's TCC grants (Full Disk Access, `~/Downloads`/`~/Pictures` Folder Privacy, `Photos.sqlite`, `osascript` Automation), causing Walk A to fail with `EPERM` under the daemon even when CLI fallback succeeds. | Add `E_TCC_DENIED` to `§17.3`/`§24.8` with exact System Settings remediation hints, add `sys.security.tcc` / `codex doctor --tcc` probe at `codex service install`, declare TCC prerequisites in dry-run preconditions, and package the macOS LaunchAgent inside a signed minimal `.app` bundle with `Info.plist` usage descriptions. | Add `E_TCC_DENIED` detection + `codex doctor --tcc` diagnostic command and document manual Full Disk Access / Automation grant steps in `§18.3`, deferring `.app` bundle packaging until signed releases. |
| **C87-35** | `[BLINDSPOT]` `[SOUNDNESS]` | L2-9 | 01 `§7.13`–`§7.14`; 02 `§10.7`, `§14.7`, `§18.1`; 03 `§21.6`; 04 `Q17`, `Annex I.5`, `Annex L.2`–`L.4` | `/proc/meminfo` and `lscpu` ignore Linux cgroup v2 limits (causing OOM kills when loading models inside containers); `systemd --user` linger requires root/polkit (killing detached jobs on SSH logout); `libsecret`/`gsettings`/macOS Keychain fail in headless SSH/containers; and `hidepid=2` restricts `/proc/<pid>` visibility without `partial` marking. | Read `/sys/fs/cgroup/memory.max` and `cpu.max` on Linux and expose `sys.memory.effective_limit_bytes` + `sys.virtualization.container` (driving model tier selection); warn on `wait: detach` when linger is disabled; surface `E_KEYRING_LOCKED` with an opt-in headless secret provider (env-fd/encrypted store); mark `hidepid=2` process/port cells `partial`. | Read cgroup v2 `memory.max` for model-tier gating (`Q17`) and document no-linger and headless-keyring degradation warnings in `§18.1` and `§10.7`. |
| **C87-36** | `[BLINDSPOT]` | L4 Blind-Spot Horizon | 02 `§13.2`, `§13.5`, `§13.8`; 04 `NFR5`, `NFR59`, `NFR60` | Parsing `422.8 MB` nixpkgs `packages.json`, `32.9 MB` Homebrew `formula.json`, or `24.5 MB` `lsregister -dump` in-process spikes daemon RSS orders of magnitude above `NFR5` (`≤ 60 MB`) with allocator fragmentation that glibc/macOS rarely returns to the OS. | Execute catalogue ingestion and `lsregister` parsing inside a short-lived streaming worker subprocess (`codex internal ingest`) that writes directly into SQLite/mmapped binary cache files and exits, keeping the long-lived daemon RSS strictly within `NFR5`. | Use `serde_json` streaming deserializer (`Deserializer::from_reader`) in-process with `jemalloc` `MALLCTL` decay tuning (`dirty_decay_ms`) and explicit post-ingest arena purge. |
| **C87-37** | `[BLINDSPOT]` `[SOUNDNESS]` | L1-11, L2-6, L2-10, L3-16, L4 Blind-Spot Horizon | 01 `§7.6`; 02 `§13.8`, `§18.3`, `§19.4`; 04 `§24.5`, `§27.5`, `NFR4`, `Annex I.4` | Five edge-case hazards remain unaddressed: (1) `flock` returns `ENOLCK`/`EOPNOTSUPP` on NFS/SMB/FUSE mounts; (2) atomic temp files fail in read-only parent directories (container bind-mounts) and leak orphan `.codex.*.tmp` files after `SIGKILL`/`ENOSPC`; (3) runtime socket directories in shared `/tmp`/`$TMPDIR` are vulnerable to local-user squatting; (4) POSIX filenames containing `\n` or leading `-` corrupt `CommandProxy` line-splitting and inject flags when tools lack `--`; and (5) `x86_64-darwin` nixpkgs drop (`71` attrs) and `NFR4` offline exceptions are misstated. | Fail closed (`E_UNSAFE_PATH`) on `flock` `ENOLCK`/`EOPNOTSUPP` with explicit `--allow-network-fs` CAS-only opt-in; return `E_DIR_NOT_WRITABLE` for read-only parent dirs (opt-in `--in-place` with snapshot) + startup sweep of dead-PID `.codex.*.tmp` files; enforce `mkdir(0700)` + `lstat` `uid == euid` + `!S_ISLNK` on runtime socket dir bind/connect; prefer `-z`/`-0`/JSON codecs and prefix relative `-`-leading filenames with `./` in `§27.5`; mark `x86_64-darwin` Homebrew-primary (`§I.4`) and list all opt-in network ops in `NFR4`. | Verify runtime socket dir `0700`/ownership, sweep dead-PID `.codex.*.tmp` files, prefix leading-`-` operands with `./` when `--` is unverified, and update `§I.4`/`NFR4`, leaving network-FS `flock` and read-only parent dirs as documented refusals. |

### M.5 Lens 1–4 finding index (all 62 findings)

Each row is a finding of the four lens reports; every one is absorbed in the chapter/section it
names and carried into the C87 items above (the class tags and the full diagnosis/evidence are in
`docs/1-specification/04-review/out/lens*.md`). `L1-*` map to C87-1…16, 19, 21–30; `L2-*` to C87-1, 3, 6, 7, 11,
13, 15, 18, 22–25, 31, 34–37; `L3-*` to C87-1–5, 9–14, 16, 19, 24, 27, 29–31; `L4-*` to C87-6–8,
17–20, 22–24, 28, 32, 33, 34, 36.

| ID | Class | Finding | Disposition |
|---|---|---|---|
| L1-1 | `[SOUNDNESS]` | [SOUNDNESS] `enum Value` omits first-class types and contradicts totality of equality/ordering | absorbed — see body amendments and C87 items |
| L1-2 | `[SOUNDNESS]`, `[PERFECTION]` | [SOUNDNESS] [PERFECTION] `CellPath` and `codex-lang` grammars (§7.2, §8.2) fail to parse the specification's own expressions and collide on `?` and `-` | absorbed — see body amendments and C87 items |
| L1-3 | `[SOUNDNESS]` | [SOUNDNESS] Postfix child-before-verb fallback (§8.4) causes silent data-dependent semantic hijacking | absorbed — see body amendments and C87 items |
| L1-4 | `[SOUNDNESS]`, `[BLINDSPOT]` | [SOUNDNESS] [BLINDSPOT] Write-gate durability contradiction, three-way rollback algebraic impossibility, and overlay phantom reads | absorbed — see body amendments and C87 items |
| L1-5 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Three drifting schemas for `Plan` (§15.5), `Contract` (§16.2), and `Chain` (§27.1), plus incompatible priority and error enums | absorbed — see body amendments and C87 items |
| L1-6 | `[SOUNDNESS]` | [SOUNDNESS] `PlanKey` omits execution context and temporal bucket, causing cross-grant cache poisoning and stale date plans | absorbed — see body amendments and C87 items |
| L1-7 | `[SOUNDNESS]`, `[ELEVATION]`, `[INTRA-LINK]` | [SOUNDNESS] [ELEVATION] [INTRA-LINK] Two unreconciled precedence models (`@layers` §7.8 vs `@planes` §10.1), non-linear poset misstated as a chain, and §9.6 contradiction | absorbed — see body amendments and C87 items |
| L1-8 | `[SOUNDNESS]`, `[INTRA-LINK]` | [SOUNDNESS] [INTRA-LINK] `sys` root-sovereignty conflict, three divergent `sys` path schemas, and `ip -j route` / NFR1 contradictions | absorbed — see body amendments and C87 items |
| L1-9 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Unreviewed §25 vs new §26: conflicting retrieval specs and mathematically impossible RRF score bands | absorbed — see body amendments and C87 items |
| L1-10 | `[SOUNDNESS]` | [SOUNDNESS] Crate workspace, binary count, config format, and state directory contradictions (§6.1/§6.3/§18.1 vs §29.1/§29.2) | absorbed — see body amendments and C87 items |
| L1-11 | `[BLINDSPOT]`, `[CROSS-LINK]` | [BLINDSPOT] [CROSS-LINK] Daemon upgrade-rollback trap on `state.db` schema migration, Linux `inotify` exhaustion, and `x86_64-darwin` support cliff | absorbed — see body amendments and C87 items |
| L1-12 | `[ENABLER]`, `[CROSS-LINK]` | [ENABLER] [CROSS-LINK] Static effect & read/write-set inference from typed `Contract` + Toolcards | absorbed — see body amendments and C87 items |
| L1-13 | `[SOUNDNESS]`, `[PERFECTION]`, `[ENABLER]` | [SOUNDNESS] [PERFECTION] [ENABLER] Ledger hygiene failures: `P1–P10` ID collision, duplicate `D108`, off-by-one R citations, unreviewed Annex J gaps, and Edition-1 cross-reference rot | absorbed — see body amendments and C87 items |
| L2-1 | `[SOUNDNESS]` | `[SOUNDNESS]` `flock` + `rename(2)` Inode-Replacement Race Clobbers Concurrent Writes | absorbed — see body amendments and C87 items |
| L2-2 | `[SOUNDNESS]` | `[SOUNDNESS]` Impossible POSIX Process Re-Attachment in PTY Handover + `SIGTTOU` / Async-Signal Safety Bugs | absorbed — see body amendments and C87 items |
| L2-3 | `[SOUNDNESS]` | `[SOUNDNESS]` Service Upgrade Handoff Deadlocks on `launchd` and Job Adoption Cannot `waitpid` Reparented Children | absorbed — see body amendments and C87 items |
| L2-4 | `[SOUNDNESS]` | `[SOUNDNESS]` `mv -n` Used as `dry_run` Mutates Disk, and Unexpanded `~` in Shell-Less `argv` Fails `ENOENT` | absorbed — see body amendments and C87 items |
| L2-5 | `[SOUNDNESS]` | `[SOUNDNESS]` `fchmod` After `system.posix_acl_access` Corrupts Linux ACLs; `fcopyfile` / `setxattr` Fail on Protected Kernel Xattrs | absorbed — see body amendments and C87 items |
| L2-6 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Seven Unreconciled Cross-Chapter Platform & Binary Contradictions | absorbed — see body amendments and C87 items |
| L2-7 | `[SOUNDNESS]` · `[BLINDSPOT]` | `[SOUNDNESS]` Path Containment TOCTOU, APFS Case/Unicode Aliasing, Firmlinks & Bind-Mount Lease Bypasses | absorbed — see body amendments and C87 items |
| L2-8 | `[BLINDSPOT]` · `[SOUNDNESS]` · `[CROSS-LINK]` | `[BLINDSPOT]` macOS TCC (Full Disk Access, Folder Privacy, Automation) Breaks the `LaunchAgent` Daemon Split-Brain | absorbed — see body amendments and C87 items |
| L2-9 | `[BLINDSPOT]` · `[SOUNDNESS]` | `[BLINDSPOT]` Linux Container/Cgroup Limits, Non-Systemd Environments, `nethogs` Privilege, and `sys` / Annex L Factual Errors | absorbed — see body amendments and C87 items |
| L2-10 | `[BLINDSPOT]` | `[BLINDSPOT]` System Sleep/Wake Clock Divergence and Read-Only Parent Directory / Orphaned Temp File Failure Regimes | absorbed — see body amendments and C87 items |
| L2-11 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Durability Inversion: `F_FULLFSYNC` on Best-Effort Journal vs. Plain `fsync` on Authoritative Write Gate | absorbed — see body amendments and C87 items |
| L2-12 | `[SOUNDNESS]` · `[ELEVATION]` | `[SOUNDNESS]` Linux `inotify` Watch-Limit Exhaustion, Non-Recursiveness & Atomic-Rename Watch Detachment | absorbed — see body amendments and C87 items |
| L2-13 | `[CROSS-LINK]` · `[INTRA-LINK]` | `[CROSS-LINK]` `cfprefsd` Stale-mtime Blind Spot, Exec-Time Stale Process Env, and `sys.net.ports` 4-Way Collision | absorbed — see body amendments and C87 items |
| L2-14 | `[ELEVATION]` · `[SOUNDNESS]` | `[ELEVATION]` Eliminate the `_codex` Multi-User Broker Daemon via Read-Only OS Page-Cache `mmap` Sharing | absorbed — see body amendments and C87 items |
| L2-15 | `[ELEVATION]` · `[CROSS-LINK]` | `[ELEVATION]` Separate the File Write Gate (§24) from an Imperative/API Mutation Gate for `container`, `defaults`, `launchctl`, `net`, and `pkg` | absorbed — see body amendments and C87 items |
| L2-16 | `[PERFECTION]` | `[PERFECTION]` Bare-Metal Hardening Details for `openat2`, `APFS` Space Accounting, and `defaults` Plist Typing | absorbed — see body amendments and C87 items |
| L2-17 | `[ENABLER]` · `[SOUNDNESS]` | `[ENABLER]` Kernel-Native Process-Tree Tracking (`kqueue EVFILT_PROC` + Linux Cgroups v2 / `pidfd_open`) Replaces Polling & Fixes Escaped-Child Cancellation | absorbed — see body amendments and C87 items |
| L2-18 | `[ENABLER]` | `[ENABLER]` Copy-on-Write Clones (`clonefile(2)` / `FICLONE`) for Instant, Zero-Byte Snapshots and Undo Staging | absorbed — see body amendments and C87 items |
| L3-1 | [SOUNDNESS] | [SOUNDNESS] `flock`-on-replaced-inode race, parent-path TOCTOU, and `E_VERIFY` clobber in the write gate | absorbed — see body amendments and C87 items |
| L3-2 | [SOUNDNESS] | [SOUNDNESS] Unconstrained `exec` `argv`/`stdin_path` and `fs.*` reads bypass grants, write gate, and `@secret` masking | absorbed — see body amendments and C87 items |
| L3-3 | [SOUNDNESS] | [SOUNDNESS] `own_writes` ordering contradiction, unbounded retention, and dirty-overlay read isolation hazards | absorbed — see body amendments and C87 items |
| L3-4 | [SOUNDNESS] | [SOUNDNESS] Path-prefix lease AB-BA deadlocks, TTL split-brain without fencing, and view/alias bypass | absorbed — see body amendments and C87 items |
| L3-5 | [SOUNDNESS] | [SOUNDNESS] Daemon upgrade `SCM_RIGHTS` fd leak on macOS, rollback socket loss, and unadoptable reparented child exit codes | absorbed — see body amendments and C87 items |
| L3-6 | [SOUNDNESS] | [SOUNDNESS] Index-time `--help` execution of untrusted `$PATH` binaries and span-slicing poisoning of `dry_run` | absorbed — see body amendments and C87 items |
| L3-7 | [SOUNDNESS] | [SOUNDNESS] PTY relay bidirectional deadlock, cancellation corruption, escape-sequence injection, and `auto`-handover escalation | absorbed — see body amendments and C87 items |
| L3-8 | [SOUNDNESS] | [SOUNDNESS] Secret leakage via unparsed chunks, unspecified `@secret` spawn injection, and unhardened state permissions | absorbed — see body amendments and C87 items |
| L3-9 | [SOUNDNESS] | [SOUNDNESS] `codex-elevated` root-helper attack surface and `confirm_token` multi-node contract gap | absorbed — see body amendments and C87 items |
| L3-10 | [SOUNDNESS] | [SOUNDNESS] Mutating or compacting mmapped vector sidecars causes Rust UB (`SIGBUS` / data race) | absorbed — see body amendments and C87 items |
| L3-11 | [ELEVATION] | [ELEVATION] Unify write serialization, leases, and containment into one `(DevIno)` Resource Coordinator + OS sandbox | absorbed — see body amendments and C87 items |
| L3-12 | [PERFECTION] | [PERFECTION] Explicit executor topology, cancellation-safe actors, and bounded backpressure channels for Annex I budgets | absorbed — see body amendments and C87 items |
| L3-13 | [INTRA-LINK] | [INTRA-LINK] Reconcile five internal contradictions across security, scheduling, journaling, and workspace layout | absorbed — see body amendments and C87 items |
| L3-14 | [CROSS-LINK] | [CROSS-LINK] `machine`-mode epoch split, `StreamHandle` leak vector, and `codex-lang` memory/fuel limits | absorbed — see body amendments and C87 items |
| L3-15 | [ENABLER] | [ENABLER] Unify `BLAKE3` into hash-chained logs, one universal `PlanDigest`, and `pidfd`/`audit_token_t` identity | absorbed — see body amendments and C87 items |
| L3-16 | [BLINDSPOT] | [BLINDSPOT] macOS APFS case/Unicode quirks, socket squatting, `flock` on NFS/FUSE, process-group escapes, and async-signal-unsafe handover restore | absorbed — see body amendments and C87 items |
| L4-1 | `[ELEVATION]` `[CROSS-LINK]` | [ELEVATION] Decouple the Specification into a Three-Ring Concentric Architecture (Kernel, Grounding, Workspace) | absorbed — see body amendments and C87 items |
| L4-2 | `[SOUNDNESS]` `[ELEVATION]` `[CROSS-LINK]` | [SOUNDNESS] Root Taxonomy Schism: `sys` Single-Root Mandate vs. 22 Scattered Peer Namespaces | absorbed — see body amendments and C87 items |
| L4-3 | `[ELEVATION]` `[INTRA-LINK]` `[CROSS-LINK]` | [ELEVATION] Unify Four Overlapping Layering, Plane, and Provenance Models | absorbed — see body amendments and C87 items |
| L4-4 | `[ELEVATION]` `[CROSS-LINK]` `[SOUNDNESS]` | [ELEVATION] Unify the Three Disconnected Execution Surfaces into One Contract IR and One MCP Surface | absorbed — see body amendments and C87 items |
| L4-5 | `[SOUNDNESS]` `[PERFECTION]` `[CROSS-LINK]` | [SOUNDNESS] Flagship Dry-Run Defect (`mv -n` Mutates Disk) and Missing Partial-Iteration Compensation Algebra | absorbed — see body amendments and C87 items |
| L4-6 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Write-Gate Concurrency & Integrity Holes: `flock` Across `rename`, Overlay Poisoning, and Tool-Node Bypass | absorbed — see body amendments and C87 items |
| L4-7 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] POSIX `waitpid` Impossibility and PID Reuse Break Daemon Update Job Adoption | absorbed — see body amendments and C87 items |
| L4-8 | `[BLINDSPOT]` `[CROSS-LINK]` `[SOUNDNESS]` | [BLINDSPOT] Forward `state.db` Migrations Break Two-Generation Rollback, and `D118` Breaks `machine`-Mode Upgrades | absorbed — see body amendments and C87 items |
| L4-9 | `[SOUNDNESS]` `[INTRA-LINK]` `[PERFECTION]` | [SOUNDNESS] Retrieval & Model Stack Contradictions: Impossible RRF Score Bands, 12×–50× Rerank Budget Overflow, and Three Conflicting Tier Definitions | absorbed — see body amendments and C87 items |
| L4-10 | `[PERFECTION]` `[INTRA-LINK]` `[SOUNDNESS]` | [PERFECTION] `codex-lang` Lexical Scoping Poisoned by Implicit `ctx` Prefix Resolution, Grammar Gaps, and Unspecified Predicate Syntax | absorbed — see body amendments and C87 items |
| L4-11 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Compound Security Gaps: Executing Untrusted Binaries at Index Time, Cross-User Leakage in Daemon Segment, and Env-Inheritance Contradiction | absorbed — see body amendments and C87 items |
| L4-12 | `[CROSS-LINK]` `[SOUNDNESS]` `[PERFECTION]` | [CROSS-LINK] Part II vs. Part IV Structural Drift: Divergent Crate Maps, Binary Topologies, and macOS State/Cache/Socket Paths | absorbed — see body amendments and C87 items |
| L4-13 | `[BLINDSPOT]` `[SOUNDNESS]` | [BLINDSPOT] Platform Traps Unaccounted For: macOS TCC/FDA Under `launchd`, APFS Case/NFD Collisions, and `inotify` Watch Exhaustion | absorbed — see body amendments and C87 items |
| L4-14 | `[PERFECTION]` `[INTRA-LINK]` | [PERFECTION] Resolve Edition 2.1 Accretion Artifacts: Contradictory Decisions, Reversed Facts, and Corrupted Cross-Reference Ranges | absorbed — see body amendments and C87 items |
| L4-15 | `[ELEVATION]` `[BLINDSPOT]` `[ENABLER]` | [ELEVATION] Add a First-Class Self-Observability Subtree (`eng.telemetry.*` / `sys.codex.*`) to Enforce the 64 NFR Budgets | absorbed — see body amendments and C87 items |

### M.6 Scheduled later, not omitted

- **Ring 3 (v1.2)** — the full TUI, PTY relay, micro-panes, themes/fonts/motion stay a replaceable
  client over Ring 1 IPC (C87-17); no Ring 1/2 requirement depends on them.
- **Enabler verbs** — `comp.<name>@doctor` and `txn.<id>~bundle` ship in v1.1; the other six
  enablers of C87-33 are recorded as Ring 2 recipes.
- **macOS `.app` bundle packaging** for the LaunchAgent is required by C87-34 and lands with signed
  releases; the `E_TCC_DENIED` code, `codex doctor --tcc` probe and dry-run preconditions are
  already normative.
- **Tier 4 horizon hardening** (C87-34…37) is applied as normative requirements above; items whose
  Option A names a later release (e.g. `--allow-network-fs` opt-in, read-only-parent `--in-place`)
  are written as opt-ins and stay opt-in.

Nothing in the five lens reports is left unaccounted for; the only deliberate reductions are the
Option B alternatives, which the user declined by accepting Option A across the board.


---
