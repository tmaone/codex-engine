//! `codex-elevated` — the allowlisted sudo helper binary (§19.7; M6; installable since T191).
//!
//! The `codex` binary never runs as root; when a protected operation is allowlisted it invokes
//! this helper. `codex trust elevated install` (or `codex elevated install`) places this binary
//! and its sudoers rule; the allowlist lives in `<config>/codex/elevated.toml`.

use clap::Parser;

use codex_elevated::ElevatedCli;

fn main() {
    let cli = ElevatedCli::parse();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("codex-elevated: cannot start the runtime: {error}");
            std::process::exit(1);
        }
    };
    match runtime.block_on(cli.run()) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("codex-elevated: {error}");
            std::process::exit(1);
        }
    }
}
