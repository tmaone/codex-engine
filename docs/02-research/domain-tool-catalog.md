# Domain tool catalogues — seed research for round 9

2026-12-21. [W] = web-verified; [H] = host-probed on this machine
(macOS 27.3 arm64, 2026-12-21); UNVERIFIED = not checked this round. Licences are
read from the project's GitHub API field unless marked.

## 1. Share sources

| Source | Numbers used |
|---|---|
| Stack Overflow Developer Survey 2026, 2026-10-06, n = 14,099, multi-select [W] | JavaScript 62.0, SQL 58.4, HTML/CSS 58.2, Python 58.0, Bash 51.3, TypeScript 43.8, Java 27.6, C# 27.1, PowerShell 24.6, C++ 24.3, C 21.8, Rust 18.0, PHP 17.7, Go 16.5, Kotlin 10.8, Lua 9.4, Assembly 7.2, Swift 5.9, Ruby 5.8, Dart 4.9, R 4.5, Nix 4.4, Zig 2.8, Elixir 2.6, Julia 1.5, Mojo 0.6 |
| SO 2026 AI usage [W: SO press release, 2026] | 39% use Python with AI tools, 38% JavaScript |
| GitHub Octoverse 2026 (Oct 2026; year to Sep 2026) [W] | TypeScript #1 by monthly contributors (3.62 M added), Python 3.23 M, JavaScript 1.82 M; Rust +162% YoY (TechRepublic) |
| TIOBE December 2026 [W] | Python 22.49, C 12.13, Java 9.39, C++ 8.04; Rust #9 |
| PYPL December 2026 [W, secondary: commandlinux.com] | Python 49.89% |

Caution: SO shares are multi-select (sum ≫ 100), not population shares; Octoverse
counts monthly contributors, TIOBE search hits.

## 2. Seven domains (deliverable a)

D = default set, installed on first query in the domain. O = optional, offered on
demand as a named `ext[<domain>]` family plus per-language subdomains.

| Domain | Primary languages (SO 2026 [W]) | D — default set (≤10) | O — optional set |
|---|---|---|---|
| **AI & Data Science** | Python 58.0 (TIOBE 22.49, PYPL ~49.9, AI 39%), SQL 58.4, C++/CUDA 24.3, R 4.5, Julia 1.5, Mojo 0.6 | uv, ruff, pyright, pytest, marimo, jupyter, polars, duckdb, hf (HF CLI), dvc | PyTorch, JAX, TensorFlow, scikit-learn, MLflow, W&B, vLLM, llama.cpp, Ollama, Triton, pandas, Ibis, DataFusion, CUDA toolkit (nvcc, compute-sanitizer, ncu, nsys), ROCm, Mojo; R subdomain (renv, styler, lintr); Julia subdomain (Pkg, JuliaFormatter, JET) |
| **Web Development** | JavaScript 62.0, TypeScript 43.8 (Octoverse #1), HTML/CSS 58.2, Bash 51.3 | bun, pnpm, vite, tsc, biome, oxlint, vitest, playwright, esbuild, lighthouse | node, deno, swc, webpack, rollup, rspack, turbo, nx, changesets, storybook, jest, cypress, eslint, prettier, stylelint, tsx, tailwindcss, sass, astro, next, vue-tsc, wrangler, vercel, netlify, pm2 |
| **Cloud & Backend** | Go 16.5, Java 27.6 (TIOBE 9.39), C# 27.1, TypeScript/JS, Python, Rust 18.0, Kotlin 10.8, Elixir 2.6 | go, golangci-lint, gofumpt, delve, air, buf, grpcurl, k6, xh, mkcert | JVM chain (maven, gradle, jbang, spotless, google-java-format); .NET SDK, dotnet format, xunit; Rust chain (cargo, rustfmt, clippy, cargo-nextest, cargo-audit, bacon, sccache); Elixir (mix, credo, dialyzer); docker, buildx, compose, hadolint, dive; Kotlin chain; grpcui, wrk |
| **Systems & Embedded** | C 21.8 (TIOBE 12.13), C++ 24.3 (TIOBE 8.04), Rust 18.0 (+162% YoY), Assembly 7.2, Zig 2.8, Bash 51.3 | clangd, clang-tidy, clang-format, cmake, ninja, ccache, mold, lldb, valgrind, strace | gdb, meson, cppcheck, ASan/UBSan/TSan, llvm-cov, perf, bpftrace, zig, Rust chain; embedded (arm-none-eabi-gcc, cargo-embed, probe-rs, openocd, qemu, platformio, esptool, idf.py, zephyr/west) |
| **Mobile Apps** | Swift 5.9, Kotlin 10.8, Dart 4.9, TypeScript (RN), C# (MAUI) | xcodebuild, simctl, adb, gradle, kotlinc, ktlint, detekt, flutter, dart, fastlane | swift-format, swiftlint, idb, maestro, Android cmdline-tools/sdkmanager/avdmanager/emulator, NDK, bundletool, CocoaPods, xcbeautify, Appium, Detox, Expo/React Native CLI, Patrol, firebase CLI |
| **Databases & Data Engineering** | SQL 58.4, Python 58.0, Scala 2.2, Java 27.6, Rust (DataFusion), dbt (SQL) | duckdb, psql, pgcli, sqlite3, litecli, mycli, sqlfluff, dbt-core, usql, redis-cli | postgres server + pg_dump/pg_restore/pgbackrest, mysql + mysqldump, mongosh + MongoDB, qdrant, lancedb, sqlean, harlequin, sqlc, pgbench; Spark, Kafka, Flink, Airflow, Dagster, Arrow, DataFusion, Ibis; migrations: Atlas, sqlx-cli, Flyway, Liquibase, diesel, alembic, knex, goose, golang-migrate |
| **DevOps / IaC** | HCL, YAML, Go (Pulumi), Python (Ansible), Bash, Nix 4.4, Rego | tofu, tflint, checkov, kubectl, helm, kustomize, k9s, stern, sops, age | terraform, packer, ansible, pulumi, aws, gcloud, az, doctl, docker/buildx/compose, hadolint, dive, trivy, syft, grype, cosign, kubeconform, kubescape, kind, k3d, minikube, argocd, flux, kubectx, kubens, opa; Nix chain (nixd, nil, statix, deadnix, alejandra) |

## 3. Default-versus-optional rule

A default tool is (i) a CLI under ~100 MB, (ii) permissively licensed (MIT/Apache/BSD/
MPL), (iii) useful before any language choice, (iv) no daemon or login. Heavy SDKs
(JDK, .NET, Xcode, Android, CUDA), copyleft (GPL/AGPL), source-available (BUSL/SSPL/
RSAL) and servers (Postgres, MySQL, MongoDB, Spark, Kafka, Flink, Qdrant) stay optional.
Totals: 70 defaults, ~150–190 optional.

Defaults are language-neutral where possible: the Python chain lives in AI, Go in
Cloud & Backend, C/C++ in Systems, SQL clients in Databases, HCL in DevOps; a Web
query pulls no Python, an AI query no Node.

## 4. Sub-domain overlays and what to know

- **AI/ML.** `uv` runs environments (`uv run`, `uvx`), `hf` is the model-hub CLI
  (successor to `huggingface-cli`), `marimo` the reactive notebook and `jupyter` the
  compatible one. PyTorch (BSD-3) and JAX (Apache-2.0) are optional because each
  pulls GBs; vLLM and llama.cpp are the serving defaults, Ollama the single-binary
  local runner. MLflow (Apache-2.0), W&B (MIT, hosted) and DVC (Apache-2.0) cover
  tracking. CUDA is proprietary (NVIDIA EULA); nvcc and compute-sanitizer ship inside
  it, ROCm (MIT) is the AMD alternative. Triton MIT; Mojo licence UNVERIFIED.
- **Data engineering.** dbt-core is the SQL-transform default; Spark, Kafka, Flink and
  Airflow are JVM daemons, hence optional. Arrow is the interchange layer; DataFusion
  and Ibis the embeddable engines.
- **Databases.** Clients default, servers optional. `psql`/`pg_dump` are PostgreSQL-
  licensed; `pgcli`/`litecli` BSD-3; `sqlite3` public domain; `sqlean` a SQLite
  extension bundle. Vector: Qdrant (Apache-2.0; server optional) and LanceDB
  (Apache-2.0; embedded). Redis 8 is tri-licensed AGPLv3/RSALv2/SSPLv1; MongoDB server
  SSPLv1, `mongosh` Apache-2.0. Migrations: Atlas (Apache-2.0) first, then sqlx-cli,
  Flyway, Liquibase, diesel, alembic, knex, goose (GitHub: NOASSERTION), golang-migrate.
- **Mobile.** SDKs are not package-manager installs: `xcodebuild`/`simctl` require
  Xcode (proprietary); Android needs cmdline-tools, a platform and build-tools.
  `fastlane` (MIT) is release glue; `maestro` (Apache-2.0) and `idb` (MIT) drive UI tests.
- **Embedded.** `arm-none-eabi-gcc` (GPL-3.0 + runtime exception) cross-compiles;
  `probe-rs`/`cargo-embed` (MIT/Apache-2.0) supersede OpenOCD for Rust targets;
  platformio, esptool, idf.py, Zephyr/`west` and QEMU cover the rest. Probe udev rules
  and macOS TCC are the usual first failure.
- **IaC/Cloud.** `tofu` is default, `terraform` optional (BUSL-1.1 vs MPL-2.0), both kept
  per licence policy; Packer is BUSL-1.1 too. Ansible GPL-3.0, Pulumi and the cloud
  CLIs permissive (aws, gcloud Apache-2.0; az MIT; doctl Apache-2.0). kubectl, helm,
  kustomize, k9s, stern are Apache-2.0; kubectx/kubens are default-sized in practice.
  HCL formatting is built in (`tofu fmt`, `terraform fmt`), so no separate default.
- **Other subdomains:** Elixir (mix, credo, dialyzer) under Cloud; R (renv, styler,
  lintr) and Julia (Pkg, JuliaFormatter, JET) under AI; Nix (nixd, nil, statix,
  deadnix, alejandra) under DevOps. PHP, Ruby, Lua, Scala, Groovy, PowerShell, Haskell,
  OCaml, F# stay long-tail (§6).

## 5. Baseline dev toolchain — 15 (deliverable b)

`git` (GPL-2.0), `make` (GPL-3.0), `jq` (MIT), `ripgrep` (MIT), `fd` (MIT/Apache-2.0),
`fzf` (MIT), `bat` (MIT/Apache-2.0), `delta` (MIT), `just` (MIT), `hyperfine`
(MIT/Apache-2.0), `shellcheck` (GPL-3.0), `shfmt` (BSD-3), `direnv` (MIT), `mise`
(MIT), `tree-sitter` (MIT). Host [H]: 10/15 installed (missing delta, hyperfine, shfmt,
mise, tree-sitter). `make` and `git` are GPL — recorded as system-layer, not bundled.

## 6. Coverage estimate (deliverable c)

- 23 of the 51 SO 2026 language options have a default subdomain: 11 of the top 12 (all
  but PowerShell), TIOBE's top 4, Octoverse's top 3.
- Weighted by SO 2026 multi-select answers, those 23 are 516.0 of 616.9 percentage
  points = **83.6%** of language selections; adding optional first-class subdomains
  (PHP, Ruby, Lua, Scala, Groovy, PowerShell, Haskell, OCaml, F#, Erlang, Clojure,
  Solidity, …) reaches 99.4%.
- A respondent-level "share of developers" is not derivable from multi-select data —
  UNVERIFIED, not claimed.

## 7. Install sizes (deliverable d)

| Item | Size | Status |
|---|---|---|
| Xcode.app, this host | 4.0 GB | [H] |
| Xcode 26.5 + one iOS simulator runtime | 5.1 + 8.5 GB ≈ 13.6 GB | [W] storagecleaner.dev (2026) |
| Xcode 26.2 | 2.1 GB download → 8.63 GB on disk | [W] HN — secondary, UNVERIFIED |
| CUDA Toolkit 13.x, Windows installer | 2.4–3.2 GB (Linux runfile larger) | [W] techspot/softpedia, Dec 2026 |
| JDK / .NET SDK | ~0.2–0.4 GB / ~0.5 GB installed | UNVERIFIED |
| Flutter SDK + Android cmdline-tools/platform/emulator | ~1 GB + 3–6 GB | UNVERIFIED |
| Docker engine or Desktop | ~2 GB | UNVERIFIED |

Default sets are tens of MB of CLI binaries; the heavy cost is always an SDK, which
is why SDKs stay optional.

## 8. Licence map (main picks)

- **Permissive (default-safe):** uv Apache-2.0, ruff MIT, pytest MIT, pyright MIT,
  marimo Apache-2.0, Polars MIT, DuckDB MIT, Jupyter BSD-3, DVC Apache-2.0; bun,
  pnpm, vite, vitest MIT, tsc Apache-2.0, biome Apache-2.0 [W API; dual MIT/Apache
  historically], oxlint MIT, playwright Apache-2.0, esbuild MIT; go BSD-3, gofumpt
  BSD-3, delve MIT, air MIT, buf Apache-2.0, grpcurl BSD-3, xh MIT, mkcert BSD-3;
  clangd/clang-tidy/clang-format Apache-2.0 with LLVM exception, cmake BSD-3, ninja
  Apache-2.0, mold MIT, lldb Apache-2.0; kotlin, ktlint, detekt Apache-2.0, adb
  Apache-2.0, gradle Apache-2.0, flutter/dart BSD-3, fastlane MIT, maestro
  Apache-2.0, idb MIT; sqlfluff MIT, dbt-core Apache-2.0 (core; UNVERIFIED via API),
  usql MIT, pgcli BSD-3, mycli BSD-3, litecli BSD-3, atlas Apache-2.0; tofu MPL-2.0,
  tflint MPL-2.0, checkov Apache-2.0, kubectl/helm/kustomize/k9s/stern Apache-2.0,
  sops MPL-2.0, age BSD-3.
- **Copyleft / source-available (optional, licence recorded):** golangci-lint GPL-3.0,
  k6 AGPL-3.0, ccache GPL-3.0, valgrind GPL-2.0, strace GPL-2.0, cppcheck GPL-3.0,
  openocd GPL-2.0, qemu GPL-2.0, esptool GPL-2.0, hadolint GPL-3.0, ansible GPL-3.0,
  arm-none-eabi-gcc GPL-3.0 + runtime exception, mysql server GPL-2.0, terraform
  BUSL-1.1, packer BUSL-1.1, Redis (AGPLv3/RSALv2/SSPLv1), MongoDB SSPLv1, bacon
  AGPL-3.0 [W API].
- **Proprietary:** Xcode/xcodebuild/simctl, CUDA toolkit, Mojo (UNVERIFIED),
  MATLAB/Delphi. Kept as candidates per policy; never default.

GitHub API probe, 2026-12-21: jbang MIT, maestro Apache-2.0, atlas Apache-2.0,
sccache Apache-2.0, uv Apache-2.0, biome Apache-2.0, bacon AGPL-3.0, goose
NOASSERTION, dbt-core no licence field.

## 9. What this seeds in the spec

- §19.1's `ext[<family>]` gains seven domain families, each with a default and an
  optional list; `ext[ai]`, `ext[data]`, `ext[dev]`, `ext[sec]` already exist, so add
  `ext[dataeng]` and `ext[devops]` rather than overloading names.
- The §19.3 baseline stays the 15 tools of §5; domain defaults are layers above it,
  and §7's sizes support §19.3's "small, fast, cheap" split.
