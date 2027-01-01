//! `codex env` — the plane chain, env cells and `bin.<cmd>.env` discovery cards (M5.9, ORD-165;
//! §10.2, §10.5, §10.6; R95, R100–R102).
//!
//! `codex env` prints the effective map; `codex env env.TMPDIR@chain` (or `TMPDIR --chain`) prints
//! the precedence chain (§10.2); `codex env bin.rg.env` and `bin.rg.env.RIPGREP_CONFIG_PATH` print
//! a discovery card with its tier; `codex env set NAME=VALUE --plane program --file … --root …`
//! stages and saves a program-plane edit through the write gate (`--yes` commits).

use std::path::Path;

use codex_client::planes::{MASK, StagedPlaneEdit, is_secret_name, save_staged};
use codex_graph::env_card::CardStore;
use codex_graph::planes::PlaneSet;

use codex_client::cli::{EnvArgs, EnvCommand};

/// Load the plane set: a fixture JSON, or the process environment (system plane, program
/// inherits).
fn load_set(fixture: Option<&Path>) -> Result<PlaneSet, String> {
    match fixture {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
        }
        None => {
            let mut set = PlaneSet::new();
            set.ensure_plane("system");
            set.ensure_plane("program");
            let mut vars: Vec<(String, String)> = std::env::vars().collect();
            vars.sort();
            for (name, value) in vars {
                set.add("system", &name, Some(&value), "process env");
            }
            Ok(set)
        }
    }
}

/// Load the cards: the curated seed, plus any JSON cards in `dir`.
fn load_cards(dir: Option<&Path>) -> Result<CardStore, String> {
    let mut cards = CardStore::seed();
    if let Some(dir) = dir {
        cards.load_dir(dir)?;
    }
    Ok(cards)
}

/// Print the chain for `name` from `set`.
fn print_chain(set: &PlaneSet, name: &str, plane: Option<&str>, ascii: bool) {
    let chain = set.chain(name);
    if let Some(only) = plane {
        for row in chain.iter().filter(|row| row.plane == only) {
            println!("{}", chain_line(row, ascii));
        }
        return;
    }
    let effective = chain
        .iter()
        .find(|row| row.effective)
        .and_then(|row| row.value.clone());
    let shown = match effective {
        Some(_) if is_secret_name(name) => MASK.to_string(),
        Some(value) => value,
        None => "(unset)".to_string(),
    };
    println!(
        "env.{name}@chain · {} rows · effective {shown}",
        chain.len()
    );
    for row in &chain {
        println!("{}", chain_line(row, ascii));
    }
}

fn chain_line(row: &codex_graph::planes::ChainRow, ascii: bool) -> String {
    let mut line = row.line(ascii);
    if row.effective {
        line.push_str(if ascii {
            "  (effective)"
        } else {
            "  ← effective"
        });
    }
    line
}

/// Print one discovery card (`bin.<cmd>.env`) or one entry (`bin.<cmd>.env.<VAR>`).
fn print_card(cards: &CardStore, expr: &str) -> Result<(), String> {
    // bin.<cmd>.env or bin.<cmd>.env.<VAR>
    let rest = expr
        .strip_prefix("bin.")
        .ok_or_else(|| format!("not a bin expression: {expr}"))?;
    let mut parts = rest.splitn(3, '.');
    let binary = parts.next().unwrap_or_default();
    let env_seg = parts.next().unwrap_or_default();
    let var = parts.next();
    if env_seg != "env" {
        return Err(format!(
            "only bin.<cmd>.env is served here, not bin.{binary}.{env_seg}"
        ));
    }
    let Some(card) = cards.get(binary) else {
        return Err(format!(
            "no discovery card for `{binary}` (known: {})",
            cards.cards.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    };
    match var {
        None => {
            for line in cards.lines(binary) {
                println!("{line}");
            }
            Ok(())
        }
        Some(name) => {
            let Some(entry) = card.get(name) else {
                return Err(format!(
                    "bin.{binary}.env has no entry `{name}` (known: {})",
                    card.vars
                        .iter()
                        .map(|var| var.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            };
            println!("bin.{binary}.env.{name}");
            println!("  doc      {}", entry.doc);
            println!("  type     {}", entry.ty);
            println!(
                "  default  {}",
                entry.default.as_deref().unwrap_or("(none)")
            );
            println!("  tier     {}", entry.tier.name());
            println!("  source   {}", entry.sources.join(", "));
            if entry.secret {
                println!("  secret   yes (masked)");
            }
            if let Some(cell) = cards.cell(binary, Some(name)) {
                let tier = cell
                    .facet_value(codex_proto::Facet::Tier)
                    .map(|value| format!("{value:?}"))
                    .unwrap_or_default();
                println!("  cell     bin.{binary}.env.{name} · @tier {tier}");
            }
            Ok(())
        }
    }
}

/// Whether `expr` is an env-chain expression the `codex get` path should hand to this module:
/// `env.<NAME>@chain` or `env.<NAME>@<plane>`.
pub(crate) fn is_env_chain(expr: &str) -> bool {
    let Some((base, facet)) = expr.split_once('@') else {
        return false;
    };
    base.starts_with("env.")
        && !base.contains(',')
        && (facet == "chain" || codex_graph::planes::Plane::parse(facet).is_some())
}

/// Handle the text form of `codex get env.<NAME>@chain` (the pretty chain block); `@chain` is in
/// the codex-proto facet set from T179, so `--json` (and every other facet) reads the graph facet
/// through the graph instead. Returns `None` when the expression is not one of ours.
pub(crate) fn maybe_get(expr: &str) -> Option<i32> {
    if !is_env_chain(expr) {
        return None;
    }
    let (base, facet) = expr.split_once('@')?;
    let name = base.strip_prefix("env.")?;
    match load_set(None) {
        Ok(set) => {
            let plane = if facet == "chain" { None } else { Some(facet) };
            print_chain(&set, name, plane, false);
            Some(0)
        }
        Err(error) => {
            eprintln!("codex env: {error}");
            Some(1)
        }
    }
}

/// Run `codex env …`.
pub(crate) fn run(args: &EnvArgs) -> i32 {
    if let Some(command) = &args.command {
        return match command {
            EnvCommand::Set {
                assignment,
                plane,
                file,
                root,
                dry_run,
                yes,
                allow_outside,
            } => run_set(
                assignment,
                plane,
                file,
                root,
                *dry_run,
                *yes,
                *allow_outside,
            ),
            EnvCommand::Unset {
                name,
                file,
                root,
                dry_run,
                yes,
                allow_outside,
            } => run_unset(name, file, root, *dry_run, *yes, *allow_outside),
        };
    }
    let set = match load_set(args.fixture.as_deref()) {
        Ok(set) => set,
        Err(error) => {
            eprintln!("codex env: {error}");
            return 1;
        }
    };
    let cards = match load_cards(args.cards.as_deref()) {
        Ok(cards) => cards,
        Err(error) => {
            eprintln!("codex env: {error}");
            return 1;
        }
    };
    let expr = args.expr.as_deref();
    if let Some(expr) = expr
        && expr.starts_with("bin.")
    {
        {
            return match print_card(&cards, expr) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("codex env: {error}");
                    2
                }
            };
        }
    }
    // `env@planes` or `--planes`-style listing
    if expr == Some("env") && args.planes {
        for plane in &set.planes {
            let read_only = codex_graph::planes::Plane::parse(plane)
                .map(|plane| plane.is_read_only())
                .unwrap_or(false);
            println!(
                "{:<12} {:>2} vars  {}",
                plane,
                set.plane_var_count(plane),
                if read_only { "read-only" } else { "writable" }
            );
        }
        return 0;
    }
    if args.planes {
        for plane in &set.planes {
            let read_only = codex_graph::planes::Plane::parse(plane)
                .map(|plane| plane.is_read_only())
                .unwrap_or(false);
            println!(
                "{:<12} {:>2} vars  {}",
                plane,
                set.plane_var_count(plane),
                if read_only { "read-only" } else { "writable" }
            );
        }
        return 0;
    }
    if args.chain {
        let Some(name) = expr else {
            eprintln!("codex env: --chain needs a variable name");
            return 2;
        };
        let name = name.strip_prefix("env.").unwrap_or(name);
        print_chain(&set, name, args.plane.as_deref(), args.ascii);
        return 0;
    }
    match expr {
        Some(text) if text.contains("@chain") => {
            let name = text
                .strip_prefix("env.")
                .unwrap_or(text)
                .trim_end_matches("@chain");
            print_chain(&set, name, None, args.ascii);
            0
        }
        Some(text) if text.contains('@') => {
            let (base, plane) = text.split_once('@').unwrap_or((text, ""));
            let name = base.strip_prefix("env.").unwrap_or(base);
            print_chain(&set, name, Some(plane), args.ascii);
            0
        }
        Some(text) => {
            // `env.NAME` — the effective value
            let name = text.strip_prefix("env.").unwrap_or(text);
            match set.effective_value(name) {
                Some(value) => {
                    println!(
                        "{name}={}",
                        if is_secret_name(name) {
                            MASK.to_string()
                        } else {
                            value
                        }
                    );
                    0
                }
                None => {
                    eprintln!("codex env: {name} is not set");
                    1
                }
            }
        }
        None => {
            for (name, value) in set.effective_map() {
                println!(
                    "{name}={}",
                    if is_secret_name(&name) {
                        MASK.to_string()
                    } else {
                        value
                    }
                );
            }
            0
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_set(
    assignment: &str,
    plane: &str,
    file: &Path,
    root: &Path,
    dry_run: bool,
    yes: bool,
    allow_outside: bool,
) -> i32 {
    let Some((name, value)) = assignment.split_once('=') else {
        eprintln!("codex env: expected NAME=VALUE, got `{assignment}`");
        return 2;
    };
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        eprintln!("codex env: `{name}` is not a variable name");
        return 2;
    }
    let staged = StagedPlaneEdit {
        var: name.to_string(),
        plane: plane.to_string(),
        file: file.to_path_buf(),
        cell: format!("root.env.{name}"),
        value: value.to_string(),
        before: None,
    };
    println!(
        "offer: set env.{name} on the {plane} plane in {} through the write gate",
        file.display()
    );
    println!("  cell root.env.{name} · root {}", root.display());
    if dry_run || !yes {
        println!("nothing was written — re-run with --yes to save through the gate");
        return 0;
    }
    match save_staged(root, &[staged], allow_outside, "env") {
        Ok(files) => {
            for file in files {
                println!("saved: {} (env.{name} = set)", file.display());
            }
            0
        }
        Err(error) => {
            eprintln!("codex env: refused: {error}");
            if error.contains("UnsafePath") || error.contains("outside") {
                eprintln!(
                    "hint: re-run with --allow-outside to consent to a target outside the root"
                );
            }
            1
        }
    }
}

/// `codex config env unset NAME --file <surface> --root <root> [--dry-run] [--yes]`:
/// remove one variable from a shell rc file or env surface (its whole line) through the write
/// gate — the adapters are registered in the gate (T179), so the commit records a `.codex-state`
/// history entry and `rollback` restores the line. An absent name is a typed `E_NOT_FOUND`.
fn run_unset(
    name: &str,
    file: &Path,
    root: &Path,
    dry_run: bool,
    yes: bool,
    allow_outside: bool,
) -> i32 {
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        eprintln!("codex env: `{name}` is not a variable name");
        return 2;
    }
    let Some(adapter) = codex_formats::adapter_for_path(file) else {
        eprintln!(
            "codex env: E_UNSUPPORTED: `{}` is not a shell rc file or env surface (zsh, bash, environment, environment.d/*.conf)",
            file.display()
        );
        return 1;
    };
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("codex env: E_NOT_FOUND: {}: {error}", file.display());
            return 1;
        }
    };
    let document = match adapter.parse(&bytes) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("codex env: refused: {error}");
            return 1;
        }
    };
    if document.value_at_selector(name).is_err() {
        eprintln!(
            "codex env: E_NOT_FOUND: `{name}` is not set in {}",
            file.display()
        );
        return 1;
    }
    // the in-file cell is `root.<NAME>`; the display address names the file
    let display = format!("config.\"{}\".{name}", file.display());
    let cell_text = format!("root.{name}");
    let cell: codex_proto::CellPath = match cell_text.parse() {
        Ok(cell) => cell,
        Err(error) => {
            eprintln!("codex env: {error}");
            return 2;
        }
    };
    let commit = yes && !dry_run;
    // an ENV surface is judged against the config home (like `graph set`), not the given root,
    // so `/etc/environment` and temp files need the explicit outside-roots consent
    let gate_root = if codex_formats::is_env_surface(file) {
        codex_client::cli_write::env_surface_root()
    } else {
        root.to_path_buf()
    };
    let outcome = match codex_client::cli_write::unset_file_cell(
        file,
        &cell,
        &gate_root,
        !commit,
        allow_outside,
    ) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("codex env: refused: {error}");
            return 1;
        }
    };
    match codex_client::cli_write::render_outcome(
        &display,
        codex_write::Op::SetRemove,
        &outcome,
        false,
    ) {
        Ok(rendered) => print!("{rendered}"),
        Err(error) => {
            eprintln!("codex env: {error}");
            return 1;
        }
    }
    if !commit {
        println!("nothing was written — re-run with --yes to save through the gate");
    }
    0
}
