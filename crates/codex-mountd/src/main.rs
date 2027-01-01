//! `codex-mountd` binary (ORD-191 / T195): `serve` (the daemon), `status` (the volume set),
//! `stop`. The daemon is normally started by `codex mount` / `codex home attach` (detached) and
//! also runs in the foreground for a supervisor.

use std::path::PathBuf;

use codex_mountd::{Daemon, control, default_state_dir};
use codex_vfs::control::{CONTROL_VERSION, ControlRequest, control_socket};

fn usage() -> ! {
    eprintln!(
        "usage: codex-mountd <serve|status|stop> [--state-dir <dir>] [--json]\n  serve   run the mount daemon in the foreground (owns the volume set)\n  status  the daemon's pid and the volume set\n  stop    ask the daemon to stop (sockets removed; the set is persisted for the next start)"
    );
    std::process::exit(2);
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = argv.first().cloned() else {
        usage();
    };
    let mut state_dir: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 1;
    while index < argv.len() {
        match argv[index].as_str() {
            "--state-dir" => {
                index += 1;
                state_dir = argv.get(index).cloned().map(PathBuf::from);
            }
            "--json" => json = true,
            other => {
                eprintln!("codex-mountd: unknown argument `{other}`");
                usage();
            }
        }
        index += 1;
    }
    let state_dir = state_dir.unwrap_or_else(default_state_dir);
    match command.as_str() {
        "serve" => serve(&state_dir, json),
        "status" => match control(&state_dir, &ControlRequest::List) {
            Ok(value) => {
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&value).unwrap_or_default()
                    );
                } else {
                    let pid = value["daemon"]["pid"].as_u64().unwrap_or(0);
                    let volumes = value["volumes"].as_array().cloned().unwrap_or_default();
                    println!(
                        "codex-mountd pid {pid} (control protocol {CONTROL_VERSION}) — {} volume(s)",
                        volumes.len()
                    );
                    for volume in volumes {
                        println!(
                            "  {}  {}  {}  {}  {}",
                            volume["volume"].as_str().unwrap_or(""),
                            volume["kind"].as_str().unwrap_or(""),
                            volume["name"].as_str().unwrap_or(""),
                            volume["state"].as_str().unwrap_or(""),
                            volume["socket"].as_str().unwrap_or(""),
                        );
                    }
                }
            }
            Err(message) => {
                eprintln!("codex-mountd: {message}");
                std::process::exit(1);
            }
        },
        "stop" => match control(&state_dir, &ControlRequest::Stop) {
            Ok(value) => {
                if json {
                    println!("{}", value);
                } else {
                    println!("codex-mountd stopping (pid {})", value["pid"]);
                }
            }
            Err(message) => {
                eprintln!("codex-mountd: {message}");
                std::process::exit(1);
            }
        },
        other => {
            eprintln!("codex-mountd: unknown command `{other}`");
            usage();
        }
    }
}

fn serve(state_dir: &std::path::Path, json: bool) {
    let daemon = Daemon::new(state_dir);
    let listener = match daemon.bind_control() {
        Ok(listener) => listener,
        Err(message) => {
            eprintln!("codex-mountd: {message}");
            std::process::exit(1);
        }
    };
    daemon.restore();
    let socket = control_socket(state_dir);
    if json {
        println!(
            "{}",
            serde_json::json!({
                "serving": socket.to_string_lossy(),
                "pid": std::process::id(),
                "version": CONTROL_VERSION,
                "state_dir": state_dir.to_string_lossy(),
            })
        );
    } else {
        println!(
            "codex-mountd listening on {} (pid {}, protocol {CONTROL_VERSION})",
            socket.display(),
            std::process::id()
        );
    }
    daemon.serve_control(listener);
    daemon.cleanup();
}
