//! T175 (ORD-171) — the domain CLI and the designed help: the root page, the domain pages, the
//! `help all` index, the old names through the compat aliases, the registry screens and colour.

use std::path::Path;
use std::process::Command;

const ROOT_PAGE: &str = r##"Codex Engine — the addressable machine graph

USAGE
  codex                       the eval REPL (a TTY); the root help on a pipe
  codex <file> [args…]        run a program file (`-- args…` land in codex.args)
  codex -e <expr>             evaluate one expression
  codex -                     read the program from stdin
  codex --check [file]        parse only; exit 1 on a syntax error
  codex <domain> <verb> …     a domain and one of its verbs
  codex help [<domain> | all]

OPTIONS
  -e, --eval <expr>         evaluate one expression
  -q, --quiet               no banner
  --check [file]            parse only; exit 1 on a syntax error
  --no-startup              skip the startup file (init.codex / startup.codex)
  --workspace <dir>         run in <dir>
  --prompt <str>            the prompt symbol (`--prompt ''` empties it)
  --no-color                no colour (also CODEX_COLOR=never, NO_COLOR)
  --json                    print values as JSON
  -V, --version             print the version
  -h, --help                this page

REPL COMMANDS                           the REPL's own lines
  :help                       the commands, the flags and the environment
  :type <expr>                the type of an expression, without printing it
  :load <file>                evaluate a file in this session (CODEX_PATH searched)
  :quit                       leave (also `quit`, `exit`)

SURFACES                                what you come here for
  i, tui [options]            the terminal workspace: panes, bars, find
  e, eval [expr]              evaluate an expression; no argument opens the REPL   (default)
  s, script <file> [args…]    run a .codex script — or `codex path/to/file[.codex]` directly
  j, session <verb>           the journal of what you did
  m, mcp                      the stdio MCP bridge for agents

DOMAINS                                 what the system knows and does
  graph      get tree plan type fn context index recall set rollback cd pushd popd import
             the addressable machine graph
  act        plan run verify report undo list slot contract
             a sentence into a checked plan and its execution
  machine    packages tools devenv containers providers
             the host and its tools
  config     get set list defaults edit reset schema env theme fonts
             the configuration palette
  net        init invite join serve alias peer remotes caps grant audit config set get remove
             reauth leave sync status dispatch model mirror share bundle job mount unmount
             the network: nodes, peering, grants, shares, mounts
  home       path size prune migrate attach status detach
             the codex home (~/.codex, CODEX_HOME): path, size, prune, migrate, workspace sets
  daemon     install uninstall status run                   (advanced: codex help daemon)
             the background runtime: the daemon, its jobs, cron, sessions, journal
  trust      secret agents audit elevated
             who may act, and what happened
  models     list enlist unlist bind unbind status tune why bench serve paths caps relocate
             verify prune fetch
             the model domain: roster, enlistment, bindings, tuner, serving, the models root
  srv        list describe share revoke grants
             the node capability context: one srv entry per service, with its IDL
  jobs       submit status result cancel cache
             the job digest, the action cache and placement
  answers    get pin unpin list prune share judge
             the answer store: same question → same answer, pinned
  cpu        list
             a remote session on a peer (srv/cpu): a leased PTY job

CONFIGURATION                           set here, or in the config / the environment
  CODEX_PATH        <dirs>              the script search path (`:`-separated)
  CODEX_STARTUP     <file>              the startup file (else init.codex, startup.codex)
  CODEX_HISTORY     <file>              the REPL history file (else <home>/history.codex)
  CODEX_COLOR       auto|always|never   colour for the help and errors
  CODEX_HOME        <dir>               the codex home: where the history file lands
  CODEX_CLI_MODE    repl | tui | help   the default for a bare `codex` (config: cli.mode)
  CODEX_STATE_DIR   <path>              the state root (flag: --root)
  NO_COLOR          anything            no colour (also off when stdout is not a TTY)

  codex help <domain>      one domain in full
  codex help all           every command, including tooling and advanced verbs
"##;

fn codex(home: &Path, args: &[&str]) -> (bool, i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run codex");
    (
        output.status.success(),
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn codex_env(home: &Path, args: &[&str], extra: &[(&str, &str)]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    for (key, value) in extra {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

fn lines_width_ok(text: &str) -> Option<(usize, String)> {
    for line in text.lines() {
        if line.chars().count() > 96 {
            return Some((line.chars().count(), line.to_string()));
        }
    }
    None
}

// ---------- acceptance 1: the root page

#[test]
fn root_help_prints_the_designed_root_page() {
    let home = tempfile::tempdir().expect("tempdir");
    let (ok, code, out, err) = codex(home.path(), &["--help"]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out, ROOT_PAGE);
    let (ok, _, help, _) = codex(home.path(), &["help"]);
    assert!(ok);
    assert_eq!(help, ROOT_PAGE, "`codex help` is the root page");
    // the blocks the design names
    for needle in [
        "SURFACES",
        "DOMAINS",
        "CONFIGURATION",
        "OPTIONS",
        "REPL COMMANDS",
        "the eval REPL",
        "codex help <domain>",
        "codex help all",
        // T202: the root page documents the flags and the REPL environment
        "-e, --eval <expr>",
        "--no-startup",
        "--check [file]",
        "CODEX_PATH",
        "CODEX_STARTUP",
        "CODEX_HISTORY",
        "CODEX_HOME",
        ":type <expr>",
        ":load <file>",
    ] {
        assert!(out.contains(needle), "{needle} missing");
    }
    for domain in [
        "graph", "act", "machine", "config", "net", "daemon", "trust",
    ] {
        assert!(
            out.contains(&format!("  {domain}")),
            "{domain} missing from the root page"
        );
    }
    // no old top-level shortcut verbs appear in the standard help
    for old in [
        "  get  ",
        "  tree  ",
        "  pkg  ",
        "  intent  ",
        "  toolchain  ",
        "  container  ",
        "  provider  ",
        "  service  ",
        "  mount  ",
        "  unmount  ",
        "  dispatch  ",
        "  secret  ",
        "  agents  ",
        "  audit  ",
        "  elevated  ",
        "  seed  ",
        "  switches  ",
        "  embed  ",
    ] {
        assert!(
            !out.contains(old),
            "old name {old:?} must not appear in the root page"
        );
    }
    assert!(lines_width_ok(&out).is_none(), "{:?}", lines_width_ok(&out));
}

// ---------- acceptance 2: help <domain> == <domain> --help

#[test]
fn domain_pages_are_identical_through_both_spellings() {
    let home = tempfile::tempdir().expect("tempdir");
    for domain in [
        "graph", "act", "machine", "config", "net", "daemon", "trust",
    ] {
        let (ok, code, via_help, err) = codex(home.path(), &["help", domain]);
        assert!(ok, "{domain}: {err}");
        assert_eq!(code, 0);
        let (ok, code, via_flag, _) = codex(home.path(), &[domain, "--help"]);
        assert!(ok);
        assert_eq!(code, 0);
        assert_eq!(
            via_help, via_flag,
            "{domain}: `help {domain}` and `{domain} --help` differ"
        );
        assert!(
            via_help.starts_with(&format!("codex {domain} — ")),
            "{domain} tagline: {via_help}"
        );
        assert!(via_help.contains("USAGE"), "{domain}: no USAGE block");
        assert!(via_help.contains("EXAMPLES"), "{domain}: no EXAMPLES block");
        assert!(
            via_help.contains("Reference: §"),
            "{domain}: no Reference footer"
        );
        assert!(
            lines_width_ok(&via_help).is_none(),
            "{domain}: {:?}",
            lines_width_ok(&via_help)
        );
        // `codex <domain>` with no verb: the page on stdout, exit 2
        let (ok, code, bare, _) = codex(home.path(), &[domain]);
        assert!(!ok);
        assert_eq!(code, 2, "{domain} alone must be a usage error");
        assert_eq!(bare, via_help, "{domain} alone prints the domain page");
    }
}

// ---------- acceptance 3: help all

#[test]
fn help_all_lists_every_new_path_including_hidden_tooling() {
    let home = tempfile::tempdir().expect("tempdir");
    let (ok, code, out, err) = codex(home.path(), &["help", "all"]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    for needle in [
        "codex i",
        "codex eval",
        "codex script",
        "codex session",
        "codex mcp",
        "codex graph get",
        "codex graph seed check",
        "codex graph switches derive",
        "codex graph embed",
        "codex act plan",
        "codex act slot resolve",
        "codex act contract status",
        "codex machine packages search",
        "codex machine tools cards",
        "codex machine devenv tree",
        "codex machine containers ps",
        "codex machine providers list",
        "codex config env",
        "codex config theme check",
        "codex config fonts install",
        "codex net grant",
        "codex net share create",
        "codex net mount",
        "codex net unmount",
        "codex net dispatch",
        "codex daemon install",
        "codex daemon status",
        "codex daemon run",
        "codex daemon unit",
        "codex daemon journal",
        "codex daemon job list",
        "codex daemon cron next",
        "codex trust secret list",
        "codex trust agents init",
        "codex trust audit",
        "codex trust elevated exec",
    ] {
        assert!(out.contains(needle), "{needle} missing from help all");
    }
    // every line is `codex <path> … — <one-liner>` and nothing is hidden from it
    let mut checked = 0;
    for line in out.lines() {
        let path = line.split(" — ").next().expect("one-liner");
        let path = path.split("  ").next().expect("path column");
        assert!(path.starts_with("codex "), "line: {line}");
        checked += 1;
    }
    assert!(
        checked > 150,
        "help all should list every command: {checked}"
    );
    assert_eq!(out.lines().count(), checked);
    // the screens: no milestone tags, no order ids, no § marks in the abouts
    for line in out.lines() {
        let about = line.split(" — ").nth(1).unwrap_or("");
        assert!(!about.contains('§'), "{line}");
        assert!(!about.contains("ORD-"), "{line}");
        assert!(!about.contains(" M5."), "{line}");
        assert!(!about.contains("(T1"), "{line}");
        assert!(!about.ends_with('.'), "trailing period: {line}");
    }
}

// ---------- acceptance 4: every registry path answers --help with exit 0

#[test]
fn every_path_in_help_all_answers_help_with_exit_0() {
    let home = tempfile::tempdir().expect("tempdir");
    let (_, _, all, _) = codex(home.path(), &["help", "all"]);
    let mut checked = 0;
    for line in all.lines() {
        let head = line.split(" — ").next().expect("head").trim_end();
        let words: Vec<&str> = head.split(' ').skip(1).collect(); // skip "codex"
        if words.is_empty() {
            continue;
        }
        let mut args: Vec<&str> = words.clone();
        args.push("--help");
        let (ok, code, out, err) = codex(home.path(), &args);
        assert!(
            ok && code == 0,
            "{} --help failed: {out}{err}",
            words.join(" ")
        );
        assert!(
            !out.is_empty(),
            "{} --help printed nothing",
            words.join(" ")
        );
        checked += 1;
    }
    assert!(checked > 150, "checked {checked}");
}

// ---------- acceptance 5: old invocations through the aliases

#[test]
fn old_top_level_invocations_still_work() {
    let home = tempfile::tempdir().expect("tempdir");
    let (ok, code, out, err) = codex(home.path(), &["get", "env.PATH"]);
    assert!(ok && code == 0, "{out}{err}");
    assert!(!out.is_empty());
    for args in [
        vec!["pkg", "search", "--help"],
        vec!["intent", "list", "--help"],
        vec!["contract", "status", "--help"],
        vec!["service", "status", "--help"],
        vec!["mount", "--help"],
        vec!["dev", "tree", "--help"],
    ] {
        let (ok, code, out, err) = codex(home.path(), &args);
        assert!(ok && code == 0, "{args:?}: {out}{err}");
        assert!(!out.is_empty(), "{args:?}");
    }
    // `codex plan "install jq"` is `graph plan`: the skeleton on stdout
    let (ok, code, out, err) = codex(home.path(), &["plan", "install jq"]);
    assert!(ok && code == 0, "{out}{err}");
    assert!(out.contains("skeleton: install jq"), "{out}");
    // `codex job list` (the job store, empty in the temp home)
    let (_, code, _out, err) = codex(home.path(), &["job", "list"]);
    assert!(
        code != 2,
        "old `job list` must be accepted, got exit {code}: {err}"
    );
    // `codex secret list` reaches the vault command (no vault in the temp home: a validation line)
    let (_, code, _out, err) = codex(home.path(), &["secret", "list"]);
    assert!(code != 2, "old `secret list` must be accepted: {err}");
    assert!(err.contains("E_VALIDATION") || err.is_empty(), "{err}");
}

// ---------- acceptance 6: the new paths work

#[test]
fn new_domain_paths_run_and_help() {
    let home = tempfile::tempdir().expect("tempdir");
    let (ok, code, out, err) = codex(home.path(), &["graph", "get", "env.PATH"]);
    assert!(ok && code == 0, "{out}{err}");
    assert!(!out.is_empty());
    let (ok, code, out, err) = codex(home.path(), &["graph", "plan", "install jq"]);
    assert!(ok && code == 0, "{out}{err}");
    assert!(out.contains("skeleton: install jq"), "{out}");
    let (ok, code, out, err) = codex(home.path(), &["act", "list"]);
    assert!(ok && code == 0, "{out}{err}");
    assert_eq!(out.trim(), "no intents");
    for args in [
        vec!["machine", "packages", "search", "--help"],
        vec!["machine", "devenv", "tree", "--help"],
        vec!["config", "env", "--help"],
        vec!["net", "mount", "--help"],
        vec!["daemon", "status", "--help"],
    ] {
        let (ok, code, out, err) = codex(home.path(), &args);
        assert!(ok && code == 0, "{args:?}: {out}{err}");
        assert!(
            out.contains(&format!(
                "Usage: codex {}",
                args[..args.len() - 1].join(" ")
            )),
            "{args:?} usage: {out}"
        );
    }
    // the new-path leaf carries the registry about and the Reference footer
    let (_, _, out, _) = codex(home.path(), &["machine", "packages", "search", "--help"]);
    assert!(
        out.starts_with("Search the catalogue store over name, summary, tags"),
        "{out}"
    );
    assert!(out.contains("Reference: §13 packages"), "{out}");
    // CONFIGURATION on a leaf that takes a mapped shared option (daemon status: --system/--print/--manager)
    let (_, _, out, _) = codex(home.path(), &["daemon", "status", "--help"]);
    assert!(out.contains("CONFIGURATION"), "{out}");
    assert!(out.contains("--system"), "{out}");
    // and none on graph get (nothing shared applies)
    let (_, _, out, _) = codex(home.path(), &["graph", "get", "--help"]);
    assert!(!out.contains("CONFIGURATION"), "{out}");
    // `codex trust secret list` reaches the vault
    let (_, code, _out, err) = codex(home.path(), &["trust", "secret", "list"]);
    assert!(code != 2, "{err}");
    assert!(err.contains("E_VALIDATION"), "{err}");
}

// ---------- acceptance 7: screens on the pages themselves

#[test]
fn pages_carry_no_section_marks_or_milestone_tags_in_abouts() {
    let home = tempfile::tempdir().expect("tempdir");
    for domain in [
        "graph", "act", "machine", "config", "net", "daemon", "trust",
    ] {
        let (_, _, page, _) = codex(home.path(), &["help", domain]);
        let about_col = page
            .lines()
            .filter(|line| {
                line.starts_with("  ") && !line.starts_with("   ") && line.contains("  ")
            })
            .count();
        assert!(about_col > 0, "{domain}: no verb rows");
        // § appears only on the Reference footer line
        for line in page.lines() {
            if line.contains('§') {
                assert!(line.starts_with("Reference: "), "{domain}: {line}");
            }
            assert!(!line.contains("ORD-"), "{domain}: {line}");
            assert!(!line.contains(" (M"), "{domain}: {line}");
        }
    }
}

// ---------- acceptance 8: colour

#[test]
fn colour_is_opt_in_off_for_no_color_and_plain_on_a_pipe() {
    let home = tempfile::tempdir().expect("tempdir");
    // NO_COLOR=1: no ESC bytes at all
    let (code, out) = codex_env(home.path(), &["--help"], &[("NO_COLOR", "1")]);
    assert_eq!(code, 0);
    assert!(!out.contains(''), "NO_COLOR output carries ESC bytes");
    // ordinary run on a pipe: plain text, no ESC
    let (code, out) = codex_env(home.path(), &["--help"], &[]);
    assert_eq!(code, 0);
    assert!(!out.contains(''), "a piped run must be plain");
    // --color always: the accent SGR (256) and bold on the root page
    let (code, out) = codex_env(home.path(), &["--color", "always", "--help"], &[]);
    assert_eq!(code, 0);
    assert!(out.contains("\x1b[38;5;147m"), "no accent SGR: {out:?}");
    assert!(out.contains("\x1b[1m"), "no bold SGR");
    // truecolor terminal: the accent is the exact #b3a6ff (brand lavender)
    let (code, out) = codex_env(
        home.path(),
        &["--color=always", "--help"],
        &[("COLORTERM", "truecolor")],
    );
    assert_eq!(code, 0);
    assert!(
        out.contains("\x1b[38;2;179;166;255m"),
        "no truecolor accent"
    );
    // NO_COLOR wins over --color always? No: the flag is explicit; NO_COLOR applies to auto only
    let (code, out) = codex_env(
        home.path(),
        &["--color", "always", "--help"],
        &[("NO_COLOR", "1")],
    );
    assert_eq!(code, 0);
    assert!(out.contains("\x1b["), "--color always is explicit");
    // a domain page colours too
    let (code, out) = codex_env(home.path(), &["--color", "always", "help", "graph"], &[]);
    assert_eq!(code, 0);
    assert!(out.contains("\x1b[1m"), "domain page has no bold");
    // --color never: plain even with a colour-rich environment
    let (code, out) = codex_env(
        home.path(),
        &["--color", "never", "--help"],
        &[("COLORTERM", "truecolor")],
    );
    assert_eq!(code, 0);
    assert!(!out.contains(''));
}
