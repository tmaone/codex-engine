//! `codex theme` — the theme set and the WCAG check (M5.5b, ORD-164; §21.8, §21.18.3).

use codex_client::theme::Themes;

use crate::cli::ThemeCommand;

/// Run `codex theme …`.
pub(crate) fn run(command: &ThemeCommand) -> i32 {
    match command {
        ThemeCommand::List { json } => {
            if *json {
                let mut rows = Vec::new();
                for theme in Themes::all() {
                    let entry = serde_json::json!({
                        "name": theme.name,
                        "attribution": theme.attribution,
                        "passthrough": theme.is_passthrough(),
                        "curated": Themes::CURATED_IDS.contains(&theme.name.as_str()),
                    });
                    rows.push(entry);
                }
                match serde_json::to_string_pretty(&rows) {
                    Ok(text) => println!("{text}"),
                    Err(error) => {
                        eprintln!("codex theme: {error}");
                        return 1;
                    }
                }
            } else {
                for theme in Themes::all() {
                    let kind = if Themes::CURATED_IDS.contains(&theme.name.as_str()) {
                        "curated"
                    } else {
                        "built-in"
                    };
                    println!("{:<20} {:<10} {}", theme.name, kind, theme.attribution);
                }
            }
            0
        }
        ThemeCommand::Check { name } => {
            let themes: Vec<_> = match name {
                Some(name) => match codex_client::theme::Theme::builtin(name) {
                    Some(theme) => vec![theme],
                    None => {
                        eprintln!("codex theme: unknown theme `{name}`");
                        return 2;
                    }
                },
                None => Themes::all(),
            };
            let mut failed = false;
            for theme in themes {
                if theme.is_passthrough() {
                    println!("{}: passthrough (the terminal's own colours)", theme.name);
                    continue;
                }
                let findings = theme.lint();
                if findings.is_empty() {
                    println!("{}: AA ok", theme.name);
                } else {
                    failed = true;
                    for finding in findings {
                        println!("{}: {finding}", theme.name);
                    }
                }
            }
            i32::from(failed)
        }
    }
}
