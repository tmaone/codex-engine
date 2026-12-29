//! T101 JSON adapter tests: byte-exact plans, the missing-key rule, JSONC refusal, W1–W6.

use codex_formats::{
    Adapter, AnchorKind, ByteRange, Confidence, Document, JsonAdapter, Op, Patch, Warning,
    content_hash, resolve_range, splice,
};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};

fn adapter() -> JsonAdapter {
    JsonAdapter::new()
}

fn path(text: &str) -> CellPath {
    parse_path(text).expect("test path parses")
}

fn value(json: &str) -> DataValue {
    let parsed: serde_json::Value = serde_json::from_str(json).expect("test value is JSON");
    DataValue::from_json(parsed).expect("test value converts to DataValue")
}

fn code(err: &CodexError) -> ErrorCode {
    err.code()
}

fn message(err: &CodexError) -> String {
    err.to_payload().message
}

/// Resolve the anchor on `doc`, splice the replacement, validate the result.
fn apply(adapter: &JsonAdapter, old: &[u8], doc: &Document, patch: &Patch) -> Vec<u8> {
    let range = resolve_range(doc, &patch.anchor).expect("anchor resolves");
    let new = splice(old, range, &patch.replacement).expect("splice");
    adapter.validate(old, &new, patch).expect("validate passes");
    new
}

/// Plan `op` on `json` at `target` and return the validated result bytes.
fn run(json: &str, target: &str, op: Op, v: DataValue) -> (String, Patch, Document) {
    let a = adapter();
    let doc = a.parse(json.as_bytes()).expect("parse");
    let patch = a.plan(&doc, &path(target), op, &v).expect("plan");
    let new = apply(&a, json.as_bytes(), &doc, &patch);
    (String::from_utf8(new).expect("utf8"), patch, doc)
}

fn run_ok(json: &str, target: &str, op: Op, v: DataValue) -> String {
    run(json, target, op, v).0
}

// ---------------------------------------------------------------------------
// set — byte-exact on minified and pretty JSON
// ---------------------------------------------------------------------------

#[test]
fn set_on_minified_and_pretty_json_is_byte_exact() {
    assert_eq!(
        run_ok("{\"a\":1}", "root.a", Op::Set, value("2")),
        "{\"a\":2}"
    );
    assert_eq!(
        run_ok("{\"a\": 1, \"b\": true}", "root.b", Op::Set, value("false")),
        "{\"a\": 1, \"b\": false}"
    );
    assert_eq!(
        run_ok(
            "{\"daemon\": {\"workers\": 4, \"log\": \"info\"}}",
            "root.daemon.workers",
            Op::Set,
            value("8")
        ),
        "{\"daemon\": {\"workers\": 8, \"log\": \"info\"}}"
    );
    let pretty = "{\n  \"daemon\": {\n    \"workers\": 4,\n    \"log\": \"info\"\n  }\n}\n";
    assert_eq!(
        run_ok(pretty, "root.daemon.log", Op::Set, value("\"debug\"")),
        "{\n  \"daemon\": {\n    \"workers\": 4,\n    \"log\": \"debug\"\n  }\n}\n"
    );
    // A whole nested value is replaced by its compact serialisation.
    assert_eq!(
        run_ok(
            "{\"a\": {\"x\": 1}}",
            "root.a",
            Op::Set,
            value("{\"y\":[1,2]}")
        ),
        "{\"a\": {\"y\":[1,2]}}"
    );
}

#[test]
fn set_array_element_and_negative_index() {
    assert_eq!(
        run_ok("{\"a\":[10,20,30]}", "root.a[1]", Op::Set, value("99")),
        "{\"a\":[10,99,30]}"
    );
    // -1 is the last element, and the anchor records the canonical index.
    let (text, patch, _) = run("{\"a\":[10,20,30]}", "root.a[-1]", Op::Set, value("7"));
    assert_eq!(text, "{\"a\":[10,20,7]}");
    assert_eq!(patch.anchor.kind, AnchorKind::ArrayElement);
    assert_eq!(patch.anchor.selector, "a[2]");
    // Out-of-range index is E_NOT_FOUND.
    let a = adapter();
    let doc = a.parse(b"{\"a\":[1]}").unwrap();
    let err = a
        .plan(&doc, &path("root.a[5]"), Op::Set, &value("2"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NotFound);
}

#[test]
fn set_rollback_plans_as_set() {
    assert_eq!(
        run_ok("{\"a\":2}", "root.a", Op::Rollback, value("1")),
        "{\"a\":1}"
    );
}

#[test]
fn set_missing_parent_path_is_not_found_with_candidates() {
    let a = adapter();
    let doc = a.parse(b"{\"daemon\":{\"workers\":1}}").unwrap();
    let err = a
        .plan(
            &doc,
            &path("root.daemon.workres.deep"),
            Op::Set,
            &value("2"),
        )
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NotFound);
    let payload = err.to_payload();
    assert_eq!(payload.candidates, vec!["workers".to_string()]);
}

// ---------------------------------------------------------------------------
// the missing-key creation rule (JSON) — exact bytes
// ---------------------------------------------------------------------------

#[test]
fn create_missing_key_rule_exact_bytes() {
    // Minified single member: comma without spaces.
    assert_eq!(
        run_ok("{\"a\":1}", "root.b", Op::Set, value("2")),
        "{\"a\":1,\"b\":2}"
    );
    // Minified several members: the separator style of the last two is copied verbatim.
    assert_eq!(
        run_ok("{\"a\":1,\"b\":2}", "root.c", Op::Set, value("3")),
        "{\"a\":1,\"b\":2,\"c\":3}"
    );
    // Single-line with `, ` and `: ` style.
    assert_eq!(
        run_ok("{ \"a\": 1 }", "root.b", Op::Set, value("2")),
        "{ \"a\": 1, \"b\": 2 }"
    );
    assert_eq!(
        run_ok("{\"a\": 1, \"b\": 2}", "root.c", Op::Set, value("3")),
        "{\"a\": 1, \"b\": 2, \"c\": 3}"
    );
    // Pretty (multi-line): the last member's line indent, its key/value separator, and `,` before
    // the line break.
    assert_eq!(
        run_ok("{\n  \"a\": 1\n}", "root.b", Op::Set, value("2")),
        "{\n  \"a\": 1,\n  \"b\": 2\n}"
    );
    assert_eq!(
        run_ok(
            "{\n    \"a\": 1,\n    \"c\": 3\n}\n",
            "root.b",
            Op::Set,
            value("\"x\"")
        ),
        "{\n    \"a\": 1,\n    \"c\": 3,\n    \"b\": \"x\"\n}\n"
    );
    // Empty objects: compact `{}` and pretty `{ \n }`.
    assert_eq!(run_ok("{}", "root.k", Op::Set, value("1")), "{\"k\":1}");
    assert_eq!(
        run_ok("{\n}", "root.k", Op::Set, value("1")),
        "{\n  \"k\": 1\n}"
    );
    // The created member's value is the compact serialisation of the requested value.
    assert_eq!(
        run_ok("{}", "root.new", Op::Set, value("{\"k\":[1,2]}")),
        "{\"new\":{\"k\":[1,2]}}"
    );
    // A key needing quotes (a dot) is written as a JSON string and the selector quotes it.
    let (text, patch, _) = run("{}", "root.\"x.y\"", Op::Set, value("1"));
    assert_eq!(text, "{\"x.y\":1}");
    assert_eq!(patch.anchor.kind, AnchorKind::ObjectInsert);
    assert_eq!(patch.anchor.selector, ""); // the enclosing (root) object
}

#[test]
fn create_missing_key_in_crlf_file_uses_crlf() {
    let doc_text = "{\r\n  \"a\": 1\r\n}\r\n";
    let out = run_ok(doc_text, "root.b", Op::Set, value("2"));
    assert_eq!(out, "{\r\n  \"a\": 1,\r\n  \"b\": 2\r\n}\r\n");
    assert!(out.contains("\r\n  \"b\": 2"));
    assert!(!out.replace("\r\n", "").contains('\n'));
}

#[test]
fn create_missing_key_in_nested_pretty_object() {
    let doc_text = "{\n  \"daemon\": {\n    \"workers\": 4\n  }\n}\n";
    let out = run_ok(doc_text, "root.daemon.log", Op::Set, value("\"info\""));
    assert_eq!(
        out,
        "{\n  \"daemon\": {\n    \"workers\": 4,\n    \"log\": \"info\"\n  }\n}\n"
    );
}

// ---------------------------------------------------------------------------
// += and -= on lists
// ---------------------------------------------------------------------------

#[test]
fn append_to_array_minified_and_pretty() {
    assert_eq!(
        run_ok("{\"a\":[1,2]}", "root.a", Op::SetAppend, value("3")),
        "{\"a\":[1,2,3]}"
    );
    assert_eq!(
        run_ok("{\"a\":[1]}", "root.a", Op::SetAppend, value("2")),
        "{\"a\":[1,2]}"
    );
    assert_eq!(
        run_ok("{\"a\":[]}", "root.a", Op::SetAppend, value("1")),
        "{\"a\":[1]}"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n    1,\n    2\n  ]\n}\n",
            "root.a",
            Op::SetAppend,
            value("3")
        ),
        "{\n  \"a\": [\n    1,\n    2,\n    3\n  ]\n}\n"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n  ]\n}\n",
            "root.a",
            Op::SetAppend,
            value("1")
        ),
        "{\n  \"a\": [\n    1\n  ]\n}\n"
    );
    // Without a trailing newline.
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n    1\n  ]\n}",
            "root.a",
            Op::SetAppend,
            value("2")
        ),
        "{\n  \"a\": [\n    1,\n    2\n  ]\n}"
    );
    // An appended nested value is compact.
    assert_eq!(
        run_ok("{\"a\":[]}", "root.a", Op::SetAppend, value("{\"x\":1}")),
        "{\"a\":[{\"x\":1}]}"
    );
}

#[test]
fn append_duplicate_is_a_noop_warning() {
    let (text, patch, doc) = run("{\"a\":[1,2]}", "root.a", Op::SetAppend, value("2"));
    assert_eq!(text, "{\"a\":[1,2]}");
    assert!(patch.is_noop());
    assert_eq!(patch.replacement, "");
    assert_eq!(patch.base_hash, patch.result_hash);
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
    // validate accepted the no-op bytes (inside `run`).
    let new = apply(&adapter(), text.as_bytes(), &doc, &patch);
    assert_eq!(new, text.as_bytes());
}

#[test]
fn append_and_remove_on_an_object_use_the_map_forms() {
    // += on an existing object adds the value's entries as keys (§24.1 "add a key to a map").
    assert_eq!(
        run_ok("{\"a\":{}}", "root.a", Op::SetAppend, value("{\"b\":1}")),
        "{\"a\":{\"b\":1}}"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": {\n    \"x\": 1\n  }\n}\n",
            "root.a",
            Op::SetAppend,
            value("{\"b\":2}")
        ),
        "{\n  \"a\": {\n    \"x\": 1,\n    \"b\": 2\n  }\n}\n"
    );
    // Several entries at once land as one insertion.
    assert_eq!(
        run_ok(
            "{\"a\":{\"x\":1}}",
            "root.a",
            Op::SetAppend,
            value("{\"y\":2,\"z\":3}")
        ),
        "{\"a\":{\"x\":1,\"y\":2,\"z\":3}}"
    );
    assert_eq!(
        run_ok(
            "{\"a\":{}}",
            "root.a",
            Op::SetAppend,
            value("{\"b\":1,\"c\":2}")
        ),
        "{\"a\":{\"b\":1,\"c\":2}}"
    );
    // A key already present is refused (map: use `=`).
    let a = adapter();
    let doc = a.parse(b"{\"a\":{\"x\":1}}").unwrap();
    let err = a
        .plan(&doc, &path("root.a"), Op::SetAppend, &value("{\"x\":2}"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("already exists"));
    // A non-object value cannot be added to an object.
    let err = a
        .plan(&doc, &path("root.a"), Op::SetAppend, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    // += on a missing target needs an existing list or object.
    let err = a
        .plan(&doc, &path("root.a.missing"), Op::SetAppend, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NotFound);

    // -= on an object deletes the key named by the string value.
    assert_eq!(
        run_ok(
            "{\"a\":{\"x\":1,\"y\":2}}",
            "root.a",
            Op::SetRemove,
            value("\"x\"")
        ),
        "{\"a\":{\"y\":2}}"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": {\n    \"x\": 1,\n    \"y\": 2\n  }\n}\n",
            "root.a",
            Op::SetRemove,
            value("\"y\"")
        ),
        "{\n  \"a\": {\n    \"x\": 1\n  }\n}\n"
    );
    // Absent key: warning, no write.
    let (text, patch, _) = run(
        "{\"a\":{\"x\":1}}",
        "root.a",
        Op::SetRemove,
        value("\"gone\""),
    );
    assert_eq!(text, "{\"a\":{\"x\":1}}");
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
    // A non-string value cannot name a key.
    let err = a
        .plan(&doc, &path("root.a"), Op::SetRemove, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    // -= on a missing key is a warning, no write.
    let (text, patch, _) = run("{\"a\":{}}", "root.a.b", Op::SetRemove, value("1"));
    assert_eq!(text, "{\"a\":{}}");
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
}

#[test]
fn remove_array_element_with_its_comma() {
    // First, middle and last element; minified, no dangling comma.
    assert_eq!(
        run_ok("{\"a\":[1,2,3]}", "root.a", Op::SetRemove, value("1")),
        "{\"a\":[2,3]}"
    );
    assert_eq!(
        run_ok("{\"a\":[1,2,3]}", "root.a", Op::SetRemove, value("2")),
        "{\"a\":[1,3]}"
    );
    assert_eq!(
        run_ok("{\"a\":[1,2,3]}", "root.a", Op::SetRemove, value("3")),
        "{\"a\":[1,2]}"
    );
    assert_eq!(
        run_ok("{\"a\":[1]}", "root.a", Op::SetRemove, value("1")),
        "{\"a\":[]}"
    );
    // Pretty array: the whole line goes.
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n    1,\n    2,\n    3\n  ]\n}\n",
            "root.a",
            Op::SetRemove,
            value("2")
        ),
        "{\n  \"a\": [\n    1,\n    3\n  ]\n}\n"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n    1,\n    2\n  ]\n}\n",
            "root.a",
            Op::SetRemove,
            value("2")
        ),
        "{\n  \"a\": [\n    1\n  ]\n}\n"
    );
    // A single pretty element is removed with its line.
    assert_eq!(
        run_ok(
            "{\n  \"a\": [\n    1\n  ]\n}\n",
            "root.a",
            Op::SetRemove,
            value("1")
        ),
        "{\n  \"a\": [\n  ]\n}\n"
    );
}

#[test]
fn remove_absent_element_is_a_noop_warning() {
    let (text, patch, _) = run("{\"a\":[1,2]}", "root.a", Op::SetRemove, value("9"));
    assert_eq!(text, "{\"a\":[1,2]}");
    assert!(patch.is_noop());
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
}

#[test]
fn remove_object_key_with_its_comma() {
    // Deleting a key: the target is the object, the value names the key (`-= "key"`).
    assert_eq!(
        run_ok("{\"a\":1,\"b\":2}", "root", Op::SetRemove, value("\"a\"")),
        "{\"b\":2}"
    );
    assert_eq!(
        run_ok("{\"a\":1,\"b\":2}", "root", Op::SetRemove, value("\"b\"")),
        "{\"a\":1}"
    );
    assert_eq!(
        run_ok("{\"a\":1}", "root", Op::SetRemove, value("\"a\"")),
        "{}"
    );
    assert_eq!(
        run_ok(
            "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
            "root",
            Op::SetRemove,
            value("\"a\"")
        ),
        "{\n  \"b\": 2\n}\n"
    );
    assert_eq!(
        run_ok("{\n  \"a\": 1\n}\n", "root", Op::SetRemove, value("\"a\"")),
        "{\n}\n"
    );
    // A nested key is deleted through its object's path.
    assert_eq!(
        run_ok(
            "{\"daemon\":{\"x\":1,\"log\":\"info\"}}",
            "root.daemon",
            Op::SetRemove,
            value("\"log\"")
        ),
        "{\"daemon\":{\"x\":1}}"
    );
    // Removing a key whose value is a list at element level: `-=` on the member removes the
    // element from that list, never the key.
    assert_eq!(
        run_ok("{\"a\":[1,2]}", "root.a", Op::SetRemove, value("1")),
        "{\"a\":[2]}"
    );
    // `-=` on a scalar member is not a delete: E_UNSUPPORTED names the op and the target.
    let a = adapter();
    let doc = a.parse(b"{\"a\":1,\"b\":2}").unwrap();
    let err = a
        .plan(&doc, &path("root.a"), Op::SetRemove, &value("null"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("-="));
    // Root-level `+=` on an object adds entries; root-level `+=` on an array appends.
    assert_eq!(
        run_ok("{\"a\":1}", "root", Op::SetAppend, value("{\"b\":2}")),
        "{\"a\":1,\"b\":2}"
    );
    assert_eq!(
        run_ok("[1,2]", "root", Op::SetAppend, value("3")),
        "[1,2,3]"
    );
    assert_eq!(run_ok("[1,2]", "root", Op::SetRemove, value("1")), "[2]");
}

// ---------------------------------------------------------------------------
// ++/-= refusals: E_UNSUPPORTED where the target is not a list or object
// ---------------------------------------------------------------------------

#[test]
fn append_and_remove_on_a_scalar_are_unsupported() {
    let a = adapter();
    let doc = a.parse(b"{\"a\":\"x\",\"n\":1}").unwrap();
    for (target, op) in [
        ("root.a", Op::SetAppend),
        ("root.a", Op::SetRemove),
        ("root.n", Op::SetAppend),
    ] {
        let err = a.plan(&doc, &path(target), op, &value("1")).unwrap_err();
        assert_eq!(code(&err), ErrorCode::Unsupported, "{target} {op}");
        let text = message(&err);
        assert!(text.contains("not supported"), "{text}");
        assert!(text.contains(op.symbol()), "{text}");
    }
    // `+=` on an existing member whose value is an object adds the value's entries; a non-object
    // value is refused, and a missing target is E_NOT_FOUND.
    let err = a
        .plan(&doc, &path("root.nope"), Op::SetAppend, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NotFound);
    let doc2 = a.parse(b"{\"a\":{\"x\":1}}").unwrap();
    let err = a
        .plan(&doc2, &path("root.a"), Op::SetAppend, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    let err = a
        .plan(&doc2, &path("root.a"), Op::SetAppend, &value("{\"x\":2}"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("already exists"));
}

#[test]
fn non_concrete_and_root_targets_are_unsupported() {
    let a = adapter();
    let doc = a.parse(b"{\"a\":[1]}").unwrap();
    for target in ["root", "root.a[*]", "root.a[0..1]", "root.~"] {
        let err = a
            .plan(&doc, &path(target), Op::Set, &value("1"))
            .unwrap_err();
        assert_eq!(code(&err), ErrorCode::Unsupported, "{target}");
    }
}

// ---------------------------------------------------------------------------
// escapes, non-ASCII, CRLF, BOM
// ---------------------------------------------------------------------------

#[test]
fn unicode_escapes_and_non_ascii_are_preserved() {
    let a = adapter();
    let old = "{\"a\":\"\\u00e9\",\"b\":1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    assert_eq!(
        doc.value_at_selector("a").unwrap(),
        &DataValue::Str("é".into())
    );
    // Setting another member leaves the escape byte-identical.
    assert_eq!(
        run_ok(old, "root.b", Op::Set, value("2")),
        "{\"a\":\"\\u00e9\",\"b\":2}"
    );
    // A new string value is written as UTF-8, never as an escape.
    assert_eq!(
        run_ok(old, "root.a", Op::Set, value("\"ü\"")),
        "{\"a\":\"ü\",\"b\":1}"
    );
    // A non-ASCII key is written literally too, and the selector round-trips it.
    let (text, patch, _) = run("{\"caf\\u00e9\":1}", "root.\"café\"", Op::Set, value("2"));
    assert_eq!(text, "{\"caf\\u00e9\":2}");
    assert_eq!(patch.anchor.selector, "\"café\"");
    // Surrogate pairs decode to one scalar value.
    let doc = a.parse(b"\"\\ud83d\\ude00\"").unwrap();
    assert_eq!(
        doc.value(),
        &DataValue::Str("😀".chars().next().unwrap().to_string())
    );
}

#[test]
fn crlf_file_keeps_crlf_on_set() {
    let doc_text = "{\r\n  \"a\": 1,\r\n  \"b\": 2\r\n}\r\n";
    let out = run_ok(doc_text, "root.a", Op::Set, value("10"));
    assert_eq!(out, "{\r\n  \"a\": 10,\r\n  \"b\": 2\r\n}\r\n");
}

#[test]
fn bom_file_keeps_bom_and_bom_is_required() {
    let a = adapter();
    let old = "\u{feff}{\"a\":1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    assert!(doc.has_bom());
    assert_eq!(doc.text(), "{\"a\":1}");
    let (text, patch, _) = run(old, "root.a", Op::Set, value("2"));
    assert_eq!(text, "\u{feff}{\"a\":2}");
    assert!(text.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    // W5: a result that dropped the BOM is refused.
    let new = "{\"a\":2}";
    let mut stripped = patch.clone();
    stripped.result_hash = content_hash(new.as_bytes());
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &stripped)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    assert!(message(&err).contains("W5"));
    // ...and so is a result that added one to a BOM-less file.
    let plain = "{\"a\":1}";
    let pdoc = a.parse(plain.as_bytes()).unwrap();
    let ppatch = a
        .plan(&pdoc, &path("root.a"), Op::Set, &value("2"))
        .unwrap();
    let with_bom = "\u{feff}{\"a\":2}";
    let mut forged = ppatch.clone();
    forged.result_hash = content_hash(with_bom.as_bytes());
    let err = a
        .validate(plain.as_bytes(), with_bom.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
}

// ---------------------------------------------------------------------------
// JSONC refused, never fixed
// ---------------------------------------------------------------------------

#[test]
fn jsonc_line_and_block_comments_are_refused_with_line_col() {
    let a = adapter();
    let line_comment = "{\n  // a note\n  \"a\": 1\n}";
    let err = a.parse(line_comment.as_bytes()).unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    let payload = err.to_payload();
    let span = payload.span.expect("span");
    assert_eq!((span.line, span.col), (2, 3));
    assert!(payload.message.contains("2:3"));
    assert!(payload.message.contains("JSONC"), "{}", payload.message);
    // The file is not modified: no write path was involved, and parsing again still fails.
    assert!(a.parse(line_comment.as_bytes()).is_err());

    let block_comment = "{\"a\": 1 /* note */}";
    let err = a.parse(block_comment.as_bytes()).unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    let span = err.to_payload().span.expect("span");
    assert_eq!((span.line, span.col), (1, 9));

    let trailing_comment = "{\"a\": 1}\n// after\n";
    let err = a.parse(trailing_comment.as_bytes()).unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    assert_eq!(err.to_payload().span.unwrap().line, 2);
}

#[test]
fn jsonc_trailing_commas_are_refused_not_fixed() {
    let a = adapter();
    let err = a.parse(b"{\"a\": 1,}").unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    let payload = err.to_payload();
    let span = payload.span.expect("span");
    assert_eq!((span.line, span.col), (1, 8));
    assert!(
        payload.message.contains("trailing comma"),
        "{}",
        payload.message
    );

    let err = a.parse(b"[1, 2,\n]").unwrap_err();
    assert_eq!(code(&err), ErrorCode::UnsupportedFormat);
    let span = err.to_payload().span.expect("span");
    assert_eq!((span.line, span.col), (1, 6));
}

// ---------------------------------------------------------------------------
// validate: W1–W6
// ---------------------------------------------------------------------------

#[test]
fn validate_rejects_w1_reparse_failure() {
    let a = adapter();
    let old = "{\"a\":1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let anchor = patch.anchor.clone();
    let bad_patch = Patch {
        replacement: "4 5".into(),
        result_hash: content_hash(b"{\"a\":4 5}"),
        ..Patch { anchor, ..patch }
    };
    assert!(!bad_patch.anchor.selector.is_empty());
    let err = a
        .validate(old.as_bytes(), b"{\"a\":4 5}", &bad_patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W1"), "{}", message(&err));
}

#[test]
fn validate_rejects_w3_untouched_region_changes() {
    let a = adapter();
    let old = "{\"a\": 1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    // The new bytes are valid JSON and carry the right value, but reformat the untouched space.
    let new = "{\"a\":  2}";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new.as_bytes());
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W3"), "{}", message(&err));
    // Every byte outside the replaced value is identical in the planned result.
    let new = apply(&a, old.as_bytes(), &doc, &patch);
    assert_eq!(new, b"{\"a\": 2}");
    let range = resolve_range(&doc, &patch.anchor).unwrap();
    assert_eq!(&old.as_bytes()[..range.start], &new[..range.start]);
    assert_eq!(
        &old.as_bytes()[range.end..],
        &new[range.start + patch.replacement.len()..]
    );
}

#[test]
fn validate_rejects_w4_foreign_line_endings_in_the_replacement() {
    let a = adapter();
    let old = "{\r\n  \"a\": 1\r\n}\r\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let anchor = patch.anchor.clone();
    let new = "{\r\n  \"a\": 2\n\r\n}\r\n";
    let forged = Patch {
        replacement: "2\n".into(),
        result_hash: content_hash(new.as_bytes()),
        ..Patch { anchor, ..patch }
    };
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W4"), "{}", message(&err));
}

#[test]
fn validate_rejects_a_wrong_result_hash() {
    let a = adapter();
    let old = "{\"a\":1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    let mut patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let new = apply(&a, old.as_bytes(), &doc, &patch);
    patch.result_hash[0] ^= 0xFF;
    let err = a.validate(old.as_bytes(), &new, &patch).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("result hash"));
}

#[test]
fn validate_rejects_a_vanished_anchor_with_e_anchor_gone() {
    let a = adapter();
    let old = "{\"a\":{\"b\":1}}";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.a.b"), Op::Set, &value("2"))
        .unwrap();
    let moved = a.parse(b"{\"a\":{}}").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
    // The same failure surfaces from validate when the file changed under the patch.
    let err = a
        .validate(b"{\"a\":{}}", b"{\"a\":{\"b\":2}}", &patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
}

#[test]
fn validate_enforces_the_w6_parse_cap() {
    let small = JsonAdapter::with_parse_cap(16);
    let err = small.parse(b"{\"a\":\"0123456789abcdef\"}").unwrap_err();
    assert_eq!(code(&err), ErrorCode::TooLarge);
    assert!(message(&err).contains("W6"));
    assert!(small.parse(b"{\"a\":1}").is_ok());

    let old = "{\"a\":1}";
    let doc = small.parse(old.as_bytes()).unwrap();
    let new = "{\"a\":123456789012}";
    let patch = Patch {
        file: std::path::PathBuf::new(),
        base_hash: content_hash(old.as_bytes()),
        anchor: codex_formats::Anchor::new(AnchorKind::ObjectMember, "a"),
        replacement: "123456789012".into(),
        warnings: Vec::new(),
        result_hash: content_hash(new.as_bytes()),
    };
    assert!(!resolve_range(&doc, &patch.anchor).unwrap().is_empty());
    let err = small
        .validate(old.as_bytes(), new.as_bytes(), &patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::TooLarge);
    assert!(message(&err).contains("W6"));
}

#[test]
fn w2_type_strict_string_is_not_number() {
    assert_ne!(DataValue::Int(4), DataValue::Str("4".into()));
    let a = adapter();
    let doc = a.parse(b"{\"n\":1}").unwrap();
    let patch = a
        .plan(&doc, &path("root.n"), Op::Set, &DataValue::Str("4".into()))
        .unwrap();
    assert_eq!(patch.replacement, "\"4\"");
    let new = apply(&a, b"{\"n\":1}", &doc, &patch);
    assert_eq!(new, b"{\"n\":\"4\"}");
    let new_doc = a.parse(&new).unwrap();
    assert_eq!(
        new_doc.value_at_selector("n").unwrap(),
        &DataValue::Str("4".into())
    );
    assert_ne!(new_doc.value_at_selector("n").unwrap(), &DataValue::Int(4));
    // And a number value never serialises as a string.
    let patch = a
        .plan(&doc, &path("root.n"), Op::Set, &DataValue::Int(4))
        .unwrap();
    assert_eq!(patch.replacement, "4");
}

// ---------------------------------------------------------------------------
// parse: strict JSON, spans, encoding, depth, sniff
// ---------------------------------------------------------------------------

#[test]
fn parse_errors_carry_code_span_and_line_col() {
    let a = adapter();
    let cases: [(&str, &str); 6] = [
        ("{\"a\":}", "expected a JSON value"),
        ("{\"a\" 1}", "expected `:`"),
        ("{\"a\": 01}", "leading zero"),
        ("{\"a\": \"\\x\"}", "invalid escape"),
        ("{\"a\": \"\\ud800\"}", "surrogate"),
        ("[1, 2", "unterminated array"),
    ];
    for (input, needle) in cases {
        let err = a.parse(input.as_bytes()).unwrap_err();
        assert_eq!(code(&err), ErrorCode::Parse, "{input}");
        assert_eq!(
            err.class(),
            codex_proto::ContractErrorClass::Invalid,
            "{input}"
        );
        let payload = err.to_payload();
        let text = payload.message.clone();
        assert!(text.contains(needle), "{input}: {text}");
        let span = payload.span.unwrap_or_else(|| panic!("{input}: no span"));
        assert!(span.start <= input.len() as u32, "{input}");
    }
    // A span points into the input: the error in `{\n  "a": [1,,2]\n}` is on line 2.
    let err = a.parse(b"{\n  \"a\": [1,,2]\n}").unwrap_err();
    let span = err.to_payload().span.unwrap();
    assert_eq!(span.line, 2);
    // Empty input and trailing garbage are parse errors too.
    assert_eq!(code(&a.parse(b"").unwrap_err()), ErrorCode::Parse);
    assert_eq!(code(&a.parse(b"\"a\" 1").unwrap_err()), ErrorCode::Parse);
    // Numbers out of f64 range are refused like the M0 parser does.
    assert_eq!(code(&a.parse(b"[1e999]").unwrap_err()), ErrorCode::Parse);
    assert!(a.parse(b"[1e308]").is_ok());
}

#[test]
fn non_utf8_and_utf16_files_are_e_encoding() {
    let a = adapter();
    let err = a.parse(&[b'{', 0xFF, b'}']).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    assert!(err.to_payload().span.is_some());
    let err = a.parse(&[0xFF, 0xFE, b'{', b'}']).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    let err = a.parse(&[0xFE, 0xFF, 0x00, b'{']).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    // W5 in validate: old is fine, new is not UTF-8.
    let old = "{\"a\":1}";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let err = a
        .validate(old.as_bytes(), &[b'{', 0xFF, b'}'], &patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
}

#[test]
fn deep_nesting_is_a_parse_error_not_a_stack_overflow() {
    let a = adapter();
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    let err = a.parse(deep.as_bytes()).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Parse);
    assert!(message(&err).contains("nesting"), "{}", message(&err));
    // Within the bound it parses.
    let ok = format!("{}{}", "[".repeat(8), "]".repeat(8));
    assert!(a.parse(ok.as_bytes()).is_ok());
}

#[test]
fn sniff_reads_the_first_significant_byte_and_the_hint() {
    let a = adapter();
    assert_eq!(a.sniff(b"{\"a\":1}", None), Confidence::Strong);
    assert_eq!(a.sniff(b"  \n\t[1,2]", None), Confidence::Strong);
    assert_eq!(
        a.sniff("\u{feff}{\"a\":1}".as_bytes(), None),
        Confidence::Strong
    );
    assert_eq!(a.sniff(b"\"x\"", Some(".json")), Confidence::Weak);
    assert_eq!(a.sniff(b"42", Some("json")), Confidence::Weak);
    assert_eq!(a.sniff(b"\"x\"", None), Confidence::No);
    assert_eq!(a.sniff(b"a = 1", Some(".toml")), Confidence::No);
    assert_eq!(a.id(), "json");
}

#[test]
fn capabilities_match_the_7_3_json_row() {
    let caps = adapter().capabilities();
    assert!(caps.writable);
    assert!(!caps.comment_preserving);
    assert!(!caps.block_granular);
    assert!(caps.needs_cst);
    assert_eq!(JsonAdapter::new().parse_cap(), 4 * 1024 * 1024);
}

#[test]
fn cst_lite_spans_cover_members_keys_and_values() {
    let a = adapter();
    let text = "{\"a\":1,\"b\":[true,null]}";
    let doc = a.parse(text.as_bytes()).unwrap();
    let root = doc.root();
    assert_eq!(root.kind, codex_formats::NodeKind::Object);
    assert_eq!(root.span, ByteRange::new(0, text.len()));
    assert_eq!(root.children.len(), 2);
    let first = &root.children[0];
    assert_eq!(first.kind, codex_formats::NodeKind::Member);
    assert_eq!(first.name.as_deref(), Some("a"));
    assert_eq!(first.key, Some(ByteRange::new(1, 4)));
    assert_eq!(first.span, ByteRange::new(1, 6));
    assert_eq!(first.span.slice(text.as_bytes()).unwrap(), b"\"a\":1");
    let second = &root.children[1];
    assert_eq!(second.name.as_deref(), Some("b"));
    let array = second.member_value().unwrap();
    assert_eq!(array.kind, codex_formats::NodeKind::Array);
    assert_eq!(array.children.len(), 2);
    assert_eq!(
        array.children[0].span.slice(text.as_bytes()).unwrap(),
        b"true"
    );
}

#[test]
fn patch_file_comes_from_the_document() {
    let a = adapter();
    let doc = a
        .parse(b"{\"a\":1}")
        .unwrap()
        .with_file("/tmp/example.json");
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    assert_eq!(patch.file.to_str(), Some("/tmp/example.json"));
    assert_eq!(patch.base_hash, content_hash(b"{\"a\":1}"));
    assert_eq!(patch.result_hash, content_hash(b"{\"a\":2}"));
}

#[test]
fn duplicate_keys_resolve_to_the_last_member() {
    let a = adapter();
    let text = "{\"a\":1,\"a\":2}";
    let doc = a.parse(text.as_bytes()).unwrap();
    assert_eq!(doc.value_at_selector("a").unwrap(), &DataValue::Int(2));
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("9")).unwrap();
    let range = resolve_range(&doc, &patch.anchor).unwrap();
    assert_eq!(range.slice(text.as_bytes()).unwrap(), b"2");
    let new = apply(&a, text.as_bytes(), &doc, &patch);
    assert_eq!(new, b"{\"a\":1,\"a\":9}");
}
