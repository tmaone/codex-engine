# Releasing

How binaries, crates and the site get out. Everything here is manual-triggered or tag-triggered;
nothing publishes on a plain push to `main`.

## 1. Version and tag

- The workspace version lives in the root `Cargo.toml` (`[workspace.package] version`); every crate
  inherits it. Pre-1.0, every release is a minor bump (`0.1.0`, `0.2.0`, …) with the milestone in
  the notes.
- Update `CHANGELOG.md`, commit (`chore(release): vX.Y.Z`), tag and push:

  ```bash
  git tag -a vX.Y.Z -m "vX.Y.Z — <milestone>"
  git push origin vX.Y.Z
  ```

## 2. Binaries — `.github/workflows/release.yml`

A `v*` tag runs the `release` workflow: it builds `codex` (`-p codex-cli`, `--release --locked`)
for four targets and attaches tarballs plus `.sha256` files to a **draft** GitHub Release:

| target | runner |
|---|---|
| `aarch64-apple-darwin` | `macos-latest` |
| `x86_64-apple-darwin` | `macos-latest` (cross-compiled) |
| `x86_64-unknown-linux-gnu` | `ubuntu-24.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-24.04-arm` |

`workflow_dispatch` runs the same build and leaves the artifacts on the run (no release). The
release is created as a draft so the notes can be edited before publishing. GitHub-hosted runners
are free for public repositories, macOS runners included.

## 3. crates.io — `.github/workflows/publish.yml`

All six crate names (`codex-proto`, `codex-graph`, `codex-formats`, `codex-write`, `codex-lang`,
`codex-cli`) are **free on crates.io** (checked 2026-12-30). The manifests carry everything
crates.io requires: description, licence (`MIT OR Apache-2.0`), repository, homepage, readme
(inherited from the root), keywords, categories, and path dependencies with a version.

**First publish of each crate is manual** — crates.io trusted publishing is configured per crate
*after* the crate exists:

```bash
cargo login                       # API token, once
cargo publish -p codex-proto      # then, in dependency order:
cargo publish -p codex-graph
cargo publish -p codex-formats
cargo publish -p codex-write
cargo publish -p codex-lang
cargo publish -p codex-cli
```

(Wait for the index to show each crate before publishing its dependents; `cargo publish --dry-run`
for a dependent crate fails until its path dependencies exist on crates.io — that is expected.)

**Afterwards — trusted publishing (OIDC, no stored token):** on crates.io, for each crate →
Settings → Trusted Publishing: repository `tmaone/codex-engine`, workflow `publish.yml`. Then run
the `publish` workflow manually: `dry_run: true` (default) only packages and verifies; set
`dry_run: false` to upload. The workflow authenticates with `rust-lang/crates-io-auth-action` and
publishes in dependency order.

## 4. Site — `.github/workflows/pages.yml`

`site/` is a static, dependency-free page (no build step). A push touching `site/**` deploys it to
GitHub Pages (Pages source: **GitHub Actions**) at <https://tmaone.github.io/codex-engine/>.
Preview locally with `python3 -m http.server -d site 8000`.

## 5. Checklist

- [ ] `CHANGELOG.md` updated; workspace version bumped
- [ ] `cargo test --workspace` green on macOS and Linux (CI)
- [ ] tag pushed → release workflow green → draft release checked, notes edited, published
- [ ] crates: first manual publish (once), then trusted publisher configured, `publish.yml`
- [ ] `site/` reflects the new milestone status
