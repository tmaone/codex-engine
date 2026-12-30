//! T135 hermetic ctx tests: the session store (`session.json`, modes, persistence), the `ctx`
//! domain (cwd/loc/prev/stack/aliases/imports/history), the verbs' state transitions, the §7.10
//! resolution order (alias -> loc-relative -> unique prefix -> E_AMBIGUOUS) and the user alias
//! table read from `<config_home>/config.toml`.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_graph::{
    Graph, HISTORY_CAP, Host, Platform, ResolutionMethod, SessionState, SessionStore, cd, import,
    popd, pushd, resolve_get_argument,
};
use codex_proto::{CellPath, DataValue, ErrorCode, Facet, parse_path};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    state: PathBuf,
    dir_a: PathBuf,
    dir_b: PathBuf,
    host: Host,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let state = dir.path().join("state");
        let dir_a = dir.path().join("dirA");
        let dir_b = dir.path().join("dirB");
        for path in [&home, &dir_a, &dir_b] {
            fs::create_dir_all(path).expect("fixture dir");
        }
        let host = Host::new(Platform::MacOs, &home)
            .with_var("CODEX_STATE_DIR", state.display().to_string())
            .with_uid("501")
            .with_var("PATH", "/usr/bin:/bin")
            .with_var("PWD", home.display().to_string());
        Self {
            _dir: dir,
            home,
            state,
            dir_a,
            dir_b,
            host,
        }
    }

    fn store(&self) -> SessionStore {
        SessionStore::for_host(&self.host)
    }

    fn graph(&self) -> Graph {
        Graph::with_host(self.host.clone())
    }
}

fn value(cell: &codex_proto::Cell) -> &DataValue {
    cell.facet_value(Facet::Value).unwrap_or(&cell.value)
}

fn path_value(cell: &codex_proto::Cell) -> PathBuf {
    match value(cell) {
        DataValue::Path(path) => path.clone(),
        other => panic!("expected a path, got {other:?}"),
    }
}

fn text_value(cell: &codex_proto::Cell) -> String {
    match value(cell) {
        DataValue::Str(text) => text.clone(),
        other => panic!("expected a string, got {other:?}"),
    }
}

fn ctx(path: &str) -> CellPath {
    parse_path(path).expect("valid path")
}

#[test]
fn defaults_session_file_modes_and_persistence() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let state = store.load().expect("defaults");
    assert_eq!(PathBuf::from(&state.cwd), fixture.home);
    assert_eq!(PathBuf::from(&state.loc), fixture.home);
    assert_eq!(state.prev, None);
    assert!(state.stack.is_empty());
    assert!(state.aliases.is_empty());
    assert!(state.imports.is_empty());
    assert!(state.history.is_empty());
    assert!(!store.session_path().exists(), "loading does not write");

    let graph = fixture.graph();
    let cwd = graph.resolve(&ctx("ctx.cwd")).expect("ctx.cwd");
    assert_eq!(path_value(&cwd), fixture.home);
    let loc = graph.resolve(&ctx("ctx.loc")).expect("ctx.loc");
    assert_eq!(path_value(&loc), fixture.home);
    let prev = graph.resolve(&ctx("ctx.prev")).expect("ctx.prev");
    assert_eq!(*value(&prev), DataValue::Null);
    let stack = graph.resolve(&ctx("ctx.stack")).expect("ctx.stack");
    assert_eq!(*value(&stack), DataValue::List(Vec::new()));
    let history = graph.resolve(&ctx("ctx.history")).expect("ctx.history");
    assert_eq!(*value(&history), DataValue::List(Vec::new()));

    let mut state = store.load().expect("load");
    cd(
        &store,
        &mut state,
        Some(&fixture.dir_a.display().to_string()),
    )
    .expect("cd");
    store.save(&state).expect("save");
    let path = store.session_path();
    assert_eq!(path, fixture.state.join("session.json"));
    let file_mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
    let dir_mode = fs::metadata(&fixture.state)
        .expect("state meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(file_mode, 0o600, "session.json must be 0600");
    assert_eq!(dir_mode, 0o700, "state dir must be 0700");

    // A second store over the same state observes the persisted state.
    let second = SessionStore::for_host(&fixture.host);
    let reloaded = second.load().expect("reload");
    assert_eq!(reloaded, state);
    assert_eq!(PathBuf::from(&reloaded.cwd), fixture.dir_a);
    assert_eq!(PathBuf::from(&reloaded.loc), fixture.dir_a);
    assert_eq!(
        reloaded.prev.as_deref(),
        Some(fixture.home.to_string_lossy().as_ref())
    );
    assert_eq!(reloaded.history.len(), 1);
    assert_eq!(reloaded.history[0].via, "cd");
}

#[test]
fn cd_moves_cwd_prev_and_history_and_cd_dash_returns() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");

    cd(
        &store,
        &mut state,
        Some(&fixture.dir_a.display().to_string()),
    )
    .expect("cd A");
    assert_eq!(PathBuf::from(&state.cwd), fixture.dir_a);
    assert_eq!(PathBuf::from(&state.loc), fixture.dir_a);
    assert_eq!(
        state.prev.as_deref(),
        Some(fixture.home.to_string_lossy().as_ref())
    );
    assert_eq!(state.history.len(), 1);
    assert_eq!(state.history[0].path, fixture.dir_a.display().to_string());
    assert_eq!(state.history[0].via, "cd");
    assert!(state.history[0].ts.ends_with('Z'));
    assert!(state.history[0].ts.contains('T'));

    cd(
        &store,
        &mut state,
        Some(&fixture.dir_b.display().to_string()),
    )
    .expect("cd B");
    assert_eq!(PathBuf::from(&state.cwd), fixture.dir_b);
    assert_eq!(
        state.prev.as_deref(),
        Some(fixture.dir_a.to_string_lossy().as_ref())
    );
    assert_eq!(state.history.len(), 2);
    assert_eq!(state.history[0].path, fixture.dir_b.display().to_string());
    assert_eq!(state.history[1].path, fixture.dir_a.display().to_string());

    cd(&store, &mut state, Some("-")).expect("cd -");
    assert_eq!(PathBuf::from(&state.cwd), fixture.dir_a);
    assert_eq!(PathBuf::from(&state.loc), fixture.dir_a);
    assert_eq!(
        state.prev.as_deref(),
        Some(fixture.dir_b.to_string_lossy().as_ref())
    );
    assert_eq!(state.history[0].path, fixture.dir_a.display().to_string());

    // `cd` with no argument goes to $HOME.
    cd(&store, &mut state, None).expect("cd home");
    assert_eq!(PathBuf::from(&state.cwd), fixture.home);
    assert_eq!(PathBuf::from(&state.loc), fixture.home);

    // `cd -` with no previous location is a typed validation error.
    let mut fresh = SessionState::default_for(&fixture.home);
    let error = cd(&store, &mut fresh, Some("-")).expect_err("no prev");
    assert_eq!(error.code(), ErrorCode::Validation);

    // A missing directory is E_NOT_FOUND; a file is not a directory.
    let error =
        cd(&store, &mut state, Some("/no/such/directory/codex-t135")).expect_err("missing dir");
    assert_eq!(error.code(), ErrorCode::NotFound);
    let file = fixture.dir_a.join("file.txt");
    fs::write(&file, "x").expect("file");
    let error = cd(&store, &mut state, Some(&file.display().to_string())).expect_err("file");
    assert_eq!(error.code(), ErrorCode::Validation);
}

#[test]
fn cd_graph_location_sets_loc_only_and_keeps_cwd() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");
    cd(
        &store,
        &mut state,
        Some(&fixture.dir_a.display().to_string()),
    )
    .expect("cd A");
    let cwd_before = state.cwd.clone();
    cd(&store, &mut state, Some("sys.devices")).expect("cd graph");
    assert_eq!(state.loc, "sys.devices");
    assert_eq!(state.cwd, cwd_before);
    assert_eq!(
        state.prev.as_deref(),
        Some(fixture.dir_a.to_string_lossy().as_ref())
    );
    assert_eq!(state.history[0].path, "sys.devices");
    assert_eq!(state.history[0].via, "cd");

    store.save(&state).expect("save");
    let graph = fixture.graph();
    let loc = graph.resolve(&ctx("ctx.loc")).expect("loc");
    assert_eq!(text_value(&loc), "sys.devices");
    assert_eq!(
        loc.facet_value(Facet::Type),
        Some(&DataValue::Str("CellPath".to_string()))
    );
    let cwd = graph.resolve(&ctx("ctx.cwd")).expect("cwd");
    assert_eq!(path_value(&cwd), fixture.dir_a);
}

#[test]
fn pushd_popd_stack_and_empty_error() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");
    pushd(&store, &mut state, &fixture.dir_a.display().to_string()).expect("pushd A");
    assert_eq!(PathBuf::from(&state.cwd), fixture.dir_a);
    assert_eq!(state.stack, vec![fixture.home.display().to_string()]);
    assert_eq!(state.history[0].via, "pushd");
    pushd(&store, &mut state, "sys.devices").expect("pushd graph");
    assert_eq!(state.loc, "sys.devices");
    assert_eq!(
        state.stack,
        vec![
            fixture.home.display().to_string(),
            fixture.dir_a.display().to_string()
        ]
    );
    assert_eq!(state.cwd, fixture.dir_a.display().to_string());

    popd(&store, &mut state).expect("popd graph");
    assert_eq!(PathBuf::from(&state.loc), fixture.dir_a);
    assert_eq!(state.stack.len(), 1);
    popd(&store, &mut state).expect("popd home");
    assert_eq!(PathBuf::from(&state.loc), fixture.home);
    assert!(state.stack.is_empty());
    let error = popd(&store, &mut state).expect_err("empty stack");
    assert_eq!(error.code(), ErrorCode::Validation);
    assert!(error.to_payload().message.contains("stack is empty"));
}

#[test]
fn import_binds_session_alias_with_scope_and_by_and_records_history() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");
    let bound = import(&store, &mut state, "shell.default", Some("fish")).expect("import");
    assert_eq!(bound, "fish");
    assert_eq!(
        state.aliases.get("fish").map(String::as_str),
        Some("shell.default")
    );
    assert_eq!(
        state.imports.get("fish").map(String::as_str),
        Some("shell.default")
    );
    assert_eq!(state.history[0].via, "import");
    assert_eq!(state.history[0].path, "shell.default");
    store.save(&state).expect("save");

    let graph = fixture.graph();
    let alias = graph.resolve(&ctx("ctx.aliases.fish")).expect("alias cell");
    assert_eq!(text_value(&alias), "shell.default");
    assert_eq!(
        alias.facet_value(Facet::Scope),
        Some(&DataValue::Str("session".to_string()))
    );
    assert_eq!(
        alias.facet_value(Facet::By),
        Some(&DataValue::Str("501".to_string()))
    );
    let imported = graph
        .resolve(&ctx("ctx.imports.fish"))
        .expect("import cell");
    assert_eq!(text_value(&imported), "shell.default");
    assert_eq!(
        imported.facet_value(Facet::Ext),
        Some(&DataValue::Str("import".to_string()))
    );

    // Dotted alias names are allowed; re-import rebinds and records.
    let bound = import(&store, &mut state, "sys.devices", Some("hw.dev")).expect("dotted");
    assert_eq!(bound, "hw.dev");
    assert_eq!(
        state.aliases.get("hw.dev").map(String::as_str),
        Some("sys.devices")
    );
    let bound = import(&store, &mut state, "shell.valid", Some("hw.dev")).expect("rebind");
    assert_eq!(bound, "hw.dev");
    assert_eq!(
        state.aliases.get("hw.dev").map(String::as_str),
        Some("shell.valid")
    );
    assert_eq!(state.history[0].path, "shell.valid");
    assert_eq!(state.history[0].via, "import");

    // Default alias = the last segment (quoted key included).
    let bound = import(&store, &mut state, "env.PATH", None).expect("default alias");
    assert_eq!(bound, "PATH");
    store.save(&state).expect("save");

    let resolved = resolve_get_argument(&graph, "fish").expect("alias resolution");
    assert_eq!(resolved.method, ResolutionMethod::Alias);
    assert_eq!(resolved.path.to_string(), "shell.default");
    let resolved = resolve_get_argument(&graph, "hw.dev").expect("dotted alias");
    assert_eq!(resolved.method, ResolutionMethod::Alias);
    assert_eq!(resolved.path.to_string(), "shell.valid");
    let resolved = resolve_get_argument(&graph, "fish.valid").expect("alias suffix");
    assert_eq!(resolved.method, ResolutionMethod::Alias);
    assert_eq!(resolved.path.to_string(), "shell.default.valid");
}

#[test]
fn user_aliases_come_from_config_toml_scope_user_and_session_wins() {
    let fixture = Fixture::new();
    let config_path = fixture.home.join(".config/codex/config.toml");
    fs::create_dir_all(config_path.parent().expect("config dir")).expect("config dir");
    fs::write(
        &config_path,
        "[aliases]\nfish = \"shell.default\"\n\"other.name\" = \"sys.devices\"\n\n[aliases.nested]\npath = \"env.PATH\"\n",
    )
    .expect("config");
    let store = fixture.store();
    let user_aliases = store.user_aliases().expect("user aliases");
    assert_eq!(
        user_aliases,
        BTreeMap::from([
            ("fish".to_string(), "shell.default".to_string()),
            ("nested".to_string(), "env.PATH".to_string()),
            ("other.name".to_string(), "sys.devices".to_string()),
        ])
    );
    let graph = fixture.graph();
    let alias = graph.resolve(&ctx("ctx.aliases.fish")).expect("user alias");
    assert_eq!(text_value(&alias), "shell.default");
    assert_eq!(
        alias.facet_value(Facet::Scope),
        Some(&DataValue::Str("user".to_string()))
    );
    assert_eq!(
        alias.facet_value(Facet::By),
        Some(&DataValue::Str("501".to_string()))
    );
    assert_eq!(alias.facet_value(Facet::Ext), None);

    let resolved = resolve_get_argument(&graph, "other.name").expect("user dotted alias");
    assert_eq!(resolved.method, ResolutionMethod::Alias);
    assert_eq!(resolved.path.to_string(), "sys.devices");

    // A session import with the same name overrides the user alias.
    let mut state = store.load().expect("load");
    import(&store, &mut state, "shell.valid", Some("fish")).expect("import");
    store.save(&state).expect("save");
    let alias = graph
        .resolve(&ctx("ctx.aliases.fish"))
        .expect("session alias");
    assert_eq!(text_value(&alias), "shell.valid");
    assert_eq!(
        alias.facet_value(Facet::Scope),
        Some(&DataValue::Str("session".to_string()))
    );
}

#[test]
fn resolution_order_alias_then_loc_relative_then_unique_prefix_then_ambiguous() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");
    import(&store, &mut state, "shell.default", Some("fish")).expect("import");

    // Loc is an fs path: relative names resolve under ctx.cwd when they exist there.
    cd(
        &store,
        &mut state,
        Some(&fixture.dir_a.display().to_string()),
    )
    .expect("cd A");
    let note = fixture.dir_a.join("note.txt");
    fs::write(&note, "note").expect("note");
    store.save(&state).expect("save");
    let graph = fixture.graph();

    // 1. Alias wins over loc-relative and prefix.
    let resolved = resolve_get_argument(&graph, "fish").expect("alias");
    assert_eq!(resolved.method, ResolutionMethod::Alias);
    assert_eq!(resolved.path.to_string(), "shell.default");

    // 2. Loc-relative fs file.
    let resolved = resolve_get_argument(&graph, "note.txt").expect("loc relative");
    assert_eq!(resolved.method, ResolutionMethod::Relative);
    assert_eq!(
        resolved.path.to_string(),
        format!("fs.\"{}\"", note.display())
    );

    // 2b. Loc-relative graph node: cd shell, then `default` -> shell.default.
    cd(&store, &mut state, Some("shell")).expect("cd shell");
    store.save(&state).expect("save");
    let resolved = resolve_get_argument(&graph, "default").expect("loc relative graph");
    assert_eq!(resolved.method, ResolutionMethod::Relative);
    assert_eq!(resolved.path.to_string(), "shell.default");
    assert!(graph.resolve(&resolved.path).is_ok());

    // 3. Unique prefix of a known cell path binds and records `via = "get"` in history.
    let resolved = resolve_get_argument(&graph, "ctx.cw").expect("unique prefix");
    assert_eq!(resolved.method, ResolutionMethod::Prefix);
    assert_eq!(resolved.path.to_string(), "ctx.cwd");
    let after = store.load().expect("reload");
    assert_eq!(after.history[0].path, "ctx.cwd");
    assert_eq!(after.history[0].via, "get");

    // 4. More than one match -> E_AMBIGUOUS with candidates in the hint.
    let error = resolve_get_argument(&graph, "env.P").expect_err("ambiguous");
    assert_eq!(error.code(), ErrorCode::Ambiguous);
    let payload = error.to_payload();
    let hint = payload.hint.unwrap_or_default();
    assert!(hint.contains("env.PATH"), "{hint}");
    assert!(hint.contains("env.PWD"), "{hint}");

    // History is a suggestion, never a meaning: a recorded path does not bind a name.
    let mut with_history = store.load().expect("load");
    with_history.push_history(
        fixture.dir_b.display().to_string(),
        "cd",
        "2026-01-01T00:00:00Z",
    );
    store.save(&with_history).expect("save");
    let resolved = resolve_get_argument(&graph, "dirB").expect("name stays unbound");
    assert_ne!(
        resolved.path.to_string(),
        format!("fs.\"{}\"", fixture.dir_b.display())
    );
    assert!(graph.resolve(&resolved.path).is_err());
}

#[test]
fn history_is_bounded_newest_first_and_exposes_count() {
    let fixture = Fixture::new();
    let store = fixture.store();
    let mut state = store.load().expect("load");
    for index in 0..(HISTORY_CAP + 5) {
        state.push_history(
            format!("/tmp/t135-entry-{index}"),
            "cd",
            "2026-01-01T00:00:00Z",
        );
    }
    store.save(&state).expect("save");
    let graph = fixture.graph();
    let history = graph.resolve(&ctx("ctx.history")).expect("history");
    let DataValue::List(items) = value(&history) else {
        panic!("history is not a list");
    };
    assert_eq!(items.len(), HISTORY_CAP);
    let DataValue::Map(first) = &items[0] else {
        panic!("entry is not a map");
    };
    assert_eq!(
        first.get("path"),
        Some(&DataValue::Str(format!(
            "/tmp/t135-entry-{}",
            HISTORY_CAP + 4
        )))
    );
    assert_eq!(first.get("via"), Some(&DataValue::Str("cd".to_string())));
    assert_eq!(
        first.get("ts"),
        Some(&DataValue::Str("2026-01-01T00:00:00Z".to_string()))
    );
    assert_eq!(
        history.facet_value(Facet::Children),
        Some(&DataValue::Int(HISTORY_CAP as i64))
    );
    let facets = graph
        .facets(&ctx("ctx.history"), &[Facet::Children, Facet::Recent])
        .expect("facets");
    assert_eq!(
        facets.value(Facet::Children),
        Some(&DataValue::Int(HISTORY_CAP as i64))
    );
    let entry = graph.resolve(&ctx("ctx.history[0]")).expect("entry 0");
    let entry_value = value(&entry);
    let DataValue::Map(map) = entry_value else {
        panic!("entry cell value is not a map");
    };
    assert_eq!(map.keys().count(), 3);

    // History entries beyond the cap are not resolvable; an optional one is null.
    let error = graph
        .resolve(&ctx(&format!("ctx.history[{HISTORY_CAP}]")))
        .expect_err("out of range");
    assert_eq!(error.code(), ErrorCode::NotFound);
    let missing = graph
        .resolve(&ctx(&format!("ctx.history[{HISTORY_CAP}]?")))
        .expect("optional missing");
    assert_eq!(*value(&missing), DataValue::Null);
    assert_eq!(
        graph
            .resolve(&ctx("ctx.history[0].path"))
            .expect("leaf")
            .value,
        DataValue::Str(format!("/tmp/t135-entry-{}", HISTORY_CAP + 4))
    );
}

#[test]
fn store_uses_platform_default_when_env_is_absent_and_refuses_symlink() {
    let fixture = Fixture::new();
    let host = Host::new(Platform::Linux, &fixture.home).with_uid("502");
    let store = SessionStore::for_host(&host);
    assert!(
        store.state_root().starts_with(&fixture.home),
        "default state root lives under HOME: {}",
        store.state_root().display()
    );
    assert_eq!(store.uid(), "502");
    assert_eq!(store.home(), fixture.home.as_path());

    let real = fixture.dir_a.join("real.json");
    fs::write(&real, "{}").expect("real");
    fs::create_dir_all(&fixture.state).expect("state");
    std::os::unix::fs::symlink(&real, fixture.state.join("session.json")).expect("symlink");
    let store = fixture.store();
    let error = store.load().expect_err("symlink refused");
    assert_eq!(error.code(), ErrorCode::UnsafePath);
}

#[test]
fn issue_path_helper_keeps_fs_shapes() {
    // `fs."…"` paths produced by the resolver round-trip through the path parser.
    let path = Path::new("/tmp/t135 with space");
    let text = format!("fs.\"{}\"", path.display());
    let parsed = parse_path(&text).expect("parsed");
    assert_eq!(parsed.to_string(), text);
}
