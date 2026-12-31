//! M5 acceptance 4: the zsh/bash shell adapters parse an rc file, plan byte-exact splices and
//! round-trip (a value changed and changed back restores the original bytes; a statement added and
//! removed restores them too).

use codex_formats::bash::{
    ShellDocument, StatementKind, bash_load_order, plan_alias, plan_remove, plan_set,
    resolve_range, splice, validate,
};
use codex_formats::{BashAdapter, ZshAdapter, default_shells, env_config_surfaces, zsh_load_order};

const FIXTURE: &[u8] =
    b"# my bashrc\nexport EDITOR=vi\nalias ll='ls -la'\n\nfpath_add() {\n  echo hi\n}\n";

#[test]
fn bash_and_zsh_parse_an_rc_file_into_statements_with_ranges() {
    let doc = ShellDocument::parse(FIXTURE).expect("parse");
    let kinds: Vec<StatementKind> = doc.statements().iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![
            StatementKind::Comment,
            StatementKind::Export,
            StatementKind::Alias,
            StatementKind::Blank,
            StatementKind::Function,
        ]
    );
    assert_eq!(doc.value_of("EDITOR"), Some("vi"));
    assert_eq!(doc.value_of("ll"), Some("ls -la"));
    assert!(doc.has("fpath_add"));
    assert_eq!(doc.text().as_bytes(), FIXTURE);
    // the function statement spans lines 5-7 and the alias spans one line
    let alias = doc.find("ll").expect("alias");
    assert_eq!(&FIXTURE[alias.start..alias.end], b"alias ll='ls -la'\n");
    let function = doc.find("fpath_add").expect("function");
    assert_eq!(
        &FIXTURE[function.start..function.end],
        b"fpath_add() {\n  echo hi\n}\n"
    );
    // the anchor resolves to the value span of an assignment
    let anchor = codex_formats::bash::ShellAnchor {
        op: "set".to_string(),
        name: "EDITOR".to_string(),
    };
    let (start, end) = resolve_range(&doc, &anchor).expect("range");
    assert_eq!(&FIXTURE[start..end], b"vi");
    // zsh and bash both parse the same bytes
    let via_zsh = ZshAdapter.parse(FIXTURE).expect("zsh parse");
    let via_bash = BashAdapter.parse(FIXTURE).expect("bash parse");
    assert_eq!(via_zsh.value_of("EDITOR"), Some("vi"));
    assert_eq!(via_bash.value_of("ll"), Some("ls -la"));
}

#[test]
fn setting_a_variable_splices_byte_exactly_and_round_trips() {
    let doc = ShellDocument::parse(FIXTURE).expect("parse");
    let plan = plan_set(&doc, "EDITOR", "nano", true).expect("plan");
    let new = splice(FIXTURE, plan.start, plan.end, &plan.replacement).expect("splice");
    let expected =
        b"# my bashrc\nexport EDITOR=nano\nalias ll='ls -la'\n\nfpath_add() {\n  echo hi\n}\n";
    assert_eq!(
        String::from_utf8_lossy(&new),
        String::from_utf8_lossy(expected)
    );
    assert_eq!(&new[..12], b"# my bashrc\n"); // the comment is untouched
    validate(FIXTURE, &new, &plan).expect("validate");
    // the plan is a value-span splice: only `vi` (2 bytes) was replaced
    assert_eq!((plan.start, plan.end), (26, 28));
    assert_eq!(plan.replacement, "nano");

    // round-trip: parse the result and set the value back — the original bytes come back
    let doc2 = ShellDocument::parse(&new).expect("re-parse");
    let back = plan_set(&doc2, "EDITOR", "vi", true).expect("plan back");
    let restored = splice(&new, back.start, back.end, &back.replacement).expect("splice back");
    validate(&new, &restored, &back).expect("validate back");
    assert_eq!(restored, FIXTURE.to_vec());
}

#[test]
fn adding_and_removing_a_statement_round_trips() {
    let doc = ShellDocument::parse(FIXTURE).expect("parse");
    // append a new exported variable
    let plan = plan_set(&doc, "FOO", "bar", true).expect("plan append");
    let added = splice(FIXTURE, plan.start, plan.end, &plan.replacement).expect("splice");
    let text = String::from_utf8(added.clone()).expect("utf8");
    assert!(text.ends_with("export FOO=bar\n"), "{text:?}");
    assert_eq!(&added[..FIXTURE.len()], FIXTURE);
    validate(FIXTURE, &added, &plan).expect("validate append");
    // remove it again: the original bytes come back
    let doc2 = ShellDocument::parse(&added).expect("re-parse");
    let remove = plan_remove(&doc2, "FOO").expect("plan remove");
    assert_eq!(remove.replacement, "");
    let restored = splice(&added, remove.start, remove.end, &remove.replacement).expect("splice");
    assert_eq!(restored, FIXTURE.to_vec());
    validate(&added, &restored, &remove).expect("validate remove");
}

#[test]
fn aliases_replace_append_and_remove_byte_exactly() {
    let doc = ShellDocument::parse(FIXTURE).expect("parse");
    // replace an existing alias: the whole line is re-emitted, the rest of the file is untouched
    let plan = plan_alias(&doc, "ll", "git log").expect("plan alias");
    let new = splice(FIXTURE, plan.start, plan.end, &plan.replacement).expect("splice");
    let expected =
        b"# my bashrc\nexport EDITOR=vi\nalias ll='git log'\n\nfpath_add() {\n  echo hi\n}\n";
    assert_eq!(new, expected.to_vec());
    validate(FIXTURE, &new, &plan).expect("validate");
    // append a new alias and remove it again
    let plan = plan_alias(&doc, "gs", "git status").expect("plan append alias");
    let added = splice(FIXTURE, plan.start, plan.end, &plan.replacement).expect("splice");
    assert!(String::from_utf8_lossy(&added).ends_with("alias gs='git status'\n"));
    let doc2 = ShellDocument::parse(&added).expect("re-parse");
    let remove = plan_remove(&doc2, "gs").expect("remove alias");
    let restored = splice(&added, remove.start, remove.end, &remove.replacement).expect("splice");
    assert_eq!(restored, FIXTURE.to_vec());
}

#[test]
fn a_function_is_removed_as_one_block_and_a_tampered_result_is_rejected() {
    let doc = ShellDocument::parse(FIXTURE).expect("parse");
    let plan = plan_remove(&doc, "fpath_add").expect("remove function");
    let new = splice(FIXTURE, plan.start, plan.end, &plan.replacement).expect("splice");
    assert_eq!(
        new,
        b"# my bashrc\nexport EDITOR=vi\nalias ll='ls -la'\n\n".to_vec()
    );
    validate(FIXTURE, &new, &plan).expect("validate");
    // W3: a byte changed outside the anchored range fails validation
    let mut tampered = new.clone();
    tampered[2] = b'X';
    let error = validate(FIXTURE, &tampered, &plan).expect_err("tamper must fail");
    assert!(error.contains("W3"), "{error}");
    // a value with a newline is refused
    assert!(plan_set(&doc, "EDITOR", "vi\nrm -rf /", true).is_err());
    // a non-name is refused
    assert!(plan_set(&doc, "bad name", "x", true).is_err());
}

#[test]
fn zsh_and_bash_sniff_hints_and_load_orders() {
    assert!(ZshAdapter.sniff(b"setopt autocd\n", None));
    assert!(ZshAdapter.sniff(b"", Some("/home/u/.zshrc")));
    assert!(!ZshAdapter.sniff(b"shopt -s nullglob\n", Some("/home/u/.bashrc")));
    assert!(BashAdapter.sniff(b"shopt -s nullglob\n", None));
    assert!(BashAdapter.sniff(b"", Some("/home/u/.bash_profile")));
    assert!(!BashAdapter.sniff(b"setopt autocd\nautoload -Uz compinit\n", None));

    let zsh = zsh_load_order("/home/u");
    let paths: Vec<&str> = zsh.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths[0], "/etc/zsh/zshenv");
    assert_eq!(paths[1], "/home/u/.zshenv");
    assert!(paths.contains(&"/home/u/.zshrc"));
    assert!(paths.contains(&"/etc/zsh/zprofile"));
    assert!(paths.contains(&"/home/u/.zlogin"));
    assert!(paths.contains(&"/home/u/.zlogout"));
    assert!(zsh.iter().any(|f| f.login && f.path == "/home/u/.zprofile"));

    let bash = bash_load_order("/home/u");
    let paths: Vec<&str> = bash.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths[0], "/etc/profile");
    assert_eq!(paths[1], "/home/u/.bash_profile");
    assert_eq!(paths[2], "/home/u/.bash_login");
    assert_eq!(paths[3], "/home/u/.profile");
    assert_eq!(paths[4], "/home/u/.bashrc");

    let shells: Vec<String> = default_shells()
        .iter()
        .map(|s| s["name"].as_str().unwrap_or("").to_string())
        .collect();
    for name in ["fish", "zsh", "bash", "sh", "dash"] {
        assert!(shells.contains(&name.to_string()), "{shells:?}");
    }
    let surfaces: Vec<String> = env_config_surfaces("/home/u")
        .iter()
        .map(|s| s["path"].as_str().unwrap_or("").to_string())
        .collect();
    assert!(surfaces.contains(&"/etc/environment".to_string()));
    assert!(surfaces.iter().any(|s| s.contains("environment.d")));
    assert!(surfaces.contains(&"/etc/paths".to_string()));
}

#[test]
fn adapter_remove_reports_the_result_hash_of_the_removed_statement() {
    use codex_formats::{Adapter, Op};
    use codex_proto::{CellPath, DataValue};

    let adapter = BashAdapter;
    let old = b"export EDITOR=vi\nexport PAGER=less\n".to_vec();
    let doc = Adapter::parse(&adapter, &old).expect("parse");
    let cell: CellPath = "root.PAGER".parse().expect("cell");
    let patch = Adapter::plan(
        &adapter,
        &doc,
        &cell,
        Op::SetRemove,
        &DataValue::Str(String::new()),
    )
    .expect("plan remove");
    assert_eq!(patch.replacement, "");
    let range = codex_formats::resolve_range(&doc, &patch.anchor).expect("range");
    let new = codex_formats::splice(&old, range, &patch.replacement).expect("splice");
    assert_eq!(
        new, b"export EDITOR=vi\n",
        "the statement's whole line goes"
    );
    assert_eq!(
        patch.result_hash,
        *blake3::hash(&new).as_bytes(),
        "the result hash is over the spliced bytes, not the old bytes"
    );
    Adapter::validate(&adapter, &old, &new, &patch).expect("validate passes on the removal");
}
