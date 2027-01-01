# BUILDING — the build pipeline

One front for the gates: **`make`** (a thin Makefile over cargo — the same commands CI runs). `make`
with no argument lists the targets. `make help`.

## Targets

| target | what it does |
|---|---|
| `make doctor` | toolchain + tools present (MSRV 1.101 from `Cargo.toml`; rustfmt, clippy, optional cargo-deny) |
| `make fmt` / `make fmt-check` | `cargo fmt --all` / `--check` |
| `make lint` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `make test` | `cargo test --workspace --no-fail-fast` |
| `make test-pkg PKG=<crate>` | one crate's tests |
| `make build` / `make release` | `cargo build --workspace` (debug / release) |
| `make doc` | `cargo doc --workspace --no-deps` |
| `make docs-build` / `make docs-check` | rebuild the generated docs views (`tools/docs/build.py`) and check they are in sync (`check.py` + git diff) |
| `make seeds` | seed reproducibility checks (`harvest/seed/*.py --check`) |
| `make guard` | the surface guards (`tools/guard/surface.sh` — the same cargo-tree checks CI runs) |
| `make bench` | compile the benches; check the startup bench |
| `make size` | report `target/` (total, biggest directories, build outputs, incremental) |
| **`make clean`** | **the between-orders clean**: keep the newest 2 fingerprint dirs per crate, drop the incremental caches; `cargo clean` only when `target/` exceeds 40 GiB |
| `make clean-gc` / `make clean-stale` | the two halves of `make clean` |
| `make distclean` | `cargo clean` — everything (next build from scratch) |
| `make audit` | `cargo deny check` + `cargo audit` when installed (licences from `deny.toml`, advisories) |
| `make check` | `fmt-check` + `lint` + `test` — the pre-commit gate |
| `make ci` | `check` + `guard` + `seeds` + `docs-check` + `build` — everything `ci.yml` runs |

Cargo aliases live in `.cargo/config.toml`: `cargo b`, `cargo t`, `cargo l` (clippy -D warnings),
`cargo fc` (fmt check), `cargo f`, `cargo chk`.

## The cycle — clean between orders

`target/` is pure build output and grows fast: every rebuild of a unit leaves a new fingerprint
directory under `target/debug/build/<crate>/<hash>` and `target/debug/incremental` accumulates.
The rule for the dispatch pipeline:

- **after every order** (tree clean, no build in flight): `make clean` — `tools/prune_target.py
  --auto --max-gb 40`: gc keeps the newest 2 fingerprint dirs per crate, drops the incremental
  caches; a full `cargo clean` only when `target/` is over the cap;
- **every so often** (or after a big dependency change): `make distclean`;
- `make size` at any time to see where the space went.

The dispatch driver runs `make clean` after each order automatically.

## What "complete" means here

- `rustfmt.toml` — formatting (edition 2024, width 100).
- `Cargo.toml` `[workspace.lints]` — `unsafe_code = deny`, `unreachable_pub`, `missing_debug_implementations`,
  clippy `dbg_macro`/`todo`/`unimplemented` denied; MSRV `rust-version = "1.101"`.
- `deny.toml` — the dependency licence policy (MIT, Apache-2.0, BSD, ISC, Zlib, …) and advisory/source
  policy for `cargo-deny`.
- `tools/guard/surface.sh` — the surface guards (what `codex-cli` and `codex-workspace` may link).
- `.github/workflows/ci.yml` — the CI runs the same gates (fmt, clippy, guard, test, build, docs).
- `tools/prune_target.py` — the target-directory housekeeping (`size`, `--stale`, `--gc`, `--auto`,
  `--clean`, `--json`).

## Not a cargo project habit that we do not have (deliberately)

- No `rust-toolchain.toml`: this host's rustc is Homebrew's (rustup ignores the file for it); the
  MSRV is declared in `Cargo.toml` and checked by `make doctor`. CI pins 1.101.0 itself.
- No `xtask` crate: the Makefile + `tools/` scripts are the front; adding an xtask would be a
  workspace member that is not part of the product.
