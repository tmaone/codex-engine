//! T103 fish adapter tests: byte-exact plans, comment preservation, multi-writer warnings,
//! quoting, creation, refusals, tolerant parse, W1–W6.

use codex_formats::{
    Adapter, AnchorKind, Confidence, Document, FishAdapter, Op, Patch, Warning, content_hash,
    resolve_range, splice,
};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};

fn adapter() -> FishAdapter {
    FishAdapter::new()
}

fn path(text: &str) -> CellPath {
    parse_path(text).expect("test path parses")
}

fn list(items: &[&str]) -> DataValue {
    DataValue::List(
        items
            .iter()
            .map(|item| DataValue::Str((*item).to_string()))
            .collect(),
    )
}

fn code(err: &CodexError) -> ErrorCode {
    err.code()
}

fn message(err: &CodexError) -> String {
    err.to_payload().message
}

fn hint(err: &CodexError) -> String {
    err.to_payload().hint.unwrap_or_default()
}

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/fish/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

fn apply(adapter: &FishAdapter, old: &[u8], doc: &Document, patch: &Patch) -> Vec<u8> {
    let range = resolve_range(doc, &patch.anchor).expect("anchor resolves");
    let new = splice(old, range, &patch.replacement).expect("splice");
    adapter.validate(old, &new, patch).expect("validate passes");
    new
}

fn run(text: &str, target: &str, op: Op, v: DataValue) -> (String, Patch, Document) {
    let a = adapter();
    let doc = a.parse(text.as_bytes()).expect("parse");
    let patch = a.plan(&doc, &path(target), op, &v).expect("plan");
    let new = apply(&a, text.as_bytes(), &doc, &patch);
    (String::from_utf8(new).expect("utf8"), patch, doc)
}

fn run_ok(text: &str, target: &str, op: Op, v: DataValue) -> String {
    run(text, target, op, v).0
}

fn plan_err(text: &str, target: &str, op: Op, v: DataValue) -> CodexError {
    let a = adapter();
    let doc = a.parse(text.as_bytes()).expect("parse");
    a.plan(&doc, &path(target), op, &v)
        .expect_err("plan refuses")
}

fn others(patch: &Patch) -> Vec<String> {
    patch
        .warnings
        .iter()
        .find_map(|warning| match warning {
            Warning::MultiWriter { others } => Some(others.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn is_noop(patch: &Patch) -> bool {
    patch
        .warnings
        .iter()
        .any(|warning| matches!(warning, Warning::NoOp { .. }))
}

// ---------------------------------------------------------------------------
// the golden config: one PATH element, every other byte identical
// ---------------------------------------------------------------------------

#[test]
fn golden_set_path_element_keeps_every_other_byte() {
    let src = fixture("golden_config.fish");
    let (out, patch, _) = run(
        &src,
        "root.PATH",
        Op::Set,
        list(&["/usr/local/bin", "/opt/bin", "/bin"]),
    );
    let expected = src.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /usr/local/bin /opt/bin /bin",
    );
    assert_eq!(out, expected);
    assert_eq!(patch.anchor.kind, AnchorKind::FishSetValues);
    assert_eq!(patch.anchor.selector, "PATH");
    assert_eq!(others(&patch), vec!["line 8, col 1".to_string()]);
    // Every comment line and every non-PATH line is byte-identical.
    for (before, after) in src.lines().zip(out.lines()) {
        if before == after {
            continue;
        }
        assert_eq!(before, "set -gx PATH /usr/local/bin /usr/bin /bin");
        assert_eq!(after, "set -gx PATH /usr/local/bin /opt/bin /bin");
    }
    assert_eq!(src.lines().count(), out.lines().count());
    for line in src
        .lines()
        .filter(|line| line.trim_start().starts_with('#'))
    {
        assert!(out.contains(line), "comment lost: {line}");
    }
}

#[test]
fn golden_append_and_remove_path_element() {
    let src = fixture("golden_config.fish");
    let (out, patch, _) = run(
        &src,
        "root.PATH",
        Op::SetAppend,
        DataValue::Str("/opt/homebrew/bin".into()),
    );
    assert_eq!(
        out,
        src.replace(
            "set -gx PATH /usr/local/bin /usr/bin /bin",
            "set -gx PATH /usr/local/bin /usr/bin /bin /opt/homebrew/bin"
        )
    );
    assert_eq!(patch.anchor.kind, AnchorKind::FishSetValues);
    assert_eq!(others(&patch), vec!["line 8, col 1".to_string()]);

    let (out, patch, _) = run(
        &src,
        "root.PATH",
        Op::SetRemove,
        DataValue::Str("/usr/bin".into()),
    );
    assert_eq!(
        out,
        src.replace(
            "set -gx PATH /usr/local/bin /usr/bin /bin",
            "set -gx PATH /usr/local/bin /bin"
        )
    );
    assert_eq!(others(&patch), vec!["line 8, col 1".to_string()]);
    // Unchanged lines are exactly the other 22 lines of the fixture.
    let changed = src
        .lines()
        .zip(out.lines())
        .filter(|(before, after)| before != after)
        .count();
    assert_eq!(changed, 1);
}

#[test]
fn golden_edits_inside_blocks_and_functions() {
    let src = fixture("golden_config.fish");
    // Inside an if block: the indentation stays.
    let out = run_ok(&src, "root.LESS", Op::Set, list(&["-X"]));
    assert_eq!(
        out,
        src.replace("    set -gx LESS -R", "    set -gx LESS -X")
    );
    // The trailing comment on the LANG line survives.
    let out = run_ok(&src, "root.LANG", Op::Set, list(&["en_GB.UTF-8"]));
    assert_eq!(
        out,
        src.replace(
            "set -gx LANG en_US.UTF-8 # trailing comment on the LANG line",
            "set -gx LANG en_GB.UTF-8 # trailing comment on the LANG line"
        )
    );
    // A function block: the whole block is replaced; nothing outside it moves.
    let old_block = "function codex-refresh --description \"Refresh the cache\"\n    set -l started (date +%s)\n    echo refreshing $started\n    set -gx CODEX_REFRESHED 1\nend";
    let new_block = "function codex-refresh --description \"Refresh the cache\"\n    set -l started (date +%s)\n    echo refreshing $started\n    set -gx CODEX_REFRESHED 2\nend";
    let (out, patch, _) = run(
        &src,
        "root.codex-refresh",
        Op::Set,
        DataValue::Str(new_block.into()),
    );
    assert_eq!(out, src.replace(old_block, new_block));
    assert_eq!(patch.anchor.kind, AnchorKind::FishFunctionBlock);
    assert!(others(&patch).is_empty());
    // The abbr inside the if block.
    let (out, patch, _) = run(
        &src,
        "root.g",
        Op::Set,
        DataValue::Str("abbr --add g gst".into()),
    );
    assert_eq!(
        out,
        src.replace("    abbr --add g git", "    abbr --add g gst")
    );
    assert_eq!(patch.anchor.kind, AnchorKind::FishAbbrBlock);
}

#[test]
fn value_view_is_globals_functions_and_abbrs_only() {
    let a = adapter();
    let src = fixture("golden_config.fish");
    let doc = a.parse(src.as_bytes()).unwrap();
    assert_eq!(doc.value_at_selector("EDITOR").unwrap(), &list(&["vim"]));
    assert_eq!(
        doc.value_at_selector("LANG").unwrap(),
        &list(&["en_US.UTF-8"])
    );
    // PATH: fish_add_path prepended, then the set statement replaced the list.
    assert_eq!(
        doc.value_at_selector("PATH").unwrap(),
        &list(&["/usr/local/bin", "/usr/bin", "/bin"])
    );
    // A set inside `if status is-interactive` is global.
    assert_eq!(doc.value_at_selector("LESS").unwrap(), &list(&["-R"]));
    // abbr and function are strings.
    assert_eq!(
        doc.value_at_selector("g").unwrap(),
        &DataValue::Str("git".into())
    );
    assert!(
        doc.value_at_selector("codex-refresh")
            .unwrap()
            .as_str()
            .is_some_and(|text| text.starts_with("function codex-refresh --description"))
    );
    // A set inside a function body belongs to the function, not the file.
    assert!(doc.value_at_selector("CODEX_REFRESHED").is_err());
    assert!(doc.value_at_selector("started").is_err());

    // Quoting fixture: value decoding, --append, non-literal PATH, abbr, erased abbr.
    let src = fixture("quoting.fish");
    let doc = a.parse(src.as_bytes()).unwrap();
    assert_eq!(doc.value_at_selector("QUOTED").unwrap(), &list(&["a b"]));
    assert_eq!(
        doc.value_at_selector("SHARED").unwrap(),
        &list(&["lit eral"])
    );
    assert_eq!(
        doc.value_at_selector("LOCAL").unwrap(),
        &list(&["1", "2", "3"])
    );
    assert_eq!(
        doc.value_at_selector("APPENDED").unwrap(),
        &list(&["one", "two"])
    );
    assert!(doc.value_at_selector("PATH").is_err());
    assert_eq!(
        doc.value_at_selector("ll").unwrap(),
        &DataValue::Str("ls -l".into())
    );
    assert!(doc.value_at_selector("gone").is_err());
}

// ---------------------------------------------------------------------------
// quoting matrix and flags
// ---------------------------------------------------------------------------

#[test]
fn quoting_matrix() {
    let cases: [(&str, &str); 13] = [
        ("~", "'~'"),
        ("a b", "'a b'"),
        ("it's", "'it\\'s'"),
        ("back\\slash", "'back\\\\slash'"),
        ("$HOME", "'$HOME'"),
        ("*", "'*'"),
        ("héllo", "'héllo'"),
        ("", "''"),
        ("a/b:c@d%e+f,g-h_i.j9", "a/b:c@d%e+f,g-h_i.j9"),
        ("a(b)", "'a(b)'"),
        ("a\tb", "'a\tb'"),
        ("-rf", "-rf"),
        ("line\nbreak", "\"line\\nbreak\""),
    ];
    for (word, rendered) in cases {
        let out = run_ok(
            "set -gx V old\n",
            "root.V",
            Op::Set,
            DataValue::List(vec![DataValue::Str(word.to_string())]),
        );
        assert_eq!(out, format!("set -gx V {rendered}\n"), "word {word:?}");
    }
    // A quoted value reads back to exactly the word written.
    let a = adapter();
    let text = "set -gx V 'it\\'s' 'back\\\\slash' '$HOME' '' \"line\\nbreak\"\n";
    let doc = a.parse(text.as_bytes()).unwrap();
    assert_eq!(
        doc.value_at_selector("V").unwrap(),
        &list(&["it's", "back\\slash", "$HOME", "", "line\nbreak"])
    );
}

#[test]
fn flags_are_kept_as_written() {
    assert_eq!(
        run_ok("set -gx A 1\n", "root.A", Op::Set, list(&["2"])),
        "set -gx A 2\n"
    );
    assert_eq!(
        run_ok("set -Ux B 1\n", "root.B", Op::Set, list(&["2"])),
        "set -Ux B 2\n"
    );
    assert_eq!(
        run_ok("set -l C 1 2\n", "root.C", Op::Set, list(&["3"])),
        "set -l C 3\n"
    );
    assert_eq!(
        run_ok("set -gxU D 1\n", "root.D", Op::Set, list(&["2"])),
        "set -gxU D 2\n"
    );
    assert_eq!(
        run_ok("set -gx -- E 1\n", "root.E", Op::Set, list(&["2"])),
        "set -gx -- E 2\n"
    );
    // Clearing the list leaves the statement without values.
    assert_eq!(
        run_ok("set -gx A 1 2\n", "root.A", Op::Set, list(&[])),
        "set -gx A\n"
    );
    // += onto a value-less statement adds the first word.
    assert_eq!(
        run_ok(
            "set -gx A\n",
            "root.A",
            Op::SetAppend,
            DataValue::Str("v".into())
        ),
        "set -gx A v\n"
    );
}

// ---------------------------------------------------------------------------
// word ops: duplicates, no-ops, spacing
// ---------------------------------------------------------------------------

#[test]
fn append_and_remove_words() {
    assert_eq!(
        run_ok(
            "set -gx A a b c\n",
            "root.A",
            Op::SetAppend,
            DataValue::Str("d".into())
        ),
        "set -gx A a b c d\n"
    );
    assert_eq!(
        run_ok(
            "set -gx A a b\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("a".into())
        ),
        "set -gx A b\n"
    );
    assert_eq!(
        run_ok(
            "set -gx A a b\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("b".into())
        ),
        "set -gx A a\n"
    );
    assert_eq!(
        run_ok(
            "set -gx A only\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("only".into())
        ),
        "set -gx A\n"
    );
    // First occurrence goes.
    assert_eq!(
        run_ok(
            "set -gx A x y x\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("x".into())
        ),
        "set -gx A y x\n"
    );
    // A appended word is rendered by the quoting rule.
    assert_eq!(
        run_ok(
            "set -gx A a\n",
            "root.A",
            Op::SetAppend,
            DataValue::Str("b c".into())
        ),
        "set -gx A a 'b c'\n"
    );
    // Surviving gaps are the original bytes; the leading separator is one space.
    assert_eq!(
        run_ok(
            "set -gx A  a   b   c\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("b".into())
        ),
        "set -gx A a c\n"
    );
    assert_eq!(
        run_ok(
            "set -gx A  a   b\n",
            "root.A",
            Op::SetRemove,
            DataValue::Str("a".into())
        ),
        "set -gx A b\n"
    );
    // Trailing comment stays after an append.
    assert_eq!(
        run_ok(
            "set -gx A a # note\n",
            "root.A",
            Op::SetAppend,
            DataValue::Str("b".into())
        ),
        "set -gx A a b # note\n"
    );
}

#[test]
fn duplicate_and_absent_are_noop_warnings() {
    let (out, patch, _) = run(
        "set -gx A a b\n",
        "root.A",
        Op::SetAppend,
        DataValue::Str("b".into()),
    );
    assert_eq!(out, "set -gx A a b\n");
    assert!(is_noop(&patch));
    assert_eq!(patch.replacement, "");
    assert_eq!(patch.anchor.kind, AnchorKind::FishAppendLine);

    let (out, patch, _) = run(
        "set -gx A a b\n",
        "root.A",
        Op::SetRemove,
        DataValue::Str("zz".into()),
    );
    assert_eq!(out, "set -gx A a b\n");
    assert!(is_noop(&patch));

    // -= on a variable that is not set at all: warning, no write.
    let (out, patch, _) = run(
        "set -gx A 1\n",
        "root.NOPE",
        Op::SetRemove,
        DataValue::Str("x".into()),
    );
    assert_eq!(out, "set -gx A 1\n");
    assert!(is_noop(&patch));

    // Duplicate on a fish_add_path line.
    let (out, patch, _) = run(
        "fish_add_path ~/.local/bin\n",
        "root.PATH",
        Op::SetAppend,
        DataValue::Str("~/.local/bin".into()),
    );
    assert_eq!(out, "fish_add_path ~/.local/bin\n");
    assert!(is_noop(&patch));
}

// ---------------------------------------------------------------------------
// writers: multi-writer warnings, erase, non-literal, fish_add_path
// ---------------------------------------------------------------------------

#[test]
fn multi_writer_lists_every_earlier_writer() {
    let src = "fish_add_path ~/.local/bin\nset -gx PATH /usr/bin\nfish_add_path /opt/bin\n";
    let a = adapter();
    let doc = a.parse(src.as_bytes()).unwrap();
    // Value view: prepend ~/.local/bin, set replaces, prepend /opt/bin.
    assert_eq!(
        doc.value_at_selector("PATH").unwrap(),
        &list(&["/opt/bin", "/usr/bin"])
    );
    let (out, patch, _) = run(src, "root.PATH", Op::SetAppend, DataValue::Str("/x".into()));
    assert_eq!(
        out,
        "fish_add_path ~/.local/bin\nset -gx PATH /usr/bin\nfish_add_path /opt/bin /x\n"
    );
    assert_eq!(patch.anchor.kind, AnchorKind::FishPathArgs);
    assert_eq!(
        others(&patch),
        vec!["line 1, col 1".to_string(), "line 2, col 1".to_string()]
    );
}

#[test]
fn set_erase_and_non_literal_writers_are_refused_or_earlier() {
    // Effective writer `set -e`: E_AMBIGUOUS with candidates and a span.
    let err = plan_err("set -gx A 1\nset -e A\n", "root.A", Op::Set, list(&["2"]));
    assert_eq!(code(&err), ErrorCode::Ambiguous);
    assert!(message(&err).contains("set -e"));
    let payload = err.to_payload();
    assert!(payload.span.is_some());
    assert_eq!(payload.candidates.len(), 1);
    assert!(payload.candidates[0].contains("line 2, col 1"));
    // `set -e` as an earlier writer is only listed.
    let (out, patch, _) = run("set -e A\nset -gx A 1\n", "root.A", Op::Set, list(&["2"]));
    assert_eq!(out, "set -e A\nset -gx A 2\n");
    assert_eq!(others(&patch), vec!["line 1, col 1".to_string()]);

    // An append-style `set -g NAME $NAME …` as effective writer: refused, never rewritten.
    let src = "set -gx PATH /a\nset -ga PATH $PATH /b\n";
    let err = plan_err(src, "root.PATH", Op::Set, list(&["/c"]));
    assert_eq!(code(&err), ErrorCode::Ambiguous);
    assert!(message(&err).contains("non-literal"));
    let err = plan_err(src, "root.PATH", Op::SetAppend, DataValue::Str("/c".into()));
    assert_eq!(code(&err), ErrorCode::Ambiguous);

    // A non-literal earlier writer is listed in others; the literal last one is edited.
    let (out, patch, _) = run(
        "set -ga PATH $PATH\nset -gx PATH /a\n",
        "root.PATH",
        Op::Set,
        list(&["/b"]),
    );
    assert_eq!(out, "set -ga PATH $PATH\nset -gx PATH /b\n");
    assert_eq!(others(&patch), vec!["line 1, col 1".to_string()]);

    // A set value with a command substitution is not literal either.
    let err = plan_err("set -gx A (echo hi)\n", "root.A", Op::Set, list(&["2"]));
    assert_eq!(code(&err), ErrorCode::Ambiguous);
}

#[test]
fn fish_add_path_lines_are_appendable_and_settable_when_literal() {
    // Effective writer is a fish_add_path line with literal args: Set replaces the args.
    let (out, patch, _) = run(
        "fish_add_path ~/.local/bin\n",
        "root.PATH",
        Op::Set,
        list(&["/a", "/b"]),
    );
    assert_eq!(out, "fish_add_path /a /b\n");
    assert_eq!(patch.anchor.kind, AnchorKind::FishPathArgs);
    // += appends a literal path argument; -= removes one.
    assert_eq!(
        run_ok(
            "fish_add_path ~/.local/bin\n",
            "root.PATH",
            Op::SetAppend,
            DataValue::Str("/c".into())
        ),
        "fish_add_path ~/.local/bin /c\n"
    );
    assert_eq!(
        run_ok(
            "fish_add_path ~/.local/bin /keep\n",
            "root.PATH",
            Op::SetRemove,
            DataValue::Str("~/.local/bin".into())
        ),
        "fish_add_path /keep\n"
    );
    assert_eq!(
        run_ok(
            "fish_add_path -a ~/.local/bin\n",
            "root.PATH",
            Op::SetAppend,
            DataValue::Str("/c".into())
        ),
        "fish_add_path -a ~/.local/bin /c\n"
    );
    assert_eq!(
        run_ok(
            "fish_add_path ~/.local/bin\n",
            "root.PATH",
            Op::SetRemove,
            DataValue::Str("~/.local/bin".into())
        ),
        "fish_add_path\n"
    );
    // No arguments yet: the new argument goes right after the last option.
    assert_eq!(
        run_ok(
            "fish_add_path -g\n",
            "root.PATH",
            Op::SetAppend,
            DataValue::Str("/new".into())
        ),
        "fish_add_path -g /new\n"
    );
    // -P names another variable.
    let src = "fish_add_path -P MYBIN /a /b\n";
    let a = adapter();
    let doc = a.parse(src.as_bytes()).unwrap();
    assert_eq!(
        doc.value_at_selector("MYBIN").unwrap(),
        &list(&["/a", "/b"])
    );
    assert!(doc.value_at_selector("PATH").is_err());
    assert_eq!(
        run_ok(
            src,
            "root.MYBIN",
            Op::SetAppend,
            DataValue::Str("/c".into())
        ),
        "fish_add_path -P MYBIN /a /b /c\n"
    );
    assert_eq!(
        run_ok(
            src,
            "root.MYBIN",
            Op::SetRemove,
            DataValue::Str("/a".into())
        ),
        "fish_add_path -P MYBIN /b\n"
    );
    // Non-literal arguments: Set is refused with the append-only hint; +=/-= are ambiguous.
    let src = "fish_add_path ~/bin $PATH\n";
    let err = plan_err(src, "root.PATH", Op::Set, list(&["/x"]));
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(hint(&err).contains("append-only"));
    let err = plan_err(src, "root.PATH", Op::SetAppend, DataValue::Str("/x".into()));
    assert_eq!(code(&err), ErrorCode::Ambiguous);
}

// ---------------------------------------------------------------------------
// type strictness and refusals
// ---------------------------------------------------------------------------

#[test]
fn value_types_are_strict() {
    let err = plan_err("set -gx A 1\n", "root.A", Op::Set, DataValue::Int(2));
    assert_eq!(code(&err), ErrorCode::Type);
    assert!(message(&err).contains("list of strings"));
    let err = plan_err(
        "set -gx A 1\n",
        "root.A",
        Op::Set,
        DataValue::List(vec![DataValue::Str("ok".into()), DataValue::Int(1)]),
    );
    assert_eq!(code(&err), ErrorCode::Type);
    let err = plan_err("set -gx A 1\n", "root.A", Op::SetAppend, DataValue::Int(2));
    assert_eq!(code(&err), ErrorCode::Type);
    let err = plan_err(
        "set -gx A 1\n",
        "root.A",
        Op::Set,
        DataValue::Str("x".into()),
    );
    assert_eq!(code(&err), ErrorCode::Type);
    let err = plan_err(
        "function f\nend\n",
        "root.f",
        Op::Set,
        DataValue::List(vec![DataValue::Str("x".into())]),
    );
    assert_eq!(code(&err), ErrorCode::Type);
    // Unknown nested cells and the root.
    let err = plan_err("set -gx A 1\n", "root.A.b", Op::Set, list(&["x"]));
    assert_eq!(code(&err), ErrorCode::NotFound);
    let err = plan_err("set -gx A 1\n", "root", Op::Set, list(&["x"]));
    assert_eq!(code(&err), ErrorCode::Unsupported);
}

#[test]
fn function_blocks_are_replaced_as_source_text() {
    let src = "function f\n  echo hi\nend\n# keep this\n";
    let (out, patch, _) = run(
        src,
        "root.f",
        Op::Set,
        DataValue::Str("function f\n  echo bye\nend".into()),
    );
    assert_eq!(out, "function f\n  echo bye\nend\n# keep this\n");
    assert_eq!(patch.anchor.kind, AnchorKind::FishFunctionBlock);
    // Refusals: the new text must be one clean function block of the same name.
    for bad in [
        "echo hi",
        "function g\nend",
        "function f\n  echo (oops\nend",
    ] {
        let err = plan_err(src, "root.f", Op::Set, DataValue::Str(bad.into()));
        assert_eq!(code(&err), ErrorCode::Validation, "{bad}");
        assert!(err.to_payload().span.is_some(), "{bad}");
    }
    // += / -= on a function block.
    let err = plan_err(src, "root.f", Op::SetAppend, DataValue::Str("x".into()));
    assert_eq!(code(&err), ErrorCode::Unsupported);
    let err = plan_err(src, "root.f", Op::SetRemove, DataValue::Str("x".into()));
    assert_eq!(code(&err), ErrorCode::Unsupported);
    // Creation is E_NOT_FOUND in M1.
    let err = plan_err(
        "set -gx A 1\n",
        "root.missing",
        Op::Set,
        DataValue::Str("function missing\nend".into()),
    );
    assert_eq!(code(&err), ErrorCode::NotFound);
    assert!(message(&err).contains("creation"));
}

#[test]
fn abbr_declarations_are_replaced_as_source_text() {
    let src = "abbr --add g git\n# keep\n";
    assert_eq!(
        run_ok(
            src,
            "root.g",
            Op::Set,
            DataValue::Str("abbr --add g gst".into())
        ),
        "abbr --add g gst\n# keep\n"
    );
    // The trailing comment of an abbr line is outside the statement and survives.
    let src = "abbr -a ll 'ls -l' # list the directory\n";
    let (out, patch, _) = run(
        src,
        "root.ll",
        Op::Set,
        DataValue::Str("abbr -a ll 'ls -la'".into()),
    );
    assert_eq!(out, "abbr -a ll 'ls -la' # list the directory\n");
    assert_eq!(patch.anchor.kind, AnchorKind::FishAbbrBlock);
    // Refusals.
    let src = "abbr --add g git\n";
    for bad in ["abbr --add h x", "not an abbr", "abbr --erase g"] {
        let err = plan_err(src, "root.g", Op::Set, DataValue::Str(bad.into()));
        assert_eq!(code(&err), ErrorCode::Validation, "{bad}");
    }
    let err = plan_err(src, "root.g", Op::SetAppend, DataValue::Str("x".into()));
    assert_eq!(code(&err), ErrorCode::Unsupported);
    let err = plan_err(
        "set -gx A 1\n",
        "root.g",
        Op::Set,
        DataValue::Str("abbr --add g git".into()),
    );
    assert_eq!(code(&err), ErrorCode::NotFound);
    // A flag-only change of expansion keeps the name.
    assert_eq!(
        run_ok(
            "abbr --add gg grep\n",
            "root.gg",
            Op::Set,
            DataValue::Str("abbr --add gg git grep".into())
        ),
        "abbr --add gg git grep\n"
    );
}

// ---------------------------------------------------------------------------
// creation rule: exact bytes
// ---------------------------------------------------------------------------

#[test]
fn missing_variable_creation_is_exact() {
    // Empty file.
    assert_eq!(
        run_ok("", "root.FOO", Op::Set, list(&["a", "b"])),
        "set -gx FOO a b\n"
    );
    // File ending with a newline: the line follows immediately.
    assert_eq!(
        run_ok("set -gx A 1\n", "root.FOO", Op::Set, list(&["x"])),
        "set -gx A 1\nset -gx FOO x\n"
    );
    // File without a final newline: one is created before the line as well as after.
    assert_eq!(
        run_ok("set -gx A 1", "root.FOO", Op::Set, list(&["x"])),
        "set -gx A 1\nset -gx FOO x\n"
    );
    // CRLF file: CRLF line endings.
    assert_eq!(
        run_ok("set -gx A 1\r\n", "root.FOO", Op::Set, list(&["x"])),
        "set -gx A 1\r\nset -gx FOO x\r\n"
    );
    assert_eq!(
        run_ok(
            "set -gx A 1\r\nset -gx B 2",
            "root.FOO",
            Op::Set,
            list(&["x"])
        ),
        "set -gx A 1\r\nset -gx B 2\r\nset -gx FOO x\r\n"
    );
    // Comment-only file without a final newline.
    assert_eq!(
        run_ok("# c", "root.A", Op::Set, list(&["1"])),
        "# c\nset -gx A 1\n"
    );
    // += creates the variable with the one word.
    assert_eq!(
        run_ok(
            "set -gx A 1",
            "root.BAR",
            Op::SetAppend,
            DataValue::Str("v".into())
        ),
        "set -gx A 1\nset -gx BAR v\n"
    );
    // Values are quoted.
    assert_eq!(
        run_ok("", "root.Q", Op::Set, list(&["a b", "c"])),
        "set -gx Q 'a b' c\n"
    );
    // Empty list creation.
    assert_eq!(run_ok("", "root.E", Op::Set, list(&[])), "set -gx E\n");
    // The created line is the effective writer and reads back.
    let a = adapter();
    let doc = a.parse(b"set -gx A 1\nset -gx FOO x\n").unwrap();
    assert_eq!(doc.value_at_selector("FOO").unwrap(), &list(&["x"]));
}

// ---------------------------------------------------------------------------
// tolerant-outer parse and error spans
// ---------------------------------------------------------------------------

#[test]
fn tolerant_outer_keeps_files_with_errors_elsewhere_editable() {
    let src = fixture("errors.fish");
    let a = adapter();
    let doc = a.parse(src.as_bytes()).expect("tolerant parse");
    assert_eq!(doc.value_at_selector("A").unwrap(), &list(&["1"]));
    assert_eq!(doc.value_at_selector("B").unwrap(), &list(&["2"]));
    assert!(doc.value_at_selector("EDITOR").is_ok());
    // Both clean statements before and after the error line are editable; the error line is
    // byte-identical.
    let (out, _, _) = run(&src, "root.A", Op::Set, list(&["9"]));
    assert_eq!(out, src.replace("set -gx A 1", "set -gx A 9"));
    assert!(out.contains("command ls $dir | string match -r ^\"bin.*\""));
    let (out, _, _) = run(&src, "root.B", Op::Set, list(&["8"]));
    assert_eq!(out, src.replace("set -gx B 2", "set -gx B 8"));

    // A broken token that the grammar recovers as an ERROR node beside the statements: B
    // stays addressable.
    let broken = "))) oops\nset -gx B 2\n";
    let doc = a.parse(broken.as_bytes()).expect("parse still recovers");
    assert!(doc.value_at_selector("B").is_ok());
    assert_eq!(
        run_ok(broken, "root.B", Op::Set, list(&["7"])),
        "))) oops\nset -gx B 7\n"
    );
    // An unterminated quote swallows the rest of the file: no statement is recovered at all,
    // so the file is refused E_PARSE rather than half-read.
    let err = a
        .parse(b"set -gx A \"unterminated\nset -gx B 2\n")
        .expect_err("swallowed");
    assert_eq!(code(&err), ErrorCode::Parse);
}

#[test]
fn parse_error_when_nothing_is_recovered() {
    let a = adapter();
    let err = a
        .parse(b"))) not fish at all (( (\n")
        .expect_err("no statements");
    assert_eq!(code(&err), ErrorCode::Parse);
    let payload = err.to_payload();
    assert!(payload.span.is_some());
    assert!(payload.message.contains("line 1"), "{}", payload.message);
    // Comment-only and empty files parse cleanly.
    assert!(a.parse(b"").is_ok());
    assert!(a.parse(b"# just a comment\n").is_ok());
}

// ---------------------------------------------------------------------------
// W1–W6 and anchor-gone
// ---------------------------------------------------------------------------

#[test]
fn w1_replacement_parse_error_has_a_span() {
    let a = adapter();
    let old = "set -gx A 1\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    // Forged patch: the replacement opens a quote that never closes.
    let new_bytes = b"set -gx A \"unterminated\n";
    let mut forged = patch.clone();
    forged.replacement = " \"unterminated".into();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W1"), "{}", message(&err));
    let span = err.to_payload().span.expect("span");
    assert_eq!(span.line, 1);
    assert!(span.col > 0);
}

#[test]
fn w2_type_strict_read_back() {
    let a = adapter();
    let old = "set -gx A 1\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    // Forged patch: `$A` makes the writer non-literal, so the value view loses `A`.
    let new_bytes = b"set -gx A $A\n";
    let mut forged = patch.clone();
    forged.replacement = " $A".into();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W2"), "{}", message(&err));
    // A value-view type check from a forged function patch: the function's new text is not
    // what the replacement carries.
    let old = "function f\nend\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let new_text = "function f\n  echo hi\nend";
    let patch = a
        .plan(
            &doc,
            &path("root.f"),
            Op::Set,
            &DataValue::Str(new_text.into()),
        )
        .unwrap();
    let new_bytes = b"function f\n  echo wrong\nend\n";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
}

#[test]
fn w3_untouched_region_and_result_hash() {
    let a = adapter();
    let old = "set -gx A 1\nset -gx B 2\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["9"]))
        .unwrap();
    // Another line changed too.
    let new_bytes = b"set -gx A 9\nset -gx B 3\n";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W3"), "{}", message(&err));
    // Correct bytes, wrong hash.
    let new_bytes = b"set -gx A 9\nset -gx B 2\n";
    let mut forged = patch.clone();
    forged.result_hash[0] ^= 0xFF;
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("result hash"));
}

#[test]
fn w4_line_endings_and_w5_encoding_and_w6_cap() {
    let a = adapter();
    // CRLF file edited by a plan keeps CRLF.
    assert_eq!(
        run_ok(
            "set -gx A 1\r\nset -gx B 2\r\n",
            "root.A",
            Op::Set,
            list(&["9"])
        ),
        "set -gx A 9\r\nset -gx B 2\r\n"
    );
    // A forged replacement that introduces an LF into a CRLF file is refused.
    let old = "set -gx A 1\r\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    let new_bytes = b"set -gx A 2 3\nset -gx C 4\r\n";
    let mut forged = patch.clone();
    forged.replacement = " 2 3\nset -gx C 4".into();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(old.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(
        message(&err).contains("W4") || message(&err).contains("W3"),
        "{}",
        message(&err)
    );

    // W5: BOM preserved; dropped BOM refused; invalid UTF-8 and UTF-16 refused.
    let bom = "\u{feff}set -gx A 1\n";
    let out = run_ok(bom, "root.A", Op::Set, list(&["2"]));
    assert_eq!(out, "\u{feff}set -gx A 2\n");
    assert!(out.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    let doc = a.parse(bom.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    let new_bytes = b"set -gx A 2\n";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new_bytes);
    let err = a.validate(bom.as_bytes(), new_bytes, &forged).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    let err = a
        .parse(&[b's', b'e', b't', b' ', b'A', b' ', 0xFF])
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    let err = a.parse(&[0xFF, 0xFE, b'a']).unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    // W5 encoding is preserved under a BOM: plan offsets stay absolute.
    let out = run_ok(bom, "root.NEW", Op::Set, list(&["x"]));
    assert_eq!(out, "\u{feff}set -gx A 1\nset -gx NEW x\n");

    // W6: the cap.
    let small = FishAdapter::with_parse_cap(16);
    let err = small
        .parse(b"set -gx LONGNAME /a/long/path/value\n")
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::TooLarge);
    assert!(message(&err).contains("W6"));
    assert!(small.parse(b"set -gx A 1\n").is_ok());
}

#[test]
fn anchor_gone_when_the_structure_vanished() {
    let a = adapter();
    // A variable writer gone.
    let old = "set -gx A 1\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    let moved = a.parse(b"set -gx B 1\n").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
    let err = a
        .validate(b"set -gx B 1\n", b"set -gx B 2\n", &patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);

    // A function block gone.
    let old = "function f\nend\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(
            &doc,
            &path("root.f"),
            Op::Set,
            &DataValue::Str("function f\n  echo hi\nend".into()),
        )
        .unwrap();
    let moved = a.parse(b"echo hi\n").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);

    // An abbr gone.
    let old = "abbr --add g git\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(
            &doc,
            &path("root.g"),
            Op::Set,
            &DataValue::Str("abbr --add g gst".into()),
        )
        .unwrap();
    let moved = a.parse(b"set -gx G 1\n").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);

    // A fish_add_path line gone (replaced by a set writer).
    let old = "fish_add_path /a\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(
            &doc,
            &path("root.PATH"),
            Op::SetAppend,
            &DataValue::Str("/b".into()),
        )
        .unwrap();
    assert_eq!(patch.anchor.kind, AnchorKind::FishPathArgs);
    let moved = a.parse(b"set -gx PATH /a\n").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
}

// ---------------------------------------------------------------------------
// scopes, sniff, capabilities, CST
// ---------------------------------------------------------------------------

#[test]
fn sets_in_blocks_count_but_substitutions_do_not() {
    let a = adapter();
    let src = "begin\n  set -gx A 1\nend\nwhile false\n  set -gx W 2\nend\nfor x in a b\n  set -gx F 3\nend\n";
    let doc = a.parse(src.as_bytes()).unwrap();
    assert_eq!(doc.value_at_selector("A").unwrap(), &list(&["1"]));
    assert_eq!(doc.value_at_selector("W").unwrap(), &list(&["2"]));
    assert_eq!(doc.value_at_selector("F").unwrap(), &list(&["3"]));
    assert_eq!(
        run_ok(src, "root.A", Op::Set, list(&["9"])),
        src.replace("set -gx A 1", "set -gx A 9")
    );
    // A command substitution hides its sets.
    let src = "set -gx A (set -gx B 2; echo x)\n";
    let doc = a.parse(src.as_bytes()).unwrap();
    assert!(doc.value_at_selector("B").is_err());
    // A is written by a non-literal statement, so the value view drops it and Set is ambiguous.
    assert!(doc.value_at_selector("A").is_err());
    let err = plan_err(src, "root.A", Op::Set, list(&["3"]));
    assert_eq!(code(&err), ErrorCode::Ambiguous);
}

#[test]
fn sniff_and_capabilities() {
    let a = adapter();
    assert_eq!(a.id(), "fish");
    let caps = a.capabilities();
    assert!(caps.writable);
    assert!(caps.comment_preserving);
    assert!(caps.block_granular);
    assert!(caps.needs_cst);
    assert_eq!(FishAdapter::new().parse_cap(), 4 * 1024 * 1024);

    assert_eq!(a.sniff(b"", Some(".fish")), Confidence::Weak);
    assert_eq!(a.sniff(b"set -gx PATH /a\n", None), Confidence::Weak);
    assert_eq!(a.sniff(b"function f\nend\n", None), Confidence::Weak);
    assert_eq!(a.sniff(b"if true\nend\n", None), Confidence::Weak);
    assert_eq!(a.sniff(b"#!/usr/bin/env fish\n", None), Confidence::Weak);
    assert_eq!(a.sniff(b"set -gx A 1\n", Some(".txt")), Confidence::Weak);
    assert_eq!(a.sniff(b"{\"a\": 1}\n", None), Confidence::No);
    assert_eq!(a.sniff(b"plain prose\n", None), Confidence::No);
    assert_eq!(a.sniff(b"", None), Confidence::No);
}

#[test]
fn cst_lite_has_members_for_the_value_view() {
    let a = adapter();
    let src = "set -gx A 1\nfunction f\nend\n";
    let doc = a.parse(src.as_bytes()).unwrap();
    let root = doc.root();
    assert_eq!(root.kind, codex_formats::NodeKind::Object);
    assert_eq!(root.span.start, 0);
    assert_eq!(root.span.end, src.len());
    let names: Vec<&str> = root
        .children
        .iter()
        .filter_map(|child| child.name.as_deref())
        .collect();
    assert!(names.contains(&"A"));
    assert!(names.contains(&"f"));
    let member = root
        .children
        .iter()
        .find(|child| child.name.as_deref() == Some("A"))
        .unwrap();
    assert_eq!(member.span.slice(src.as_bytes()).unwrap(), b"set -gx A 1");
    let value_node = member.member_value().unwrap();
    assert_eq!(value_node.kind, codex_formats::NodeKind::Array);
    assert_eq!(value_node.children.len(), 1);
}

#[test]
fn patch_carries_file_and_hashes() {
    let a = adapter();
    let doc = a
        .parse(b"set -gx A 1\n")
        .unwrap()
        .with_file("/tmp/example.fish");
    let patch = a
        .plan(&doc, &path("root.A"), Op::Set, &list(&["2"]))
        .unwrap();
    assert_eq!(patch.file.to_str(), Some("/tmp/example.fish"));
    assert_eq!(patch.base_hash, content_hash(b"set -gx A 1\n"));
    assert_eq!(patch.result_hash, content_hash(b"set -gx A 2\n"));
    assert!(!patch.is_noop());
    // A no-op patch: empty replacement and a NoOp warning.
    let patch = a
        .plan(
            &doc,
            &path("root.A"),
            Op::SetAppend,
            &DataValue::Str("1".into()),
        )
        .unwrap();
    assert!(patch.is_noop());
    assert!(is_noop(&patch));
}
