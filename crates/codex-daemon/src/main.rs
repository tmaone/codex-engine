//! `codexd` — the codex engine binary (ORD-195 / T199; 2-R101 §2, §9.2).
//!
//! ```text
//! codexd run [--socket <path>] [--state-dir <dir>] [--adopt] [--detach]
//! codexd status [--socket <path>] [--state-dir <dir>] [--json]
//! ```
//!
//! `run` is the engine in the foreground (the unit's command); `--detach` backgrounds the same
//! engine. `status` performs the protocol handshake with a running engine and prints its status
//! reply (the same document `codex daemon status --json` shows).

use std::process::ExitCode;

use codex_client::protocol::PROTOCOL_VERSION;
use codex_client::{Client, state};
use codex_daemon::engine;

fn usage() -> ! {
    eprintln!(
        "usage: codexd run [--socket <path>] [--state-dir <dir>] [--adopt] [--detach]\n\
         \x20      codexd status [--socket <path>] [--state-dir <dir>] [--json]\n\
         \x20      codexd --version"
    );
    std::process::exit(2);
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(verb) = argv.first().map(String::as_str) else {
        usage();
    };
    let rest = &argv[1..];
    if codex_daemon::verbs::is_verb(verb) {
        return codex_daemon::verbs::dispatch(&argv);
    }
    // T204 (ORD-200): the mount adapters are hidden subcommands of the engine — the
    // `codex-mount-*` / `codex-9p` binaries are no longer installed.
    match verb {
        "mount-fuse" => {
            codex_mount_fuse::run();
            return ExitCode::SUCCESS;
        }
        "mount-fuser" => {
            codex_mount_fuser::run();
            return ExitCode::SUCCESS;
        }
        "mount-fuser-nfs" | "nfs" => {
            codex_mount_fuser_nfs::run();
            return ExitCode::SUCCESS;
        }
        "9p" => {
            codex_9p::run::run();
            return ExitCode::SUCCESS;
        }
        "get" | "tree" => {
            return codex_daemon::verbs::engine_read::run(verb, rest);
        }
        _ => {}
    }
    match verb {
        "--version" | "-V" => {
            println!("codexd {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "run" => run(rest),
        "status" => status(rest),
        "help" | "--help" | "-h" => {
            println!(
                "codexd — the codex engine\n\n\
                 codexd run [--socket <path>] [--state-dir <dir>] [--adopt] [--detach]\n\
                 codexd status [--socket <path>] [--state-dir <dir>] [--json]"
            );
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("codexd: unknown verb `{other}`");
            usage();
        }
    }
}

struct Flags {
    socket: Option<String>,
    state_dir: Option<String>,
    adopt: bool,
    detach: bool,
    json: bool,
}

fn parse_flags(rest: &[String]) -> Result<Flags, String> {
    let mut flags = Flags {
        socket: None,
        state_dir: None,
        adopt: false,
        detach: false,
        json: false,
    };
    let mut index = 0;
    while index < rest.len() {
        let arg = rest[index].as_str();
        let mut value = |flag: &str| -> Result<String, String> {
            index += 1;
            rest.get(index)
                .cloned()
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match arg {
            "--socket" => flags.socket = Some(value("--socket")?),
            "--state-dir" => flags.state_dir = Some(value("--state-dir")?),
            "--adopt" => flags.adopt = true,
            "--detach" => flags.detach = true,
            "--json" => flags.json = true,
            other => return Err(format!("unknown argument `{other}`")),
        }
        index += 1;
    }
    Ok(flags)
}

fn run(rest: &[String]) -> ExitCode {
    let flags = match parse_flags(rest) {
        Ok(flags) => flags,
        Err(message) => {
            eprintln!("codexd: {message}");
            usage();
        }
    };
    let outcome = if flags.detach {
        engine::spawn_detached(
            flags.socket.as_deref(),
            flags.state_dir.as_deref(),
            flags.adopt,
        )
    } else {
        engine::run_daemon(
            flags.socket.as_deref(),
            flags.state_dir.as_deref(),
            flags.adopt,
        )
    };
    match outcome {
        Ok(text) => {
            if !text.is_empty() {
                print!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", render(error));
            ExitCode::from(1)
        }
    }
}

fn status(rest: &[String]) -> ExitCode {
    let flags = match parse_flags(rest) {
        Ok(flags) => flags,
        Err(message) => {
            eprintln!("codexd: {message}");
            usage();
        }
    };
    let root = match state::resolve_state_root(flags.state_dir.as_deref()) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("{}", render(error));
            return ExitCode::from(1);
        }
    };
    let socket = match state::resolve_socket_path(flags.socket.as_deref(), &root) {
        Ok(socket) => socket,
        Err(error) => {
            eprintln!("{}", render(error));
            return ExitCode::from(1);
        }
    };
    let mut client = match Client::connect(&socket) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{}", render(error.to_codex_error()));
            return ExitCode::from(1);
        }
    };
    let reply = match client.call(&serde_json::json!({"op": "status"})) {
        Ok(reply) => reply,
        Err(error) => {
            eprintln!("{}", render(error.to_codex_error()));
            return ExitCode::from(1);
        }
    };
    if flags.json {
        match serde_json::to_string(&reply) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("codexd: cannot encode the status reply: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }
    let pid = reply
        .get("pid")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let running = reply
        .get("running")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let version = reply
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    println!(
        "codexd: running={running} pid={pid} version={version} protocol={PROTOCOL_VERSION} socket={}",
        socket.display()
    );
    ExitCode::SUCCESS
}

/// Render a `CodexError` the way the CLI does: `CODE: message`, then the hint line when present.
/// The `E_DAEMON_DOWN` / `E_PROTOCOL_MISMATCH` / `E_DAEMON_IO` codes ride in the message prefix
/// (a validation payload), so they are printed as their own code.
fn render(error: codex_proto::CodexError) -> String {
    let payload = error.to_payload();
    for custom in ["E_DAEMON_DOWN", "E_PROTOCOL_MISMATCH", "E_DAEMON_IO"] {
        if payload.message.starts_with(&format!("{custom}: ")) {
            let mut out = format!("{}\n", payload.message.trim_end_matches('\n'));
            if let Some(hint) = &payload.hint {
                out.push_str(&format!("  hint: {hint}\n"));
            }
            return out.trim_end_matches('\n').to_string();
        }
    }
    let mut text = format!("{}: {}", payload.code, payload.message);
    if let Some(hint) = &payload.hint {
        text.push_str(&format!("\n  hint: {hint}"));
    }
    text
}
