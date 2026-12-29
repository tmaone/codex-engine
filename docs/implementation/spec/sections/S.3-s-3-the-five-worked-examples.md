### S.3 The five worked examples

**A · `copy` across kinds (R-LANG-1/2/3).**

```
copy(files("*.csv", mtime > 24h), ~/backup/csv)          # functional
files("*.csv", mtime > 24h) |> copy(~/backup/csv)        # pipeline — same AST
copy '~/backup/*.csv' ~/backup/csv                       # statement-start juxtaposition — same AST
copy(config.ssh.hosts."prod-eu".identity_file,
     config.ssh.hosts."staging-eu".identity_file)        # ConfigCell → ConfigCell
copy(env.RUSTFLAGS@session, env.RUSTFLAGS@program)       # EnvCell → EnvCell
sys.net.ports.where(proto == "tcp") |> copy(~/reports/open_ports.json)
```

| Call | Method picked | Contract nodes | Undo |
|---|---|---|---|
| 1–3 | `copy#1` batch (`iterate` of `fs.copy`) | `enumerate → iterate(copy) → verify → report` | ExactInverse per item, one txn |
| 4 | `copy#3` (`ConfigCell, ConfigCell`) | `read cell → gate patch → verify (adapter parse)` | snapshot diff restore |
| 5 | `copy#4` (`EnvCell@session, EnvCell@program`) | plane writer contract | plane undo |
| 6 | `copy#5` (`Table, CreatablePath`) | serializer → file write through the gate | snapshot restore |

Completion: after `copy(` the expected types are the union of all methods' first parameters —
`ExistingPath`, `Collection<ExistingPath>`, `ConfigCell`, `EnvCell`, `Table`; typing `config.`
narrows the active method to #3, so argument two offers **only writable `ConfigCell`s** (read-only
cells, deny-listed paths and plain paths are filtered out). After `copy(config.x, ` the popup
shows the narrowed set with the method signature as evidence.

**B · Convergent selectors (R-LANG-4/7).**

```
'*.md'   "*.md" (only in files("*.md"))   files."md"   files("md")   files.contain("md")
name.matches(/\.md$/)   files(mime == "text/markdown")
archive(files("*.log", size > 10MB, mtime < 30d), dst = ~/logs/old.tar.zst, dry_run = true)
```

Every row of the first line lowers to a `Query` with the same `root`; only the predicate differs
by intent (`Glob` vs `TypeOrExt` vs `NameContains` vs `Regex` vs `MimeIs`), and `files("md")`
matches by extension **or** by type `text/markdown` (a `.md` without extension is still found).
The last line shows the composition: one `Query` with two predicates, an argument `dst` and a
`dry_run` switch — its dry-run prints "n log files (x GB)" from the same enumeration that would
run. **Semantic convergence is tested:** `files("md")` and `'*.md'` must produce byte-identical
`Query` values on the same epoch (§8.11), and the pairs are in the test corpus (Annex J).

**C · Scoped environment (R-LANG-6).**

```
cargo(RUST_LOG = "debug", CARGO_NET_OFFLINE = "true", "build", release = true)
pkg[TMPDIR = "/mnt/fast_nvme/tmp", CACHEDIR = "/mnt/fast_nvme/cache"].install("duckdb")
job[AWS_PROFILE, AWS_REGION].dispatch { "s3://bucket/data.parquet" |> duckdb("SELECT count(*) FROM read_parquet($1)") }
process.env.[PATH, TMPDIR, RUSTFLAGS]
env.TMPDIR@chain
```

`cargo(…)` validates both names against the `bin.cargo` env card and attaches them to the node's
overlay; the child `build` process sees them, the TUI does not. `pkg[TMPDIR = …]` requires the
value to be a directory (existing, or creatable with consent); the install contract carries the
overlay and the audit records `TMPDIR` by name (value not recorded). `job[…].dispatch` projects
**only** the two listed variables into the job's overlay — the rest of the session environment is
not inherited from a projection, which is the leak-prevention rule. A name without `=` (`pkg[TMPDIR]`)
asks the resolver for the effective value from `env.TMPDIR@chain` and offers it; nothing is
invented. All six forms lower to an `EnvOverlay` on a contract node (the `node` plane).

**D · Mounted functions and builders (R-LANG-8).**

```
export fn files.markdowns(dir: ExistingPath{dir} = ".") {
  dir.list |> filter(f => f.ext == "md" || f.type == "text/markdown")
}
files.markdowns("~/docs").sort(by = "mtime").top(5)

fn net.listening_by_proc(proc_name: Str) {
  net.port.listen |> filter(p => p.proc.contains(proc_name))
}

fn data.relabel_and_export(src: ExistingPath{file}, idx: Int, label: Str, out_name: CreatablePath) {
  data(src).set("label[{idx}]", label).out(out_name)
}
```

`export` writes `~/.config/codex/fn/files/markdowns.codex`, creates `fn.files.markdowns` (desc,
typed switches, source span, embedding) and overlays the callable on the `files` path; the
completion of `files.m` lists it with its signature, and a call is dispatched as a mounted method
(§8.9). The second and third are session-local. The chained form
`data("sales.csv").set("label[1]", "Legend Label").file.out("legend_sales.csv")` is the same
builder walked member by member; `out` is a `write_to` under the hood, so it is a gated write with
a snapshot undo — a mounted function has no privileges of its own.

**E · Units, vectors, inline contract modifiers (R-LANG-9).**

```
let total_mem = sys.memory.total
let proc_rss  = ps.where(cpu > 5%).mem.sum()
let ratio     = (proc_rss / total_mem) * 100%

files("backup-*.tar.zst").map(f => { name: f.name, age: now() - f.mtime, size: f.size })
  .where(age > 14d && size > 500MB)

move(files("*.tmp", age > 7d), ~/trash_staging)
  ~verify(dst.count == before + n && src.count == 0)
  ~on_fail(report("cleanup incomplete, rolled back"))
```

`proc_rss / total_mem` is a `Size / Size → Float`; `* 100%` yields a `Percent`; `now() - f.mtime`
is a `Duration` compared with `14d`; the move's dotted chain carries two `~` actions that lower to
the node's `postcondition` and `on_fail` fields (§16.3) — not to a string.

**D188 — the engine build is broad by default; every knob is measured, not assumed** (owner,
2026-12-24, round 21). The pinned `llama-cpp-2` build enables the useful surface rather than the
minimal set: `metal`, `common`, `llguidance`, `sampler`, `openmp`,
`dynamic-backends` (one binary across hosts), with `vulkan`/`mkl`/`opencl` only where a host
needs them; and the runtime knobs are swept and recorded: flash attention, KV quantisation
(`type_k`/`type_v`), KV/prefix reuse across turns, `n_batch`/`n_ubatch`, threads, mmap/mlock.
A knob that degrades quality or latency on our 150-doc set is disabled with the number recorded.
The **runtime adapter** (intent→slot, permission-boundary negatives, hard negatives — `H-neg`) is
trialled before v0.1: it was never tested (the closed `E-adapter` covered extraction only).

**Superseded in part in v3.6** (D189, D190, D195): the broad build measured as a no-op and one
hard failure — `sampler` is an empty feature, `openmp` is inert on macOS, `dynamic-backends` does
not build — so the build is the pinned set (`common`, `metal`, `llguidance`; `+openmp` on Linux),
the knob sweep is the measured profile of §30.7, and the runtime adapter closed no-go (§T.9).

---
