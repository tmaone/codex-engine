//! `journal-fixture` — a tiny session writer for crash tests: opens a session, appends steps with
//! an optional delay, and (with `--loop`) keeps writing until it is killed. Prints `path=<file>`
//! and `id=<id>` on the first line so a test can locate the file.

use codex_journal::{Kind, SessionMeta, SessionWriter};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut dir = String::new();
    let mut steps: u64 = 100;
    let mut sleep_ms: u64 = 0;
    let mut loop_forever = false;
    let mut cwd = String::from("/tmp/fixture");
    let mut close = true;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--dir" => {
                index += 1;
                dir = args.get(index).cloned().unwrap_or_default();
            }
            "--steps" => {
                index += 1;
                steps = args
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(100);
            }
            "--sleep-ms" => {
                index += 1;
                sleep_ms = args
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
            }
            "--cwd" => {
                index += 1;
                cwd = args
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| "/tmp/fixture".into());
            }
            "--loop" => loop_forever = true,
            "--no-close" => close = false,
            _ => {}
        }
        index += 1;
    }
    if dir.is_empty() {
        eprintln!(
            "usage: journal-fixture --dir <session-root> [--steps N] [--sleep-ms M] [--loop] [--no-close]"
        );
        std::process::exit(2);
    }
    let root = std::path::Path::new(&dir);
    let meta = SessionMeta::at(cwd.clone());
    let mut writer = match SessionWriter::create(root, meta) {
        Ok(writer) => writer,
        Err(error) => {
            eprintln!("create failed: {error}");
            std::process::exit(1);
        }
    };
    println!("id={}", writer.id());
    println!("path={}", writer.path().display());
    let mut written = 0u64;
    let mut round = 0u64;
    while written < steps || loop_forever {
        let verb = if round % 2 == 0 {
            "ls -la".to_string()
        } else {
            "fish --version".to_string()
        };
        if let Err(error) = writer.append(Kind::Prompt, "user", Some(verb)) {
            eprintln!("append failed: {error}");
            std::process::exit(1);
        }
        written += 1;
        if let Err(error) = writer.append(Kind::Eval, "system", Some("resolved".to_string())) {
            eprintln!("append failed: {error}");
            std::process::exit(1);
        }
        written += 1;
        if let Err(error) = writer.append(Kind::Output, "system", Some("output text".to_string())) {
            eprintln!("append failed: {error}");
            std::process::exit(1);
        }
        written += 1;
        round += 1;
        if sleep_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
        }
    }
    if close {
        if let Err(error) = writer.close("ok") {
            eprintln!("close failed: {error}");
            std::process::exit(1);
        }
    } else {
        // exit without closing: the file has no footer (an incomplete session)
        std::mem::forget(writer);
    }
    println!("written={written}");
}
