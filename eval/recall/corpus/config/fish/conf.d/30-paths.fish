# Language toolchains and extra executable directories.
set -gx CARGO_HOME ~/.cargo
set -gx RUSTUP_HOME ~/.rustup
set -gx GOPATH ~/go
set -gx GOBIN ~/go/bin
set -gx PNPM_HOME ~/.local/share/pnpm
set -gx BUN_INSTALL ~/.bun
fish_add_path ~/.cargo/bin ~/go/bin ~/.local/share/pnpm ~/.bun/bin
set -gx PATH $PATH ~/.cargo/bin ~/go/bin ~/.local/share/pnpm ~/.bun/bin
