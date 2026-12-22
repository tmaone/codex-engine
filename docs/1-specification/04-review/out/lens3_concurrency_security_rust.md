# Lens 3 — Concurrency, Security & Principal Rust Blueprint

## Verdict

- **Write-gate and path-containment primitives contain live TOCTOU and lost-update races:** §19.3 opens the parent directory by path after `realpath()`, §24.5 takes `flock` on an inode that `rename` immediately unlinks (breaking CLI-fallback mutual exclusion and CAS), and §24.5 step 8's auto-restore on `E_VERIFY` can clobber legitimate concurrent writes.
- **Agent isolation has multiple hard bypasses:** Allowing `exec` on binaries such as `git` or `jq` (§19.2) with unconstrained `argv`/`stdin_path` (§17.2) bypasses path containment (§19.3), `@secret` masking (§19.5), the write gate (§24), and gives arbitrary shell execution (`git -c core.fsmonitor=...`); raw `fs.*` reads similarly bypass config-level `@secret` masking.
- **Daemon upgrade handoff (§18.5) and restart job adoption (§28.4) are broken under POSIX/macOS semantics:** Exiting the old daemon on `ack` before `/health` destroys the only owner of a daemon-owned socket on rollback; macOS lacks `MSG_CMSG_CLOEXEC` (risking listening-socket fd leaks into child processes); reparented jobs cannot be `waitpid`-ed by a new daemon to collect exit status.
- **Concurrency control is under-specified and internally contradictory:** `own_writes` ordering contradicts between §9.3 and §24.5, per-node TTL leases (§28.2) lack canonical lock ordering and fencing tokens, mmapped vector sidecars (§25.5) cannot safely receive in-place deltas/compaction in Rust without UB/`SIGBUS`, and priority classes, error codes, binary names, and secret rules diverge across chapters.
- **Annex I latency and RSS budgets (NFR1–NFR64) are unachievable without explicit Rust runtime separation:** Synchronous `flock`, `F_FULLFSYNC`, `fcopyfile`, SQLite, vector scans, and ONNX inference share tokio's runtime unless isolated into dedicated pools with bounded, coalescing backpressure channels.

## Findings

### L3-1 — [SOUNDNESS] `flock`-on-replaced-inode race, parent-path TOCTOU, and `E_VERIFY` clobber in the write gate
- **Class:** [SOUNDNESS]
- **Location:** §19.3, §24.5, §6.2, §29.4, P2, NFR10, D4, D5
- **Diagnosis:** Four compounding defects break the write gate's atomicity and containment guarantees:
  1. **Intermediate-directory TOCTOU (§19.3):** Step 4 opens the parent directory by path after `realpath()` (step 2). Any intermediate path component between `canonical(root)` and the parent can be swapped to a symlink between steps 2 and 4.
  2. **`flock` + `rename` inode-swap race (§24.5, §6.2):** Step 1 locks the *target file's inode* (`flock` on target fd), then step 7 unlinks that inode via `rename(tmp, target)`. Under CLI fallback (§6.2) or concurrent helpers, Process B can open the old inode before Process A's `rename`, block on `flock`, wake after Process A unlocks, re-read the *stale unlinked inode* (matching `base_hash`), and `rename` over Process A's committed file — silently clobbering A's write despite CAS. Even without a stale fd, a second writer opening the new inode immediately after step 7 acquires `flock` concurrently while Process A is still in step 8 (`Verify`).
  3. **Temp-file and `rename` path TOCTOU + `fcopyfile` ordering (§24.5 steps 3–5, 7):** Creating `.codex.<pid>.<rand>.tmp` without `O_CREAT | O_EXCL | O_NOFOLLOW` via `openat(parent_fd, ...)` allows symlink pre-planting; calling `rename(tmp, target)` by path re-exposes the parent path to TOCTOU; copying metadata (`fcopyfile` with `COPYFILE_METADATA`) *before* step 5 writes bytes fails if `UF_IMMUTABLE`/`UF_APPEND` flags or restrictive ACLs are copied before the write completes.
  4. **Destructive auto-restore on `E_VERIFY` + missing `F_FULLFSYNC` (§24.5 step 8, §29.4):** If a third party legitimately updates `target` between step 7 and step 8, step 8 reads a hash `!= result_hash` and blindly restores the pre-commit snapshot — overwriting the third party's file with stale pre-A bytes. Furthermore, §29.4 restricts `F_FULLFSYNC` on macOS to "the journal and snapshot index", omitting the committed target temp file and parent directory.
- **Proposal:**
  1. Anchor every granted root as an open `OwnedFd` and walk component-by-component using `openat(dirfd, seg, O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC)` (or `openat2` with `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS` on Linux ≥ 5.6), ending with `openat(parent_fd, leaf, O_NOFOLLOW | O_CLOEXEC)`.
  2. Replace target-inode `flock` with a **sibling/state lockfile** (or `flock` on the immutable `parent_dir_fd` / a canonical `(dev, ino)` lockfile under `run/locks/<blake3(canonical_path)>.lock`) so the lock inode is never unlinked by `rename`. Re-verify `fstat(target_fd)` matches `fstatat(parent_fd, leaf, AT_SYMLINK_NOFOLLOW)` `(dev, ino)` after acquiring the lock.
  3. Use `openat(parent_fd, tmp_name, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0o600)`, write bytes first, copy metadata excluding immutable/append BSD flags, `F_FULLFSYNC` (macOS) / `fdatasync` (Linux) on `tmp_fd`, `renameat(parent_fd, tmp_name, parent_fd, leaf)`, then `fsync`/`F_FULLFSYNC` on `parent_fd`.
  4. On step 8 (`Verify`), treat hash mismatch after a verified `fsync` + `renameat` as an **external concurrent modification** (`overwritten_by_other` warning + `E_CONFLICT_POST_COMMIT` with snapshot handle), never an automatic overwrite of disk state.
- **Evidence:**
  - §19.3: `"4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU)."`
  - §24.5: `"1. Take the file lock for this path (\`flock\` on the target fd; non-blocking retry for 250 ms)."` / `"4. Copy metadata from the original to the temp"` / `"7. \`rename(tmp, target)\` — atomic within the directory"` / `"8. Verify: re-read, hash, compare to \`result_hash\`; on mismatch \`E_VERIFY\` and restore the snapshot through this same sequence"`
  - §29.4: `"temp file with copied mode/owner/xattrs → fsync (\`F_FULLFSYNC\` on macOS for the journal and snapshot index) → rename"`

### L3-2 — [SOUNDNESS] Unconstrained `exec` `argv`/`stdin_path` and `fs.*` reads bypass grants, write gate, and `@secret` masking
- **Class:** [SOUNDNESS]
- **Location:** §17.2, §19.2, §19.3, §19.4, §19.5, §7.5, D15, D16, P14
- **Diagnosis:** The agent trust boundary (§19.1) breaks down in three concrete ways:
  1. **Arbitrary shell execution and root escape via allowlisted binaries:** §19.2's own example grant allows `exec = { allow = ["git", "jq"] }`. Because §17.2 accepts arbitrary `argv` and `stdin_path`, an agent can invoke `git -c core.fsmonitor='sh -c ...' status` or `git -c alias.p='!sh -c ...' p` (full arbitrary code execution), `jq . ~/.ssh/id_rsa` or `stdin_path = "~/.aws/credentials"` (reading outside `roots` and bypassing `@secret`), or `git clean -fdx` / `git config --global` (mutating files outside the write gate).
  2. **Raw `fs.*` bypasses `@secret` masking:** §7.5 states the same file exists as raw bytes in `fs` and parsed structure in `config`, while §19.5 classifies `@secret` at parse time by key name. An agent with a root grant on `~/.config/app` is masked on `config."~/.config/app/config.json".api_key` yet can read the exact plaintext via `fs."~/.config/app/config.json"` (or via `dev.files.*` / `exec(jq)`).
  3. **Default `max_output` contradiction:** §19.2 shows `max_output = "1MB"` while §19.4 states `max_output` defaults to `256 KB` without clarifying precedence between grant cap and global cap.
- **Proposal:**
  1. Require every `exec` grant to bind to **typed switch/capability profiles** (from `@switches`, §8.6) with explicit subcommand/flag allowlists (e.g., `git.status`, `git.diff`, `jq.query`), banning dangerous config/hook flags (`-c`, `--exec`, `--upload-pack`, `--config-env`), and require **path-typed arguments and `stdin_path`** to pass §19.3 containment against the agent's `roots` before spawn.
  2. Enforce an OS child sandbox on every agent-initiated `exec`/`tool` subprocess: on Linux, Landlock LSM (`LANDLOCK_ACCESS_FS_*` restricted to granted roots + read-only `/usr`, `/lib`, `/nix/store`) + `PR_SET_NO_NEW_PRIVS` + network deny (`socket` seccomp filter when `network = false`); on macOS, restricted `posix_spawn` + sandbox profile / explicit fd inheritance allowlist.
  3. On `fs.*` byte reads for an agent, apply the shared secret-file denylist (`.netrc`, `.pgpass`, `*.pem`, `*.key`, `id_*`, `credentials`) and run the format adapter's `@secret` redaction mask over any file that has a writable/parseable config adapter (returning masked spans unless caller is the user with `--reveal`).
- **Evidence:**
  - §19.2: `"exec = { allow = ["git", "jq"], max_output = "1MB", timeout_ms = 10000 }"`
  - §17.2: ``| `exec` | `binary`, `argv?=[]`, `stdin_path?`, `timeout_ms?=10000` |``
  - §19.4: `"Binary allowlist per grant; \`max_output\` (default 256 KB) truncates with a marker; timeout kills the process group."`
  - §7.5: `"the same file is a byte stream in \`fs\` and a structure in \`config\`."`

### L3-3 — [SOUNDNESS] `own_writes` ordering contradiction, unbounded retention, and dirty-overlay read isolation hazards
- **Class:** [SOUNDNESS]
- **Location:** §9.1, §9.2, §9.3, §9.4, §24.2, §24.5, §24.7, R8, P3, D4, D5
- **Diagnosis:**
  1. **Direct ordering contradiction:** §9.3 requires recording `(path, new_hash)` in `own_writes` *before* `rename`, whereas §24.5 places `add (path, new_hash) to own_writes` in step 9 *after* `rename` (step 7) and `Verify` (step 8). Under §24.5's order, inotify/FSEvents fires between step 7 and step 9, misses `own_writes`, bumps `epoch`, invalidates the cache, and triggers a false external-change event (and potential `overwritten_by_other` warning).
  2. **Missing `own_writes` eviction causes silent missed invalidations:** Neither §9.3 nor §24.5 defines expiry or consumption of `own_writes`. If `(path, new_hash)` remains in the set after the watcher event (or if the OS coalesces the event away), a later external edit `new_hash → B → new_hash` matches the lingering entry and is silently dropped, leaving stale cache/index state.
  3. **Dirty reads across clients sharing a session:** §24.2 step 6 publishes pending writes to the session overlay *before* commit (`ack returns here`) and §9.2 rule 4 exposes the overlay to *all* reads in that session. Because TUI, CLI, and agents for the same uid share one session (§4.3, P3), Client B can read Client A's uncommitted dirty value, build a contract or `expect_hash` on it, and then watch Client A's commit fail with `E_CONFLICT` — with no specified semantics for whether the overlay stores per-cell values or projected file bytes, how `@hash` behaves while `Dirty`, or how `NodeState::Conflicted` is cleared.
- **Proposal:**
  1. Fix §24.5 so `(canonical_path, new_hash, commit_seq, expires_at = now + 2s)` is registered in `own_writes` **before** step 7 (`renameat`), and is **consumed on first matching watcher event** or evicted after 2 s (whichever comes first).
  2. Scope uncommitted overlay entries to `(client_id / patch_id)` or expose a explicit `dirty: true` + `base_hash` vs `pending_hash` split: reads from *other* clients in the same session see last-committed disk state (Read Committed) while the writing client sees its own overlay (Read-Your-Writes, R8). On commit failure, atomically drop the failed patch from the overlay and transition the client's watch cursor to `Conflict { patch_id, base_hash, disk_hash }`.
- **Evidence:**
  - §9.3: `"the committer records \`(path, new_hash)\` in an \`own_writes\` set *before* the rename; an event for that path whose re-hash matches is dropped."`
  - §24.5: `"7. \`rename(tmp, target)\` ... 8. Verify ... 9. Publish: record the history entry ... \`epoch += 1\`; add \`(path, new_hash)\` to \`own_writes\`"`
  - §24.2: `"6 overlay value visible to reads immediately; state = Dirty (ack returns here)"`
  - §9.2: `"4. Reads see the overlay first (read-your-writes, R8), then the cache, then disk."`

### L3-4 — [SOUNDNESS] Path-prefix lease AB-BA deadlocks, TTL split-brain without fencing, and view/alias bypass
- **Class:** [SOUNDNESS]
- **Location:** §16.6, §28.2, §7.5, §27.12, D112, R175
- **Diagnosis:**
  1. **AB-BA deadlock across nested/parallel nodes:** §28.2 acquires leases *per write node* ("acquired before a write node runs") rather than in a canonical global order at contract/stage boundary. A nested `contract` node (§16.3, §27.12) or `parallel` block holding a prefix lease on `/a` while a child node blocks waiting for `/b`, concurrent with another contract holding `/b` and requesting `/a/x`, deadlocks until TTL expiry.
  2. **Lease TTL expiry causes split-brain corruption:** §28.2 says a lease is "renewed while it runs, released on end or expiry." If renewal stalls (runtime saturation, laptop sleep/wake, slow `F_FULLFSYNC`), the lease expires and is granted to a conflicting contract *while the first node's subprocess (`mv`, `rsync`, `brew`) is still mutating disk* — because no fencing token is checked by external binaries and the daemon does not terminate the holder before releasing the lease.
  3. **Cell-view & symlink aliasing bypasses conflict checks:** Leases match string `paths[]` and `prefix?` (§28.2) / "paths, cells, packages, containers" (§16.6). Two contracts mutating `shell.fish.config.paths` and `config."~/.config/fish/config.fish".paths` (views of the same file, §7.5), or a symlink pointing inside a leased directory, present distinct strings and bypass conflict detection completely.
- **Proposal:**
  1. Resolve every write node's target cells/symlinks to **canonical physical resource keys** (`ResourceKey::File(DevIno)` or `ResourceKey::Prefix(CanonicalPath)` plus `ResourceKey::PkgManager(MgrId)` / `ResourceKey::Container(Id)`) before arbitration.
  2. Acquire multi-resource leases **atomically in strict lexicographic `ResourceKey` order** (all-or-nothing via `try_acquire_all`, else enqueue on the lowest conflicting key) and disallow nested `contract` nodes from holding parent write leases while blocking on child acquisitions (parent declares the union write set upfront, or releases before delegating).
  3. Replace wall-clock TTL expiry for *in-daemon* leases with **handle-owned RAII lease guards** tied to the job's supervision task + monotonic `fencing_token: u64` verified by the write gate; if a contract `deadline` expires, the lease is NOT released until the child process group is confirmed dead (`SIGKILL` + reaped).
- **Evidence:**
  - §28.2: `"A write-set lease is \`(token, paths[], prefix?, ttl, holder contract, node)\`. It is acquired before a write node runs, renewed while it runs, released on end or expiry."`
  - §16.6: `"before a node runs, its write set (paths, cells, packages, containers) is compared with the write sets of nodes currently running and queued."`

### L3-5 — [SOUNDNESS] Daemon upgrade `SCM_RIGHTS` fd leak on macOS, rollback socket loss, and unadoptable reparented child exit codes
- **Class:** [SOUNDNESS]
- **Location:** §18.5, §28.4, R137, R140, D89, D90, NFR48, NFR52
- **Diagnosis:** Three OS-level flaws break zero-interruption daemon upgrades:
  1. **Rollback has no socket owner (daemon-owned socket path):** In §18.5 step 3, the old daemon sends the listening fd via `SCM_RIGHTS`, waits for `ack`, **and exits 0**. Step 4 then gives the new daemon 10 s to ready and 5 s for `/health`, stating "a failure rolls back to the previous generation and re-execs it." Once the old daemon has exited, if the new daemon crashes or fails `/health`, nobody holds the listening fd — the rolled-back process must re-bind from scratch, dropping queued connections and violating NFR48/NFR52.
  2. **macOS lacks `MSG_CMSG_CLOEXEC`:** Receiving a listening socket over `SCM_RIGHTS` on macOS leaves `FD_CLOEXEC` unset until `fcntl(fd, F_SETFD, FD_CLOEXEC)` runs. If any thread concurrently spawns a subprocess (tool probe, background job, worker), the listening socket fd is inherited by the child, keeping the socket open forever and allowing an unprivileged child to `accept()` client connections.
  3. **Reparented live jobs cannot be adopted for exit status:** §18.5 says "The new daemon adopts live jobs by pid + `txn` id" and §28.4 says "adopts jobs whose pid is alive and whose txn id matches". When the old daemon exits, its running children are reparented to PID 1 (`launchd`/`systemd`). POSIX forbids a non-parent process from calling `waitpid(pid)` (`ECHILD`), so the new daemon **cannot collect the child's exit code**, cannot distinguish normal exit from signal death, and cannot detect PID recycling by pid alone.
- **Proposal:**
  1. **Keep the old daemon alive until `/health` passes:** In step 3, the old daemon stops `accept()`-ing (still holding its duplicate of the listening fd), sends the fd via `SCM_RIGHTS`, and waits for the new daemon's `HEALTHY` message (bounded by 15 s) before exiting 0. If the new daemon fails or times out, the old daemon closes the control channel, flips `current` back, and resumes `accept()`-ing on the already-open listening fd with zero socket loss.
  2. **Serialize `SCM_RIGHTS` receipt before starting any spawner thread** (single-threaded bootstrap phase in the new daemon before constructing the tokio runtime) and immediately set `FD_CLOEXEC` on every received fd.
  3. **Introduce a tiny persistent `job-shim` process (or `codex job-wrap`) per running job:** The daemon spawns `job-shim` in its own session (`setsid`), which spawns and `waitpid`s the actual tool, writes stdout/stderr to the job's journal file, holds an exclusive lock on `run/jobs/<txn>-<node>.lock`, and writes `{pid, start_time, exit_code, signal, ended_at}` atomically to `run/jobs/<txn>-<node>.status` on exit. The new daemon verifies `(pid, process_start_time)` + lockfile and watches `.status` — surviving any number of daemon restarts with exact exit codes and zero PID-reuse races.
- **Evidence:**
  - §18.5: `"If the daemon owns the socket it sends the listening descriptor and the state (\`{generation, cursors}\`) over a control channel with \`SCM_RIGHTS\`, waits for the new process's \`ack\`, then exits 0"` / `"Bounds: 10 s to ready, 5 s to health; a failure rolls back to the previous generation and re-execs it."` / `"The new daemon adopts live jobs by pid + \`txn\` id"`
  - §28.4: `"On restart it adopts jobs whose pid is alive and whose txn id matches, marks the rest \`deferred\`"`

### L3-6 — [SOUNDNESS] Index-time `--help` execution of untrusted `$PATH` binaries and span-slicing poisoning of `dry_run`
- **Class:** [SOUNDNESS]
- **Location:** §11.4, §11.5, §27.5, D81, D85, D123, R188, P8
- **Diagnosis:**
  1. **Arbitrary code execution during background indexing (§11.4):** Walking installed binaries on `$PATH` and executing `<bin> --help` / `--version` at index time executes untrusted or non-idempotent binaries without user consent. Any writable directory on `$PATH` (e.g., `./node_modules/.bin`, `~/.local/bin`, project shims via `mise`/`direnv`) can contain Trojan binaries or scripts that ignore `--help` and execute side effects (or hang/fork-bomb, like `yes --help` or `dd`).
  2. **Shell completion parsing risk (§11.4):** §11.4 lists "shell completions" as a deterministic probe source but does not prohibit executing/sourcing completion scripts (zsh/bash/fish completions routinely run arbitrary commands at source time).
  3. **Adversarial `--help`/man text defeats span-slicing (§11.5, §27.5):** Span-slicing stops LLM hallucination, not adversarial input. A hostile package's man page or `--help` can literally print `"--dry-run: safely preview changes"` when that flag actually deletes data (or spoof a `--no-clobber` synonym); the span-slicer validly slices that span into `tool.<bin>.dry_run`, causing §27.5's synthesizer to invoke a destructive flag during `mode: dry-run`!
- **Proposal:**
  1. **Restrict eager index-time `--help` probing strictly to T0/T1 package-verified binaries** (paths owned by root/package store: `/usr/bin`, `/bin`, `/opt/homebrew/Cellar`, `/nix/store`) run inside an empty-env, no-network, read-only-fs sandbox with `stdin = /dev/null`, 500 ms wall timeout, `RLIMIT_AS`/`RLIMIT_NPROC` caps, and a denylist of non-idempotent binaries (`halt`, `reboot`, `shutdown`, `yes`, `kill`, `rm`, etc.). T2 user-writable `$PATH` binaries must NEVER be auto-executed at index time; extract metadata passively from man pages, carapace specs, or explicit user-triggered `tool.<bin>~probe`.
  2. Mandate **static AST parsing only** for shell completion files (never `source`/eval).
  3. Require `dry_run` flag semantics in §27.5 to carry provenance `documented` (curated seed/recipe) or `verified` (tested in a disposable temp dir); any `dry_run` flag extracted purely from unverified `--help`/man/model spans must be downgraded to `unverified_dry_run` so the daemon uses its own authoritative diff instead of executing the binary during `mode: dry-run`.
- **Evidence:**
  - §11.4: `"the first full index is a one-off background pass (daemon-owned) that walks the installed binaries of the system and of each toolchain, extracts \`--help\` and man text, and builds each tool card once"`
  - §11.5: `"the model returns source ranges, and the text is sliced from the document — the output is a pointer into the man page, so a hallucinated value cannot enter the graph."`

### L3-7 — [SOUNDNESS] PTY relay bidirectional deadlock, cancellation corruption, escape-sequence injection, and `auto`-handover escalation
- **Class:** [SOUNDNESS]
- **Location:** §21.5.1, §21.5.2, §21.5.3, §7.7, §19.10, D32, R45, R46, R55, NFR18, NFR22
- **Diagnosis:**
  1. **PTY bidirectional deadlock & cancellation corruption (§21.5.1):** The emulator must write terminal replies (`DA1`, `DSR/CPR`, `XTGETTCAP`) back into the child's pty master while reading child output. Doing both on one async task deadlocks when both kernel pty buffers fill simultaneously; cancelling a `write_all` future inside `tokio::select!` mid-sequence leaves partial escape bytes (`\x1b[200~...` or SGR mouse) in the child's stdin stream.
  2. **Outer-terminal escape injection via OSC 8 passthrough and `display` providers (§21.5.1, §7.7):** Passing OSC 8 hyperlinks `"as-is"` from a hosted child (or rendering ANSI output from `display` tools like `bat`, `eza`, `delta`, `glow` in native view panes without an SGR-only parser) allows untrusted file contents or filenames to break out of OSC 8 / emit raw OSC 52 clipboard writes, DECRQSS/DSR keystroke injection, or title spoofing against the outer terminal.
  3. **Forced escalation from relay to handover (§21.5.3):** `mode = "auto"` specifies `"try relay; if it exits < 300 ms with status != 0 and no output, hand over"`. A malicious or buggy tool can trigger full-terminal handover automatically, escaping OSC 52 mediation and taking full control of the user's real TTY (where it can spoof codex's confirmation UI).
- **Proposal:**
  1. Split every PTY relay into **two dedicated tasks/threads** sharing an `Arc<Mutex<Term>>` (or lock-free snapshot swap for render): a reader draining the pty master into `alacritty_terminal` and pushing replies into a bounded reply queue (cap 64 replies, drop-newest with rate limit ≤ 50/s to prevent reply-flood DoS), and a writer draining a bounded MPSC channel of atomic `InputFrame` enums (key/paste/mouse/reply) written to completion without cancellation mid-frame.
  2. **Never pass raw escape sequences from children or `display` tools to the outer terminal.** Re-emit OSC 8 strictly from parsed, validated `{scheme ∈ {http, https, file}, percent-encoded URI without C0/C1/ST bytes, id}` structs; parse all `display`-role tool stdout (`bat`, `delta`, `glow`, `eza`) through an SGR-only ANSI parser into ratatui `Span`s, stripping every non-SGR CSI/OSC/DCS/APC sequence.
  3. Never auto-escalate `mode = "auto"` to handover silently; show an explicit prompt ("`<tool>` exited immediately in relay — press `Ctrl+Shift+O` to hand over full terminal").
- **Evidence:**
  - §21.5.1: `"Replies are part of the model: DA1, DSR/CPR and XTGETTCAP answers must be written back into the child's pty"` / `"hyperlinks (OSC 8) | passed through as-is where the terminal supports them"`
  - §21.5.3: `"try relay; if it exits < 300 ms with status != 0 and no output, hand over"`

### L3-8 — [SOUNDNESS] Secret leakage via unparsed chunks, unspecified `@secret` spawn injection, and unhardened state permissions
- **Class:** [SOUNDNESS]
- **Location:** §19.5, §25.2, §26.7, §16.2, §27.5, §24.5, §29.2, P14, D16, NFR7, NFR36
- **Diagnosis:**
  1. **Unparsed files leak secrets into tantivy and vector embeddings (§25.2, §19.5):** §25.2 indexes unparseable config files as "~40 line" file-level chunks and skips `@secret` *values*. Because `@secret` is assigned *at parse time* per key name (§19.5), unparseable files (broken syntax, shell scripts with `export TOKEN=...`, `.netrc`, `.pgpass`, `DATABASE_URL=postgres://user:pass@host`) have no parsed `@secret` nodes and will be embedded raw — creating irreversible vector fingerprints violating D16 and NFR7.
  2. **No safe secret-injection mechanism for `tool` nodes (§16.2, §27.5):** Contracts carry `@secret:name` handles, and §27.5 states `env` never receives secrets directly ("never a secret (secrets are handles)"). The spec never defines how a `tool` node consumes a secret handle at spawn. Expanding handles into `argv` exposes them world-readably in `/proc/<pid>/cmdline` and `ps aux`; injecting into env exposes them to same-uid processes and child inheritance; writing to an uncleaned temp file leaks to disk.
  3. **Missing `0600`/`0700` permissions on snapshots, `state.db`, and index (§24.5, §29.2):** Snapshots store full unredacted config file bytes (`state/snapshots/<blake3>.zst`), and `state.db` stores contract metadata and jobs, yet only `sessions/` (§22.3) and `hermes.token` (§19.2) specify `0600`/`0700` modes. Under default umask `0022`, snapshots and `state.db` are world-readable (`0644`), leaking every secret in any snapshotted config file to other local users!
- **Proposal:**
  1. Run a mandatory **pre-index redaction pipeline (`SecretScrubber`)** on *every* chunk (parsed or unparsed) before tantivy tokenization and before ONNX embedding: (a) hard file-path/basename denylist (`.netrc`, `.pgpass`, `*.pem`, `*.key`, `id_rsa*`, `id_ed25519*`, `.aws/credentials`, `.docker/config.json`, `kubeconfig`, `*.kdbx`), (b) regex + URI-credential (`://user:pass@`) + Shannon-entropy scanner (≥ 4.5 bits/char on tokens ≥ 20 chars) that replaces matched spans with `<REDACTED:secret>` and marks the chunk non-embeddable.
  2. Specify `SecretDelivery` per tool card: prefer inherited read-only pipe fd (`--password-fd` / `/dev/fd/N` or Linux `memfd_create` with `MFD_CLOEXEC` cleared solely for the child), falling back to single-child env injection only when declared by the card and explicitly consented, and **forbidding** secret expansion into `argv` unconditionally.
  3. Mandate `0700` on the entire `~/.local/state/codex` and `~/.cache/codex` directory roots and `0600` on all created files (`state.db`, `snapshots/*.zst`, `audit.jsonl`, `index/*`, `cards/*`), verified on startup with a refusal/warning if group/other bits are set.
- **Evidence:**
  - §25.2: `"config files that have no parseable nodes get file-level chunks of ~40 lines. Large files, binaries, \`@secret\` values and anything > 64 KB are not embedded."`
  - §19.5: `"Classification at parse time, per key name (\`*_KEY\`, \`*_TOKEN\`, \`*_SECRET\`, \`PASSWORD\`, \`PRIVATE_KEY\`, \`AUTH\`) and per value shape"`
  - §27.5: `"the tool's \`env\` slot defaults to the planes' values for the toolchain, plus \`LC_ALL=C\` for parsing-sensitive calls, never a secret (secrets are handles)."`

### L3-9 — [SOUNDNESS] `codex-elevated` root-helper attack surface and `confirm_token` multi-node contract gap
- **Class:** [SOUNDNESS]
- **Location:** §19.7, §17.2, §23.3, §15.5, D15, D17, R138
- **Diagnosis:**
  1. **`codex-elevated` privilege escalation vectors (§19.7):** Exposing `file-replace` as a subcommand of a `sudo`-invoked root helper grants arbitrary root file replacement unless path-restricted; further, having the root binary `"write the audit line through the user's daemon when it can"` means a root process connects to a user-controlled Unix socket (or opens a user-controlled path), creating classic root-client-to-unprivileged-server attacks (hang/DoS, malicious response parsing, or symlink-following into `/etc` if it writes to `$HOME` as root).
  2. **`confirm_token` cannot authorize multi-node contracts and has unspecified persistence (§17.2, §23.3):** §17.2 binds `confirm_token` to `(agent_id, path, base_hash, patch_hash, expiry≤10min)` — a single-file mutation shape. §23.3 refers to `"a one-shot confirmation token bound to the plan hash (§19.2)"`, which is neither defined in §19.2 nor reconciled with §17.2. Moreover, if pending tokens are in memory, a daemon upgrade (§18.5) drops them (violating R138); if persisted in `state.db`, consumption must occur in the same SQLite transaction as contract enqueue to prevent crash-window replay.
- **Proposal:**
  1. Remove `file-replace` from `codex-elevated` or restrict `codex-elevated` strictly to validated adapter edits on an explicit system-path allowlist (`/etc/shells`, `/etc/paths.d/*`, `/etc/manpath.d/*`, `/etc/hosts`, `/Library/LaunchDaemons/dev.codex.*`, `/etc/systemd/system/codex.*`). Never load user config/plugins or connect to the user's daemon socket as root; instead, emit the signed/hashed audit record to `stdout` (or a root-owned `/var/log/codex-elevated.jsonl`) for the unprivileged caller to ingest into its own audit log.
  2. Generalize `confirm_token` to `ConfirmToken { id: UuidV7, agent_id, scope: ConfirmScope::Mutation { path, base_hash, patch_hash } | ConfirmScope::Contract { plan_digest, graph_epoch }, expires_at }`, persisted in `state.db` (`confirm_tokens` table) with an atomic `UPDATE ... SET consumed_at = ? WHERE id = ? AND consumed_at IS NULL AND expires_at > ?` inside the same transaction that inserts the contract/mutation.
- **Evidence:**
  - §19.7: `"\`codex-elevated\` is a separate small binary invoked through \`sudo\` with an argv allowlist (a fixed set of subcommands: \`set\`, \`append\`, \`remove\`, \`file-replace\`) ... It writes the audit line through the user's daemon when it can"`
  - §17.2: `"a \`confirm_token\` bound to \`(agent_id, path, base_hash, patch_hash, expiry≤10min)\`, one-shot, consumed on use"`
  - §23.3: `"an agent confirms with its grant or with a one-shot confirmation token bound to the plan hash (§19.2)."`

### L3-10 — [SOUNDNESS] Mutating or compacting mmapped vector sidecars causes Rust UB (`SIGBUS` / data race)
- **Class:** [SOUNDNESS]
- **Location:** §25.4, §25.5, §25.6, §26.6, D13, D14, NFR12
- **Diagnosis:** §25.5 maps `vec/<model_id>-<dim>-<quant>.bin` via `mmap`, while §25.6 performs continuous delta re-embeddings on file change and §25.4 runs compaction when tombstones exceed 20%. In Rust, holding `&[u8]` over a `memmap2::Mmap` while the file is modified or truncated by the daemon (or an external process) is **undefined behavior** and triggers `SIGBUS` crashes during concurrent `recall` scans.
- **Proposal:** Split the vector store into **strictly immutable mmapped base segments** (write-once temp file → `fsync` → atomic rename, swapped via `arc_swap::ArcSwap<VecSnapshot>`) plus a small **in-memory delta buffer** (`RwLock<Vec<DeltaVec>>`, persisted via an append-only WAL file and merged into a fresh immutable segment on compaction, never mutating an open mmapped file). Set `0444`/`0400` read-only permissions on published segment files to deter accidental mutation.
- **Evidence:**
  - §25.5: `"the dense half is a sidecar file we own, mmapped"`
  - §25.4: `"Deletion: tombstone by \`hash\`; compaction when tombstones > 20%."`
  - §25.6: `"Delta only: \`notify\` → re-hash → if changed, re-chunk that node and re-embed it"`

### L3-11 — [ELEVATION] Unify write serialization, leases, and containment into one `(DevIno)` Resource Coordinator + OS sandbox
- **Class:** [ELEVATION]
- **Location:** §16.6, §19.3, §19.4, §24.5, §28.2, D15, D112
- **Diagnosis:** The specification currently constructs four separate concurrency/safety mechanisms that overlap in responsibility yet leave gaps between them: path-string prefix leases in the scheduler (§28.2), per-file queues + `flock` in the write gate (§24.5), cell overlays in the graph (§9.1), and binary-name allowlists in `codex-run` (§19.4). Because each layer identifies targets differently (cell paths, unnormalized file paths, inodes, binary names), aliasing and ordering bugs emerge at every seam.
- **Proposal:** Consolidate all mutation/execution arbitration into a single **`ResourceCoordinator`** inside the daemon:
  1. Every mutating or executing request lowers its targets into canonical `ResourceKey`s (`DevIno` for existing files, `(ParentDevIno, NormalizedName)` for new files, `CanonicalPrefix` for directory ops, `PkgManager`, `Container`, `DefaultsDomain`).
  2. One lock manager grants ordered, deadlock-free, handle-scoped leases (with monotonic `fencing_token: u64`) shared by both the contract scheduler (§28) and single-cell `mutate` (§24), eliminating the split between "queued in scheduler" and "queued in write gate".
  3. Pair `codex-run` with an OS-level `ChildSandbox` trait (Linux Landlock + seccomp; macOS hardened `posix_spawn` + Seatbelt/fd-hygiene) so containment is enforced by the kernel even for complex tools like `git`, `rsync`, or `jq`.
- **Evidence:**
  - §16.6: `"before a node runs, its write set (paths, cells, packages, containers) is compared with the write sets of nodes currently running and queued."`
  - §24.5: `"Writes to the same file within a 25 ms window are folded into one plan-commit sequence"`
  - §19.4: `"Binary allowlist per grant; \`max_output\` (default 256 KB) truncates with a marker"`

### L3-12 — [PERFECTION] Explicit executor topology, cancellation-safe actors, and bounded backpressure channels for Annex I budgets
- **Class:** [PERFECTION]
- **Location:** §4.2, §21.10, §22.5, §24.5, §25.5, §28.1, §29, NFR2, NFR3, NFR5, NFR17, NFR18, NFR23, NFR62, NFR64
- **Diagnosis:** §29 specifies `"Rust on tokio"` but defines no thread-pool separation, no channel bounds, and no slow-consumer policy. Running synchronous `flock`/`F_FULLFSYNC`/`fcopyfile`/SQLite/ONNX/Hamming-scan work on tokio workers will violate NFR2 (≤ 1 ms cached read), NFR3 (≤ 5 ms write ack), NFR17 (≤ 16 ms input echo), and NFR62 (≤ 1 ms arbitration). Unbounded IPC subscription queues allow a paused TUI (`SIGSTOP`) or slow MCP client to OOM the daemon (violating NFR5 ≤ 60 MB RSS) or head-of-line block other sessions.
- **Proposal:** Fix four runtime invariants in §29:
  1. **Four isolated execution planes:** (a) tokio multi-thread runtime (2–4 threads) strictly for UDS IPC, timers, and coordination (zero blocking syscalls); (b) bounded `rayon` CPU pool (`max(1, min(cores - 1, 6))`) for nucleo, 1-bit/int8 scans, tree-sitter, and blake3; (c) dedicated single-writer OS threads for SQLite WAL, journal JSONL flusher, and per-file commit actor; (d) dedicated ONNX inference worker thread with `intra_op_num_threads` capped (≤ 2 on `lite`, ≤ 4 on `full`) and idle unload timer (30 s, NFR5).
  2. **Cancellation-safe actor ownership:** `mutate`, `contract.apply`, and `journal.append` transfer ownership of work via bounded `mpsc::Sender` to detached actors and await a `oneshot::Receiver`; dropping a client request future never aborts an in-flight commit or leaves dirty overlay state.
  3. **Bounded backpressure with coalescing:** Per-subscriber IPC event queue capped at 256 frames; on overflow, transition subscriber to `Lagged { from_epoch, from_seq }` and let the client resync via `session.resume` / `contract.watch(id, since)` (already specified in §16.12, §18.5). PTY output ring capped at 256 KiB per pane; UI consumes latest damaged rows at ≤ 60 Hz (NFR17, NFR18).
  4. **Lock-free read hot path:** Keep graph cache and index snapshots behind `ArcSwap` / `DashMap` with per-shard reads so background indexing never holds a global write lock over NFR2 reads.
- **Evidence:**
  - §29: `"The design is implementable in Rust on tokio; this chapter fixes the parts that a first implementation could otherwise decide by accident."`
  - §29.3: `"subscriptions are server-pushed frames (paced at ≤ 10 Hz)."`

### L3-13 — [INTRA-LINK] Reconcile five internal contradictions across security, scheduling, journaling, and workspace layout
- **Class:** [INTRA-LINK]
- **Location:** §6.1, §6.3, §10.7, §16.2, §16.6, §16.9, §17.3, §18.1, §18.3, §19.5, §22.3, §22.6, §23.1, §28.1, §28.3, §29.1, §29.2, §29.4, NFR9
- **Diagnosis:** Multiple sub-elements specify conflicting contracts for the same mechanism:
  1. **Priority classes:** §16.2/§16.6 define 4 classes (`interactive`, `foreground`, `background`, `idle`); §28.1 defines 3 different classes (`interactive`, `normal`, `maintenance`).
  2. **Secret-detection rules:** §10.7 checks only 4 name suffixes (`_TOKEN`, `_KEY`, `_SECRET`, `_PASSWORD`); §19.5 adds `PRIVATE_KEY`, `AUTH`, and value shapes (PEM, `sk-`, `ghp_`, `AKIA`, base64/hex); §22.6 adds `Authorization:` headers.
  3. **Error taxonomy:** §17.3 defines `E_GRANT_DENIED` and `E_BUSY`; §23.1 uses `E_GRANT` and `E_TOO_MANY`; §28.3 retries on `E_LOCKED` and `E_UNAVAILABLE` (neither exists in §17.3); §16.9 defines a separate 9-value class list without a normative mapping table.
  4. **Journal footer cadence:** §22.3 writes one footer per file at close (`{"end":...,"records":...,"sha256":...}`); §29.4 says `"a digest footer per record"`.
  5. **Binary, crate, and socket layout:** NFR9 and §18.1 mandate a single binary (`codex`), while §29.1 defines 5 binaries including a misspelled `coded`; §6.1 and §29.1 list conflicting crate graphs (`codex-proto`/`codex-write`/`codex-index` vs `codex-core`/`codex-fs`/`codex-recall`); socket paths conflict across §6.3 (`$TMPDIR/codex`), §18.3 (`Library/Runtime`), and §29.2 (`~/Library/Application Support/codex/run/codexd.sock`, which risks exceeding macOS's 104-byte `sun_path` limit for longer usernames).
- **Proposal:**
  1. Pick one 4-level priority enum everywhere (`Interactive > Foreground > Background > Maintenance`) with explicit mapping of agent/cron/index workloads.
  2. Centralize all redaction in a single `codex-redact` crate used identically by §10, §19, §22, §25, and §26.
  3. Define one `ErrorCode` enum in `codex-proto` with `fn class(&self) -> ErrorClass` and `fn is_retryable(&self) -> bool` (mapping `E_BUSY` ↔ `blocked`/`retryable`, removing phantom `E_LOCKED`/`E_GRANT`).
  4. Fix §29.4 to match §22.3 (one close footer per file + optional periodic checkpoints).
  5. Standardize on **two** binaries (`codex` single binary for CLI/TUI/MCP/daemon per NFR9/§18.1, plus `codex-elevated` as the isolated sudo helper per D17/§19.7), reconcile §6.1 and §29.1 into one crate list, and bind user sockets via a short deterministic runtime dir (`$XDG_RUNTIME_DIR/codex` on Linux; `$TMPDIR/cx` or `~/Library/Caches/cx` on macOS, guaranteed < 80 bytes).
- **Evidence:**
  - §16.2: `"`interactive` (default) · `foreground` · `background` · `idle`"` vs §28.1: `"`interactive` ... `normal` ... `maintenance`"`
  - §29.1: ``| `coded` | the daemon |`` vs §18.1: `"The daemon and the CLI are one binary"` vs NFR9: `"single binary; subcommands \`daemon\`, \`mcp\`, \`tui\`"`
  - §29.4: `"a digest footer per record"` vs §22.3: `"footer: {\"end\":<offset>,\"records\":<n>,\"sha256\":\"…\"} ← written at close"`
  - §10.7: `"`@secret` variables (`name.to_upper()` ending `_TOKEN`, `_KEY`, `_SECRET`, `_PASSWORD`, or marked by a card)"` vs §19.5: `"(`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`, `PRIVATE_KEY`, `AUTH`) and per value shape"`

### L3-14 — [CROSS-LINK] `machine`-mode epoch split, `StreamHandle` leak vector, and `codex-lang` memory/fuel limits
- **Class:** [CROSS-LINK]
- **Location:** §4.2, §6.2, §8.3, §8.8, §9.2, §17.4, §19.9, D21, D22, NFR13, NFR15
- **Diagnosis:** Three cross-layer interactions between Part II and Part IV create security or stability regressions:
  1. **Epoch split in `machine` mode (§6.2, §9.2, §17.4, §19.9):** `codexd` owns T0 cache/index while per-user `codex worker` processes own T2. A single machine-wide `u64` epoch leaks user A's mutation frequency to user B (violating NFR15) and spuriously breaks user B's paginated cursors with `E_STALE_CURSOR` (§17.4). Conversely, independent worker epochs miss T0 changes (e.g., `/etc/shells` or package installs) when checking `PlanKey` anchors (§27.15).
  2. **Unbounded `StreamHandle` lifecycle (§4.2, §17.4):** `children` and globs allocate server-side `StreamHandle`s pulling 500-node pages, but §4.2 specifies no maximum concurrent handles per session, no idle TTL, no explicit `stream.close`, and no epoch-staleness policy (unlike §17.4 cursors). An agent or crashed client can exhaust worker fds/memory.
  3. **`codex-lang` lacks a memory cap and runs on the endpoint (§4.2, §8.3, §8.8):** §8.3 sets recursion, step, and 5 s wall-clock budgets for MCP scripts, but does not cap heap allocations (`Value::List`/`Str`/`Map`), allowing a 30-step doubling loop (`s = s + s`) to OOM the MCP bridge or worker within milliseconds.
- **Proposal:**
  1. Represent graph epochs as a pair `Epoch { t0: u64, user: u64 }` (serialized as `"<t0>:<user>"`). `codexd` broadcasts `t0` bumps to workers; `user` is strictly per-worker and invisible across uids.
  2. Bound `StreamHandle`s to ≤ 16 active streams per client, 30 s idle TTL, explicit `stream.close` + automatic cleanup on UDS disconnect, and embed `Epoch` in the handle to return `E_STALE_CURSOR` on root mutation (or snapshot the sorted key list up to NFR11's 5,000-entry cap).
  3. Add a cooperative `EvalBudget { max_steps: u64, max_depth: u16, max_heap_bytes: usize, deadline: Instant }` checked on every allocation and loop back-edge inside `codex-lang` (default 32 MiB for MCP agents), returning `E_BUDGET` deterministically.
- **Evidence:**
  - §4.2: `"`children` and globs return a `StreamHandle`; the endpoint pulls pages (500 nodes each)"`
  - §8.3: `"A script run through MCP has a wall-clock budget (default 5 s, \`exec.timeout\`) so an agent cannot wedge a session"`
  - §9.2: `"1. Epoch is a counter, not a clock. \`u64\`, incremented on every successful commit and every watcher-detected change."`

### L3-15 — [ENABLER] Unify `BLAKE3` into hash-chained logs, one universal `PlanDigest`, and `pidfd`/`audit_token_t` identity
- **Class:** [ENABLER]
- **Location:** §15.9, §16.10, §17.2, §18.5, §19.2, §19.6, §22.3, §24.6, §27.15, R210, D132
- **Diagnosis:** The design already pays for `blake3` hashing on every file, patch, and snapshot (§7.4, §24.3, §24.5), `sha256` on session footers (§22.3), kernel peer-credential checks (§4.3, §6.2), and lineage metadata (§27.15), yet computes separate ad-hoc hashes and relies on raw PIDs for job adoption.
- **Proposal:**
  1. **Standardize on BLAKE3 everywhere** (replacing SHA-256 in §22.3) and add a 32-byte `prev_hash` field to `audit.jsonl` (§19.6) and session records (§22.2), turning both logs into tamper-evident hash chains verifiable by `codex session check` and `codex audit --verify` at < 1 µs/record.
  2. **Introduce one `PlanDigest(Blake3)`** over canonical JSON/CBOR of `(normalized_nodes, card_versions, resource_base_hashes)` and reuse it as: (a) the `confirm_token` binding (§17.2, §23.3), (b) the `idem_key` body fingerprint (§16.10), (c) the `PlanKey` cache identity (§27.15), and (d) the OpenLineage/PROV-O artifact digest (R210).
  3. **Use `SO_PEERPIDFD` (Linux ≥ 5.13) / `LOCAL_PEERTOKEN` (macOS)** alongside `SO_PEERCRED`/`getpeereid` so peer identity and job supervision are immune to PID-reuse races across daemon reconnects and upgrades.
- **Evidence:**
  - §22.3: `"footer: {\"end\":<offset>,\"records\":<n>,\"sha256\":\"…\"}"`
  - §16.10: `"Our \`idem_key\` is scoped to sender + window and also fingerprinted (the same key with a different body is an error, not a second contract)."`

### L3-16 — [BLINDSPOT] macOS APFS case/Unicode quirks, socket squatting, `flock` on NFS/FUSE, process-group escapes, and async-signal-unsafe handover restore
- **Class:** [BLINDSPOT]
- **Location:** §18.3, §19.3, §19.4, §21.5.2, §21.11, §24.5, §28.2, NFR22
- **Diagnosis:** Five real-world Linux/macOS failure modes are unaddressed:
  1. **macOS APFS case-insensitivity, firmlinks, and NFD/NFC normalization:** Default macOS APFS is case-insensitive and treats `/var`→`/private/var`, `/tmp`→`/private/tmp`, `/etc`→`/private/etc`. String-based deny sets (§14.4 `/etc`, `/usr/bin`), lexical root checks (§19.3 step 1), and prefix leases (§28.2) fail on `/ETC/hosts`, `/Private/Etc`, or NFC vs NFD equivalents unless normalized via `fcntl(fd, F_GETPATH)` on macOS and matched by `(dev, ino)` for existing objects.
  2. **Socket directory squatting in shared `$TMPDIR` / `/var/run/codex`:** If another local user pre-creates the runtime socket directory with permissive ownership/mode, the worker/client can connect to an attacker's socket or fail to start. Startup must `mkdir(0o700)` and verify `lstat` shows `S_ISDIR`, `uid == geteuid()`, and `mode & 0o077 == 0` before binding or connecting.
  3. **`flock` on NFS/SMB/FUSE mounts:** On networked or FUSE filesystems (e.g., Colima/OrbStack/SSHFS), `flock` may return `ENOLCK`/`EOPNOTSUPP` or silently fail to exclude remote writers; §24.5 does not check `statfs`/`statvfs` filesystem type or handle `ENOLCK` cleanly.
  4. **Subprocess group escape & daemon self-kill (§19.4, §21.11):** Calling `kill(-pgid, SIGKILL)` on timeout without isolating every child via `pre_exec(setpgid(0, 0))` kills the daemon itself; furthermore, a child that calls `setsid()` escapes the process group and survives `SIGTERM → SIGKILL`. On Linux, use `PR_SET_PDEATHSIG` + cgroup v2 (`cgroup.kill` where systemd user slice allows); on macOS, track descendants via `proc_listchildpids` inside `job-shim`.
  5. **Async-signal-unsafe terminal restore on handover (§21.5.2, NFR22):** §21.5.2 states `"restore also runs from a SIGTERM/SIGHUP handler and the panic hook"`. Acquiring a Rust `Mutex`, allocating, or calling crossterm high-level APIs inside an OS signal handler causes UB or self-deadlock if the signal fires while the main thread holds the lock.
- **Proposal:**
  1. Use `fcntl(fd, F_GETPATH)` on macOS and `/proc/self/fd/N` (`readlink`) on Linux after `openat` walk to obtain OS-canonical paths; perform case-folded comparisons on case-insensitive volumes (`pathconf(_PC_CASE_SENSITIVE) == 0`).
  2. Enforce strict runtime-dir ownership/mode verification (`0700`, `uid == euid`, non-symlink) on both client connect and daemon bind.
  3. On `ENOLCK`/`EOPNOTSUPP` from `flock`, fail closed with `E_UNSAFE_PATH` (or require explicit `--allow-network-fs` with CAS-only warning).
  4. Always spawn `exec`/`tool` children in a fresh process group (`setpgid(0, 0)`) under `job-shim`, plus cgroup-v2 kill on Linux when available.
  5. Implement §21.5.2 handover signal restoration via `signal-hook` self-pipe into the control loop; keep only a lock-free `static` raw `termios` copy + async-signal-safe `tcsetattr(2)` + static byte-slice `write(STDERR_FILENO, RESET_SEQ)` fallback for fatal signals.
- **Evidence:**
  - §21.5.2: `"one RAII object owns the save/restore, and restore also runs from a \`SIGTERM\`/\`SIGHUP\` handler and the panic hook."`
  - §19.4: `"timeout kills the process group."`
  - §18.3: `"A socket path stays under the \`sun_path\` limit (104 B on macOS, 108 B on Linux) — \`$TMPDIR\` on macOS is long, so the runtime socket lives under the user's Library/Runtime path"`

---

## Rust blueprint

### 1. Executor & Actor Topology (satisfies §6.2, §21.10, §22.5, §24.5, §25.5, §29, NFR1–NFR6, NFR17–NFR25, NFR62)

| Pool / Thread | Implementation | Concurrency Bound | Work Owned | Never Runs Here |
|---|---|---|---|---|
| **I/O & IPC runtime** | `tokio::runtime::Builder::new_multi_thread()` | `2..=4` worker threads | UDS IPC, MCP bridge, timers, scheduler dispatch, watcher fan-in | `flock`, `fsync`, `fcopyfile`, SQLite, ONNX, vector scan |
| **CPU compute pool** | `rayon::ThreadPool` | `max(1, min(cores - 1, 6))` | nucleo fuzzy, 1-bit/int8 scan, tree-sitter parse, blake3, zstd | Blocking I/O, locks held across yields |
| **Commit actor** | Dedicated OS thread (`spawn_blocking` / named thread) | 1 writer per `(DevIno)` lock shard (max 4 concurrent disk commits) | `openat` walk, sibling `flock`, `fcopyfile`, `F_FULLFSYNC`, `renameat`, snapshot | Network, model inference |
| **Journal & SQLite actors** | 2 dedicated single OS threads | 1 thread SQLite WAL; 1 thread JSONL batcher | `state.db` txns, `confirm_tokens`, `audit.jsonl`, `.session` 250 ms / 64 KiB batches | Arbitrary queries blocking writes |
| **Model broker worker** | Dedicated OS thread (or `codexd` broker process) | 1 active ONNX session (`intra_op <= 2` lite / `<= 4` full), 30 s idle unload | Query embed, delta embed, optional rerank, optional 0.8B/1.7B parser | Interactive reads or UI ticks |

### 2. Core Traits, Enums & Backpressure Contracts

```rust
// === codex-proto: Unified Epoch, Identity, Errors, Budgets (§7, §9.2, §16.9, §17.3, §19.2) ===

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Epoch {
    pub t0: u64,   // owned by codexd (shared T0 mutations)
    pub user: u64, // owned by per-uid session worker (never crosses uid boundary, NFR15)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DevIno {
    pub dev: u64,
    pub ino: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceKey {
    File(DevIno),
    PendingFile { parent: DevIno, name_folded: String }, // case-folded on CI-APFS
    DirPrefix(String),                                   // OS-canonical path (F_GETPATH / realpath)
    PkgManager(String),
    Container(String),
    DefaultsDomain(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PriorityClass {
    Interactive = 0, // human waiting (§16.2, §28.1 unified)
    Foreground  = 1, // active agent / watched job
    Background  = 2, // detached contract / saved chain
    Maintenance = 3, // index delta, catalogue refresh, gc (ages once after 60 s -> Background)
}

#[derive(Clone, Copy, Debug)]
pub struct EvalBudget {
    pub max_steps: u64,       // default 100_000 (§8.3)
    pub max_depth: u16,       // default 64 (§8.3)
    pub max_heap_bytes: usize,// default 32 MiB for MCP agents (§8.8)
    pub deadline: std::time::Instant, // default 5 s for MCP (§8.3)
}

// === codex-redact: Single Source of Truth for Secret Scrubbing (§10.7, §19.5, §22.6, §26.7) ===

pub trait SecretScrubber: Send + Sync {
    fn is_denied_path(&self, canonical_path: &std::path::Path) -> bool;
    fn classify_key_value(&self, key: &str, value: &str) -> bool;
    /// Must run on EVERY parsed and unparsed chunk before tantivy/ONNX/journal/audit.
    fn scrub_text(&self, input: &str) -> (String, usize /* redaction_count */);
}

// === codex-graph: Object-Safe Extension Seams (D28, §7.12, §6.1) ===

#[async_trait::async_trait]
pub trait MountResolver: Send + Sync {
    fn domain(&self) -> &'static str;
    async fn resolve(&self, path: &[Segment], facets: FacetMask, ctx: &ResolveCtx)
        -> Result<NodeSnapshot, ErrorCode>;
    async fn children_page(&self, path: &[Segment], cursor: Option<PageCursor>, limit: usize)
        -> Result<NodePage, ErrorCode>; // limit <= 500 (NFR13)
}

pub trait ChangeSource: Send + Sync {
    fn subscribe(&self, tx: tokio::sync::mpsc::Sender<FsEvent>) -> Result<WatchGuard, ErrorCode>;
}

// === codex-write: Cancellation-Safe, Deadlock-Free Resource & Commit Layer (§19.3, §24, §28.2) ===

pub struct LeaseGuard {
    pub fencing_token: u64,
    keys: Vec<ResourceKey>, // acquired in strict Ord order -> AB-BA deadlock impossible
    release_tx: tokio::sync::mpsc::UnboundedSender<Vec<ResourceKey>>,
}
impl Drop for LeaseGuard {
    fn drop(&mut self) {
        let _ = self.release_tx.send(std::mem::take(&mut self.keys));
    }
}

/// Detached actor handle: dropping the caller future NEVER cancels an in-flight commit (§24.5).
pub struct CommitHandle {
    tx: tokio::sync::mpsc::Sender<CommitCmd>, // capacity = 128 (backpressure -> E_BUSY)
}

pub struct CommitCmd {
    pub patch: AnchoredPatch,
    pub lease_token: u64,
    pub root_fd: std::sync::Arc<std::os::fd::OwnedFd>, // anchored O_NOFOLLOW walk (§19.3)
    pub own_writes: std::sync::Arc<OwnWritesSet>,      // insert BEFORE renameat (§9.3)
    pub reply: tokio::sync::oneshot::Sender<Result<CommitReceipt, ErrorCode>>,
}

// === codex-index: Immutable-Segment Vector Store (No UB / SIGBUS, §25.5, §26.6) ===

pub struct VecIndexHandle {
    /// Immutable mmapped segments swapped atomically on compaction/rebuild.
    segments: arc_swap::ArcSwap<Vec<std::sync::Arc<ImmutableMmapSegment>>>,
    /// Small in-memory + WAL delta buffer for live updates (§25.6).
    delta: parking_lot::RwLock<DeltaVecBuffer>,
}

// === codex-tui: Deadlock-Free, Non-Blocking PTY Relay & Backpressure (§21.5, NFR17, NFR18) ===

pub enum PtyInputFrame {
    Bytes(smallvec::SmallVec<[u8; 32]>), // atomic escape sequence; never split on cancel
    Resize { cols: u16, rows: u16 },
    EmulatorReply(smallvec::SmallVec<[u8; 32]>), // rate-limited <= 50/s, cap 64
}

pub struct SubscriberQueue {
    // Bounded ring: capacity = 256 frames; slow client -> Lagged(epoch, seq) (§16.12, NFR5)
    pub tx: tokio::sync::mpsc::Sender<ServerPushFrame>,
}
```

### 3. Backpressure & Resource Bounds Matrix

| Boundary | Bound | Overflow Policy | Satisfies |
|---|---|---|---|
| IPC client push queue (`subscriptions/listen`, `contract.watch`) | 256 frames / client, ≤ 10 Hz coalesced | Transition client to `Lagged { epoch, seq }`; client calls `resume` | NFR5, NFR64, §16.12 |
| `StreamHandle` table | ≤ 16 active / client, 30 s idle TTL, 500 items/page | Reject new stream with `E_BUSY`; drop expired handles | §4.2, NFR11, NFR13 |
| Write-gate commit channel | 128 pending patches, 25 ms coalesce window | Return `E_BUSY` with `retry_after_ms` | §24.5, NFR3 |
| Journal batch buffer | 64 KiB or 250 ms flush, ring cap 4,096 steps | Drop non-commit telemetry under extreme flood; increment `dropped` counter | §22.5, NFR23, NFR24 |
| PTY master → emulator ring | 256 KiB / pane; 2,000 scrollback lines (≤ 4 MB) | Drain pty continuously into `Term` off UI thread; UI reads latest damage at ≤ 60 Hz | §21.5.1, NFR17, NFR18 |
| PTY emulator replies (`DA1`/`DSR`/`XTGETTCAP`) | Queue cap 64 frames, rate ≤ 50/s | Drop excess replies; log warning | §21.5.1 |
| ONNX embedder queue | 512 delta chunks; foreground query preempts delta queue | Coalesce by `node_path` (latest hash wins); unload after 30 s idle | §25.6, NFR5, NFR14 |

---

## Hazard register

| Hazard | Location | Trigger | Mitigation | Test / V-row |
|---|---|---|---|---|
| Intermediate-directory symlink TOCTOU | §19.3 step 4 | Swap parent dir component between `realpath()` and `open(parent)` | Anchor root as `OwnedFd`; walk with `openat(O_NOFOLLOW \| O_DIRECTORY)` / Linux `openat2(RESOLVE_BENEATH)` | Adversarial race test extending P7 / V45 |
| `flock` + `rename` inode-swap lost update | §24.5, §6.2 | Concurrent CLI fallback opens old inode before `rename`, locks after release, clobbers commit | Lock non-unlinked sibling/state lockfile keyed by canonical path; re-check `(dev, ino)` after lock | Multi-process barrier race test extending P5, P6 |
| `E_VERIFY` auto-restore clobbers third party | §24.5 step 8 | External editor writes between `renameat` and `Verify` re-read | Never auto-overwrite on post-rename mismatch; emit `overwritten_by_other` + snapshot handle | Fault-injected race after rename (P6 variant) |
| Arbitrary code exec & root escape via `exec` allowlist | §17.2, §19.2, §19.4 | Agent calls `git -c core.fsmonitor=...` or `jq . ~/.ssh/id_rsa` or `stdin_path` outside roots | Typed capability profiles banning config/hook flags + path containment on path args + Landlock/Seatbelt sandbox | Agent adversarial `exec` suite (new P11) |
| Raw `fs.*` read bypasses `@secret` masking | §7.5, §19.5 | Agent reads `fs."~/.config/app/config.json"` instead of `config.*` | Secret-file denylist + adapter-level masking on agent `fs.*` reads | Planted-secret read test across `fs.*` and `config.*` (P8) |
| `own_writes` race & stale false suppression | §9.3, §24.5 step 9 | Watcher fires between step 7 and step 9; or external revert matches old `own_writes` entry | Insert `(canonical_path, new_hash, exp=2s)` *before* `renameat`; consume on first match or expire at 2 s | Watcher interleaving + external-revert test |
| Dirty overlay read across shared-session clients | §9.2, §24.2, §4.3 | Client B reads Client A's uncommitted overlay value before A's commit fails `E_CONFLICT` | Isolate uncommitted overlay by `(client_id, patch_id)`; other clients read committed state | Two-client conflict-injection test |
| Path-prefix lease AB-BA deadlock & TTL split-brain | §16.6, §28.2 | Nested/parallel nodes lock `/a`,`/b` in reverse order; or TTL expires while `mv`/`rsync` still runs | Canonical `ResourceKey` sorted all-or-nothing acquisition; RAII lease guards + `fencing_token` + SIGKILL before release | Virtual-clock scheduler deadlock & slow-job test (§29.5) |
| Upgrade rollback loses listening socket; macOS fd leak | §18.5 | New daemon fails `/health` after old exited; or `SCM_RIGHTS` fd inherited by child before `FD_CLOEXEC` | Old daemon holds fd until `HEALTHY`; receive fd single-threaded before spawner init + immediate `FD_CLOEXEC` | Upgrade chaos test killing new gen at ready/health (NFR48, NFR52) |
| Reparented live jobs unadoptable for exit status | §18.5, §28.4 | Old daemon exits; children reparented to PID 1 (`waitpid` returns `ECHILD`); PID recycled | Spawn jobs via `job-shim` writing `.status` + holding `.lock`; verify `(pid, start_time)` | Daemon-restart mid-job exit-code verification (NFR52) |
| Index-time `--help` RCE & poisoned `dry_run` flag | §11.4, §11.5, §27.5 | Malicious binary in T2 `$PATH` executed at index; or hostile `--help` claims destructive flag is `--dry-run` | Auto-probe T0/T1 only in sandbox; static completion parse only; require `documented`/`verified` provenance for `dry_run` | Adversarial `$PATH` binary & poisoned-help fixture |
| PTY bidirectional deadlock & OSC 8 / `display` escape injection | §21.5.1, §7.7 | Child floods output + `DA1` queries; or untrusted file emits raw OSC 52/8 through `bat`/relay | Split pty reader/writer tasks with bounded atomic `PtyInputFrame` queue; re-emit validated OSC 8; SGR-only parser for `display` tools | 60 Hz flood + escape-injection golden test (NFR18) |
| Unparsed-file secret leak & world-readable snapshots | §25.2, §24.5, §29.2 | Broken-syntax config chunked into tantivy/vectors; or `snapshots/*.zst` created with `0644` | Mandatory `SecretScrubber` + file denylist before all chunking/embedding; enforce `0700`/`0600` on all state/cache dirs | Planted-secret grep across `index/`, `snapshots/`, `state.db` (P8, NFR7) |
| Mmapped vector sidecar `SIGBUS` / Rust UB | §25.4, §25.5, §25.6 | Compaction or delta write mutates active mmapped `.bin` during concurrent `recall` | Strictly immutable mmapped base segments (`ArcSwap`) + in-memory/WAL delta buffer | Concurrent recall + delta/compaction stress test (P9) |
| Async-signal-unsafe handover restore deadlock | §21.5.2, NFR22 | `SIGTERM`/`SIGHUP` arrives while main thread holds terminal-state `Mutex` | `signal-hook` self-pipe for normal handling; lock-free raw `termios` + static `write(2)` fallback only | Scripted `SIGTERM`/`SIGHUP` stress test during handover (NFR22) |
| macOS APFS case/NFD bypass & `$TMPDIR` squatting | §18.3, §19.3, §28.2 | `/ETC/hosts` bypasses string deny list; local user pre-creates socket dir in `$TMPDIR` | `F_GETPATH` + case-folded `ResourceKey` on CI volumes; verify `0700` + `uid == euid` on runtime dir | macOS CI case-variation & foreign-uid dir test (NFR15) |
