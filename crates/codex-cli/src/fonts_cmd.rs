//! `codex fonts` — the curated font set and `fonts install` (M5.5b, ORD-164; §21.18.1; R88, Q36):
//! an offer that never installs silently. Tests use `--stub-root` so nothing touches the user's
//! fonts directory.

use codex_client::fonts::{
    FontInstaller, StubInstaller, TerminalKind, family_count, font_set, install_plan_with_tier,
};

use crate::cli::FontsCommand;

/// Run `codex fonts …`.
pub(crate) fn run(command: &FontsCommand) -> i32 {
    match command {
        FontsCommand::List { json } => {
            let set = font_set();
            if *json {
                let rows: Vec<serde_json::Value> = set
                    .iter()
                    .map(|face| {
                        serde_json::json!({
                            "family": face.family,
                            "licence": face.licence,
                            "bundled": face.bundled,
                            "nerd_release": face.nerd_release,
                        })
                    })
                    .collect();
                match serde_json::to_string_pretty(&rows) {
                    Ok(text) => println!("{text}"),
                    Err(error) => {
                        eprintln!("codex fonts: {error}");
                        return 1;
                    }
                }
            } else {
                println!(
                    "{} families + 1 symbols face ({} bundled, the rest offered on demand)",
                    family_count(),
                    set.iter().filter(|face| face.bundled).count()
                );
                for face in &set {
                    let state = if face.bundled { "bundled" } else { "candidate" };
                    println!("{:<24} {:<10} {}", face.family, state, face.licence);
                }
            }
            0
        }
        FontsCommand::Install {
            family,
            terminal,
            yes,
            stub_root,
            nerd_tier,
        } => {
            let family = family
                .clone()
                .unwrap_or_else(|| "JetBrains Mono".to_string());
            let kind = match terminal.as_deref().map(TerminalKind::parse) {
                None => None,
                Some(Some(kind)) => Some(kind),
                Some(None) => {
                    eprintln!(
                        "codex fonts: unknown terminal `{}` (kitty, ghostty, wezterm, foot, iterm2)",
                        terminal.as_deref().unwrap_or("")
                    );
                    return 2;
                }
            };
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            let plan = install_plan_with_tier(
                &family,
                kind,
                std::path::Path::new(&home),
                cfg!(target_os = "macos"),
                *nerd_tier,
            );
            for line in plan.lines() {
                println!("{line}");
            }
            if !yes {
                println!("consent required: nothing was copied — re-run with --yes to install");
                return 0;
            }
            // --yes with a stub root installs through the stub installer (tests, dry runs);
            // without font payloads bundled in this build there is nothing real to copy
            let Some(stub_root) = stub_root else {
                if let Some(offer) = &plan.nerd_tier {
                    eprintln!(
                        "codex fonts: the nerd tier install is an external fetch from {} — no font payload is bundled in this build, so nothing was fetched or installed (consent never covers an implicit fetch; use --stub-root for a dry run)",
                        offer.release_source
                    );
                } else {
                    eprintln!(
                        "codex fonts: no font payload is bundled in this build — nothing was installed (use --stub-root for a dry run)"
                    );
                }
                return 1;
            };
            let installer = StubInstaller::new(stub_root);
            match installer.install(&plan) {
                Ok(report) => {
                    println!(
                        "installed via {}: {} faces, config block {}, verified {}",
                        report.installer,
                        report.copied.len(),
                        if report.config_written.is_some() {
                            "written"
                        } else {
                            "skipped"
                        },
                        report.verified
                    );
                    0
                }
                Err(error) => {
                    eprintln!("codex fonts: {error}");
                    1
                }
            }
        }
    }
}
