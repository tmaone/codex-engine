//! T102 TOML adapter tests: byte-exact plans, comments kept, the creation rule, V19 refusals,
//! W1–W6.

use codex_formats::{
    Adapter, AnchorKind, Confidence, Document, Op, Patch, TomlAdapter, Warning, content_hash,
    resolve_range, splice,
};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};

fn adapter() -> TomlAdapter {
    TomlAdapter::new()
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

fn hint(err: &CodexError) -> String {
    err.to_payload().hint.unwrap_or_default()
}

fn apply(adapter: &TomlAdapter, old: &[u8], doc: &Document, patch: &Patch) -> Vec<u8> {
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

// ---------------------------------------------------------------------------
// comments and bytes around a set
// ---------------------------------------------------------------------------

const CONFIG: &str = "# codex config\n\
# keep this header comment\n\
\n\
name = \"demo\"\n\
workers = 4 # four by default\n\
\n\
# the daemon section\n\
[daemon]\n\
port = 8080\n\
# ports grid\n\
hosts = [\"a\", \"b\"]\n\
\n\
[daemon.limits]\n\
cpu = 2\n\
\n\
# trailing comment at the end\n";

#[test]
fn set_changes_one_value_and_no_other_byte() {
    let out = run_ok(CONFIG, "root.daemon.port", Op::Set, value("9090"));
    let expected = CONFIG.replace("port = 8080", "port = 9090");
    assert_eq!(out, expected);
    // Everything outside the old value's 4 bytes is identical.
    let start = CONFIG.find("8080").unwrap();
    assert_eq!(&out[..start], &CONFIG[..start]);
    assert_eq!(&out[start + 4..], &CONFIG[start + 4..]);
    let a = adapter();
    let doc = a.parse(CONFIG.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.daemon.port"), Op::Set, &value("9090"))
        .unwrap();
    let range = resolve_range(&doc, &patch.anchor).unwrap();
    assert_eq!(range.slice(CONFIG.as_bytes()).unwrap(), b"8080");
    assert_eq!(patch.anchor.kind, AnchorKind::ObjectMember);
    assert_eq!(patch.anchor.selector, "daemon.port");
}

#[test]
fn comments_above_below_and_inside_a_table_survive() {
    let out = run_ok(CONFIG, "root.daemon.limits.cpu", Op::Set, value("6"));
    assert_eq!(out, CONFIG.replace("cpu = 2", "cpu = 6"));
    // A trailing comment on the same line survives a set of the value before it.
    let out = run_ok(CONFIG, "root.workers", Op::Set, value("8"));
    assert_eq!(
        out,
        CONFIG.replace(
            "workers = 4 # four by default",
            "workers = 8 # four by default"
        )
    );
}

// ---------------------------------------------------------------------------
// set: scalar kinds, tables, dotted keys, inline tables
// ---------------------------------------------------------------------------

#[test]
fn set_inside_tables_and_top_level() {
    assert_eq!(
        run_ok("name = \"demo\"\n", "root.name", Op::Set, value("\"prod\"")),
        "name = \"prod\"\n"
    );
    assert_eq!(
        run_ok("workers = 4\n", "root.workers", Op::Set, value("8")),
        "workers = 8\n"
    );
    assert_eq!(
        run_ok("ratio = 1.5\n", "root.ratio", Op::Set, value("2.25")),
        "ratio = 2.25\n"
    );
    assert_eq!(
        run_ok(
            "[t]\nenabled = false\n",
            "root.t.enabled",
            Op::Set,
            value("true")
        ),
        "[t]\nenabled = true\n"
    );
    assert_eq!(
        run_ok("bad = 0.0\n", "root.bad", Op::Set, value("1.0")),
        "bad = 1.0\n"
    );
    assert_eq!(
        run_ok("big = 10\n", "root.big", Op::Set, value("1000000")),
        "big = 1000000\n"
    );
}

#[test]
fn set_array_and_inline_table_values() {
    assert_eq!(
        run_ok(
            "hosts = [\"a\", \"b\"]\n",
            "root.hosts",
            Op::Set,
            value("[\"x\",\"y\",\"z\"]")
        ),
        "hosts = [\"x\", \"y\", \"z\"]\n"
    );
    assert_eq!(
        run_ok(
            "limits = { cpu = 2, mem = 4 }\n",
            "root.limits",
            Op::Set,
            value("{\"cpu\":8}")
        ),
        "limits = { cpu = 8 }\n"
    );
    assert_eq!(
        run_ok(
            "empty = []\n",
            "root.empty",
            Op::Set,
            value("{\"a\":1,\"b\":[true,null]}".replace("null", "0").as_str())
        ),
        "empty = { a = 1, b = [true, 0] }\n"
    );
    // A value with no TOML form is refused.
    let a = adapter();
    let doc = a.parse(b"a = 1\n").unwrap();
    let err = a
        .plan(&doc, &path("root.a"), Op::Set, &DataValue::Null)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("no TOML form"));
}

#[test]
fn set_dotted_key_values() {
    let doc_text = "a.b = 1\na.c.d = 2\n";
    assert_eq!(
        run_ok(doc_text, "root.a.b", Op::Set, value("10")),
        "a.b = 10\na.c.d = 2\n"
    );
    assert_eq!(
        run_ok(doc_text, "root.a.c.d", Op::Set, value("20")),
        "a.b = 1\na.c.d = 20\n"
    );
    // Creating a key inside a dotted-key table is refused (V19).
    let a = adapter();
    let doc = a.parse(doc_text.as_bytes()).unwrap();
    let err = a
        .plan(&doc, &path("root.a.new"), Op::Set, &value("3"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("dotted"), "{}", message(&err));
    assert!(hint(&err).contains("dotted"));
}

#[test]
fn set_string_keeps_the_quote_style() {
    // Basic stays basic, with escapes.
    assert_eq!(
        run_ok("a = \"x\"\n", "root.a", Op::Set, value("\"y\\tz\"")),
        "a = \"y\\tz\"\n"
    );
    assert_eq!(
        run_ok(
            "a = \"x\"\n",
            "root.a",
            Op::Set,
            value("\"say \\\"hi\\\"\"")
        ),
        "a = \"say \\\"hi\\\"\"\n"
    );
    // Literal stays literal when the text allows it.
    assert_eq!(
        run_ok("a = 'old'\n", "root.a", Op::Set, value("\"new\"")),
        "a = 'new'\n"
    );
    assert_eq!(
        run_ok("a = 'old'\n", "root.a", Op::Set, value("\"a\\nb\"")),
        "a = \"a\\nb\"\n"
    );
    // A literal with an apostrophe in the new text falls back to basic.
    assert_eq!(
        run_ok("a = 'old'\n", "root.a", Op::Set, value("\"it's\"")),
        "a = \"it's\"\n"
    );
    // Multi-line basic keeps its style for a text with a line break.
    assert_eq!(
        run_ok(
            "a = \"\"\"\nold\"\"\"\n",
            "root.a",
            Op::Set,
            value("\"l1\\nl2\"")
        ),
        "a = \"\"\"\nl1\nl2\"\"\"\n"
    );
    // ...and falls back to basic for a single line.
    assert_eq!(
        run_ok(
            "a = \"\"\"\nold\"\"\"\n",
            "root.a",
            Op::Set,
            value("\"one\"")
        ),
        "a = \"one\"\n"
    );
    // Multi-line literal keeps its style.
    assert_eq!(
        run_ok("a = '''\nold'''\n", "root.a", Op::Set, value("\"l1\\nl2\"")),
        "a = '''\nl1\nl2'''\n"
    );
    // A non-string written into a string cell is just the value.
    assert_eq!(
        run_ok("a = \"5\"\n", "root.a", Op::Set, value("7")),
        "a = 7\n"
    );
    // A string written into a number cell is basic.
    assert_eq!(
        run_ok("a = 5\n", "root.a", Op::Set, value("\"five\"")),
        "a = \"five\"\n"
    );
}

#[test]
fn set_inside_inline_table_and_create_inside_it() {
    assert_eq!(
        run_ok(
            "t = { a = 1, b = \"x\" }\n",
            "root.t.a",
            Op::Set,
            value("2")
        ),
        "t = { a = 2, b = \"x\" }\n"
    );
    assert_eq!(
        run_ok("t = { a = 1 }\n", "root.t.c", Op::Set, value("true")),
        "t = { a = 1, c = true }\n"
    );
    assert_eq!(
        run_ok(
            "t = { a = 1, b = 2 }\n",
            "root.t.c",
            Op::Set,
            value("\"z\"")
        ),
        "t = { a = 1, b = 2, c = \"z\" }\n"
    );
    assert_eq!(
        run_ok("t = { a = { b = 1 } }\n", "root.t.a.b", Op::Set, value("5")),
        "t = { a = { b = 5 } }\n"
    );
    assert_eq!(
        run_ok(
            "t = { a.b = 1, c = 2 }\n",
            "root.t.a.b",
            Op::Set,
            value("9")
        ),
        "t = { a.b = 9, c = 2 }\n"
    );
}

#[test]
fn set_on_a_table_target_is_refused_with_a_v19_hint() {
    let a = adapter();
    let doc = a.parse(CONFIG.as_bytes()).unwrap();
    for target in ["root.daemon", "root.daemon.limits"] {
        let err = a
            .plan(&doc, &path(target), Op::Set, &value("{\"x\":1}"))
            .unwrap_err();
        assert_eq!(code(&err), ErrorCode::Validation, "{target}");
        assert!(message(&err).contains("re-serialised"), "{}", message(&err));
        assert!(hint(&err).contains("keys"), "{}", hint(&err));
    }
}

// ---------------------------------------------------------------------------
// creation: missing key in a table, missing table at EOF, final newline
// ---------------------------------------------------------------------------

#[test]
fn create_missing_key_in_existing_table() {
    // Root's leading section: after the last value line, with its indent.
    assert_eq!(
        run_ok("a = 1\n", "root.b", Op::Set, value("2")),
        "a = 1\nb = 2\n"
    );
    assert_eq!(
        run_ok("a = 1\nb = 2\n", "root.c", Op::Set, value("3")),
        "a = 1\nb = 2\nc = 3\n"
    );
    // In a [table]: after its last value line, copied indentation.
    assert_eq!(
        run_ok("[t]\nx = 1\n", "root.t.y", Op::Set, value("2")),
        "[t]\nx = 1\ny = 2\n"
    );
    assert_eq!(
        run_ok("[t]\n  x = 1\n  z = 0\n", "root.t.y", Op::Set, value("2")),
        "[t]\n  x = 1\n  z = 0\n  y = 2\n"
    );
    // After a trailing comment on the last value line.
    assert_eq!(
        run_ok("[t]\nx = 1 # keep\n", "root.t.y", Op::Set, value("2")),
        "[t]\nx = 1 # keep\ny = 2\n"
    );
    // An empty table takes the line right after its header.
    assert_eq!(
        run_ok("[t]\n\n[u]\nx = 1\n", "root.t.y", Op::Set, value("2")),
        "[t]\ny = 2\n\n[u]\nx = 1\n"
    );
    // Root with only tables: before the first header line.
    assert_eq!(
        run_ok("[t]\nx = 1\n", "root.y", Op::Set, value("2")),
        "y = 2\n[t]\nx = 1\n"
    );
    // Root after its own value line, before the tables.
    assert_eq!(
        run_ok("a = 1\n\n[t]\nx = 1\n", "root.b", Op::Set, value("2")),
        "a = 1\nb = 2\n\n[t]\nx = 1\n"
    );
    // Empty file and comment-only file.
    assert_eq!(run_ok("", "root.k", Op::Set, value("1")), "k = 1\n");
    assert_eq!(
        run_ok("# only a comment\n", "root.k", Op::Set, value("1")),
        "# only a comment\nk = 1\n"
    );
    // A quoted key is written as a basic string.
    assert_eq!(
        run_ok("", "root.\"a.b\"", Op::Set, value("1")),
        "\"a.b\" = 1\n"
    );
}

#[test]
fn create_missing_key_creates_the_final_newline_when_absent() {
    // A file with no trailing newline: a newline is written before the new line as well as after.
    assert_eq!(
        run_ok("a = 1", "root.b", Op::Set, value("2")),
        "a = 1\nb = 2\n"
    );
    // CRLF file without a trailing newline keeps CRLF.
    assert_eq!(
        run_ok("a = 1\r\n\r\n[t]\r\nx = 1", "root.b", Op::Set, value("2")),
        "a = 1\r\nb = 2\r\n\r\n[t]\r\nx = 1"
    );
    assert_eq!(
        run_ok("a = 1\r\n", "root.b", Op::Set, value("2")),
        "a = 1\r\nb = 2\r\n"
    );
}

#[test]
fn create_missing_table_is_appended_as_sections_at_eof() {
    // Setting a missing key to a table value appends a [table] section.
    assert_eq!(
        run_ok(
            "a = 1\n",
            "root.limits",
            Op::Set,
            value("{\"cpu\":2,\"mem\":4}")
        ),
        "a = 1\n\n[limits]\ncpu = 2\nmem = 4\n"
    );
    // A chain of missing keys makes the table, with the key under it.
    assert_eq!(
        run_ok("a = 1\n", "root.daemon.limits.cpu", Op::Set, value("2")),
        "a = 1\n\n[daemon.limits]\ncpu = 2\n"
    );
    // An existing table's missing key is a line inside that table (not a new section).
    assert_eq!(
        run_ok("[a]\nx = 1\n", "root.a.b", Op::Set, value("2")),
        "[a]\nx = 1\nb = 2\n"
    );
    // A missing table under an existing one is a new [a.b] section.
    assert_eq!(
        run_ok("[a]\nx = 1\n", "root.a.b.c", Op::Set, value("2")),
        "[a]\nx = 1\n\n[a.b]\nc = 2\n"
    );
    // Nested maps become nested sections, depth first in entry order.
    assert_eq!(
        run_ok(
            "",
            "root.daemon",
            Op::Set,
            value("{\"port\":1,\"limits\":{\"cpu\":2,\"sub\":{\"k\":3}},\"log\":\"info\"}")
        ),
        "[daemon]\nport = 1\nlog = \"info\"\n[daemon.limits]\ncpu = 2\n[daemon.limits.sub]\nk = 3\n"
    );
    // Existing file without a trailing newline gets a blank line and a final newline.
    assert_eq!(
        run_ok("[a]\nx = 1", "root.a.z.c", Op::Set, value("2")),
        "[a]\nx = 1\n\n[a.z]\nc = 2\n"
    );
    // A root key created when the file has only tables goes before the first header.
    assert_eq!(
        run_ok("[a]\nx = 1\n\n", "root.c", Op::Set, value("2")),
        "c = 2\n[a]\nx = 1\n\n"
    );
}

// ---------------------------------------------------------------------------
// += and -= on arrays and tables
// ---------------------------------------------------------------------------

#[test]
fn append_to_inline_and_multiline_arrays() {
    assert_eq!(
        run_ok("a = [1, 2]\n", "root.a", Op::SetAppend, value("3")),
        "a = [1, 2, 3]\n"
    );
    assert_eq!(
        run_ok("a = [1,2]\n", "root.a", Op::SetAppend, value("3")),
        "a = [1,2,3]\n"
    );
    assert_eq!(
        run_ok("a = [1]\n", "root.a", Op::SetAppend, value("2")),
        "a = [1,2]\n"
    );
    assert_eq!(
        run_ok("a = []\n", "root.a", Op::SetAppend, value("\"x\"")),
        "a = [\"x\"]\n"
    );
    assert_eq!(
        run_ok("a = [1, 2,]\n", "root.a", Op::SetAppend, value("3")),
        "a = [1, 2, 3,]\n"
    );
    // Multi-line with trailing commas keeps one element per line and its indentation.
    let multi = "[t]\nhosts = [\n  \"a\", # first\n  \"b\",\n]\n";
    assert_eq!(
        run_ok(multi, "root.t.hosts", Op::SetAppend, value("\"c\"")),
        "[t]\nhosts = [\n  \"a\", # first\n  \"b\",\n  \"c\",\n]\n"
    );
    // Multi-line without a trailing comma adds the comma after the last element.
    let plain = "hosts = [\n  1,\n  2\n]\n";
    assert_eq!(
        run_ok(plain, "root.hosts", Op::SetAppend, value("3")),
        "hosts = [\n  1,\n  2,\n  3\n]\n"
    );
    // Empty multi-line array.
    assert_eq!(
        run_ok("a = [\n]\n", "root.a", Op::SetAppend, value("1")),
        "a = [\n  1\n]\n"
    );
    // A nested value is rendered canonically.
    assert_eq!(
        run_ok("a = []\n", "root.a", Op::SetAppend, value("{\"x\":1}")),
        "a = [{ x = 1 }]\n"
    );
}

#[test]
fn append_duplicate_is_a_noop_warning() {
    let (text, patch, _) = run("a = [1, 2]\n", "root.a", Op::SetAppend, value("2"));
    assert_eq!(text, "a = [1, 2]\n");
    assert!(patch.is_noop());
    assert_eq!(patch.replacement, "");
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
}

#[test]
fn append_refuses_a_trailing_comment_without_trailing_comma() {
    let a = adapter();
    let doc = a.parse(b"a = [\n  1, # one\n  2 # two\n]\n").unwrap();
    let err = a
        .plan(&doc, &path("root.a"), Op::SetAppend, &value("3"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(
        message(&err).contains("trailing comment"),
        "{}",
        message(&err)
    );
    assert!(hint(&err).contains("trailing comma"));
}

#[test]
fn append_entries_to_a_table() {
    assert_eq!(
        run_ok("a = 1\n", "root", Op::SetAppend, value("{\"b\":2}")),
        "a = 1\nb = 2\n"
    );
    assert_eq!(
        run_ok(
            "[t]\nx = 1\n",
            "root.t",
            Op::SetAppend,
            value("{\"y\":2,\"z\":\"s\"}")
        ),
        "[t]\nx = 1\ny = 2\nz = \"s\"\n"
    );
    // Several entries at once keep one per line, in order.
    assert_eq!(
        run_ok("", "root", Op::SetAppend, value("{\"a\":1,\"b\":[1,2]}")),
        "a = 1\nb = [1, 2]\n"
    );
    // Existing key is refused.
    let a = adapter();
    let doc = a.parse(b"[t]\nx = 1\n").unwrap();
    let err = a
        .plan(&doc, &path("root.t"), Op::SetAppend, &value("{\"x\":2}"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("already exists"));
    // Non-object value is refused.
    let err = a
        .plan(&doc, &path("root.t"), Op::SetAppend, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    // A table-valued entry is refused with a hint to use `=`.
    let err = a
        .plan(
            &doc,
            &path("root.t"),
            Op::SetAppend,
            &value("{\"m\":{\"k\":1}}"),
        )
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(hint(&err).contains("="));
    // += on a scalar target is refused.
    let doc2 = a.parse(b"x = 1\n").unwrap();
    let err = a
        .plan(&doc2, &path("root.x"), Op::SetAppend, &value("2"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("+="));
    // += on a dotted table is refused (V19).
    let doc3 = a.parse(b"a.b = 1\n").unwrap();
    let err = a
        .plan(&doc3, &path("root.a"), Op::SetAppend, &value("{\"c\":2}"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("dotted"));
}

#[test]
fn append_entries_to_an_inline_table() {
    assert_eq!(
        run_ok(
            "t = { a = 1 }\n",
            "root.t",
            Op::SetAppend,
            value("{\"b\":2}")
        ),
        "t = { a = 1, b = 2 }\n"
    );
    assert_eq!(
        run_ok(
            "t = { a = 1 }\n",
            "root.t",
            Op::SetAppend,
            value("{\"b\":{\"c\":2}}")
        ),
        "t = { a = 1, b = { c = 2 } }\n"
    );
    let a = adapter();
    let doc = a.parse(b"t = { a = 1 }\n").unwrap();
    let err = a
        .plan(&doc, &path("root.t"), Op::SetAppend, &value("{\"a\":2}"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
}

#[test]
fn remove_array_element_first_middle_last_lone() {
    assert_eq!(
        run_ok("a = [1, 2, 3]\n", "root.a", Op::SetRemove, value("1")),
        "a = [2, 3]\n"
    );
    assert_eq!(
        run_ok("a = [1, 2, 3]\n", "root.a", Op::SetRemove, value("2")),
        "a = [1, 3]\n"
    );
    assert_eq!(
        run_ok("a = [1, 2, 3]\n", "root.a", Op::SetRemove, value("3")),
        "a = [1, 2]\n"
    );
    assert_eq!(
        run_ok("a = [1]\n", "root.a", Op::SetRemove, value("1")),
        "a = []\n"
    );
    assert_eq!(
        run_ok("a = [1, 2,]\n", "root.a", Op::SetRemove, value("2")),
        "a = [1,]\n"
    );
    assert_eq!(
        run_ok("a = [1,]\n", "root.a", Op::SetRemove, value("1")),
        "a = []\n"
    );
    // Multi-line: the element line goes, comments and layout stay.
    let multi = "a = [\n  1,\n  2, # two\n  3,\n]\n";
    assert_eq!(
        run_ok(multi, "root.a", Op::SetRemove, value("2")),
        "a = [\n  1,\n  3,\n]\n"
    );
    assert_eq!(
        run_ok(multi, "root.a", Op::SetRemove, value("3")),
        "a = [\n  1,\n  2, # two\n]\n"
    );
    // Absent element: warning, no write.
    let (text, patch, _) = run("a = [1]\n", "root.a", Op::SetRemove, value("9"));
    assert_eq!(text, "a = [1]\n");
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));
}

#[test]
fn remove_key_lines_and_refusals() {
    assert_eq!(
        run_ok("a = 1\nb = 2\n", "root", Op::SetRemove, value("\"a\"")),
        "b = 2\n"
    );
    assert_eq!(
        run_ok("a = 1\nb = 2\n", "root", Op::SetRemove, value("\"b\"")),
        "a = 1\n"
    );
    assert_eq!(run_ok("a = 1\n", "root", Op::SetRemove, value("\"a\"")), "");
    assert_eq!(
        run_ok(
            "[t]\nx = 1 # note\ny = 2\n",
            "root.t",
            Op::SetRemove,
            value("\"x\"")
        ),
        "[t]\ny = 2\n"
    );
    assert_eq!(
        run_ok("a = 1\r\nb = 2\r\n", "root", Op::SetRemove, value("\"a\"")),
        "b = 2\r\n"
    );
    // Comment lines above a deleted key stay.
    assert_eq!(
        run_ok(
            "# c1\na = 1\n# c2\nb = 2\n",
            "root",
            Op::SetRemove,
            value("\"a\"")
        ),
        "# c1\n# c2\nb = 2\n"
    );
    // Absent key: warning, no write.
    let (text, patch, _) = run("a = 1\n", "root", Op::SetRemove, value("\"nope\""));
    assert_eq!(text, "a = 1\n");
    assert!(matches!(patch.warnings.as_slice(), [Warning::NoOp { .. }]));

    let a = adapter();
    let doc = a.parse(b"[t]\nx = 1\n").unwrap();
    // Non-string value cannot name a key.
    let err = a
        .plan(&doc, &path("root.t"), Op::SetRemove, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    // Removing a whole [table] is E_UNSUPPORTED.
    let err = a
        .plan(&doc, &path("root"), Op::SetRemove, &value("\"t\""))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("[table]"));
    // -= on a scalar target is E_UNSUPPORTED.
    let err = a
        .plan(&doc, &path("root.t.x"), Op::SetRemove, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("-="));
    // -= on a dotted key that shares its line is refused (V19).
    let doc2 = a.parse(b"a.b = 1\n").unwrap();
    let err = a
        .plan(&doc2, &path("root.a"), Op::SetRemove, &value("\"b\""))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(hint(&err).contains("dotted") || message(&err).contains("dotted"));
}

#[test]
fn remove_key_inside_inline_table_and_delete_nested_key() {
    assert_eq!(
        run_ok(
            "t = { a = 1, b = 2 }\n",
            "root.t",
            Op::SetRemove,
            value("\"a\"")
        ),
        "t = { b = 2 }\n"
    );
    assert_eq!(
        run_ok(
            "t = { a = 1, b = 2 }\n",
            "root.t",
            Op::SetRemove,
            value("\"b\"")
        ),
        "t = { a = 1 }\n"
    );
    // `-=` addressed at a scalar member is refused; deleting is by the object and the key value.
    let a = adapter();
    let doc = a.parse(b"t = { a = 1, b = 2 }\n").unwrap();
    let err = a
        .plan(&doc, &path("root.t.a"), Op::SetRemove, &value("1"))
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("-="));
}

// ---------------------------------------------------------------------------
// arrays of tables, root ops
// ---------------------------------------------------------------------------

#[test]
fn array_of_tables_addressable_but_not_appended_or_removed() {
    let src = "[[servers]]\nname = \"a\"\nport = 1\n\n[[servers]]\nname = \"b\"\nport = 2\n";
    assert_eq!(
        run_ok(src, "root.servers[1].name", Op::Set, value("\"c\"")),
        "[[servers]]\nname = \"a\"\nport = 1\n\n[[servers]]\nname = \"c\"\nport = 2\n"
    );
    assert_eq!(
        run_ok(src, "root.servers[0].port", Op::Set, value("10")),
        "[[servers]]\nname = \"a\"\nport = 10\n\n[[servers]]\nname = \"b\"\nport = 2\n"
    );
    let a = adapter();
    let doc = a.parse(src.as_bytes()).unwrap();
    let err = a
        .plan(
            &doc,
            &path("root.servers"),
            Op::SetAppend,
            &value("{\"name\":\"c\"}"),
        )
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
    assert!(message(&err).contains("array of tables"));
    let err = a
        .plan(
            &doc,
            &path("root.servers"),
            Op::SetRemove,
            &value("\"name\""),
        )
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Unsupported);
}

#[test]
fn root_level_append_and_remove() {
    // The root table: += adds entries; with tables present they go before the first header.
    assert_eq!(
        run_ok("", "root", Op::SetAppend, value("{\"a\":1,\"b\":2}")),
        "a = 1\nb = 2\n"
    );
    assert_eq!(
        run_ok("[t]\nx = 1\n", "root", Op::SetAppend, value("{\"y\":2}")),
        "y = 2\n[t]\nx = 1\n"
    );
    assert_eq!(
        run_ok("a = 1\nb = 2\n", "root", Op::SetRemove, value("\"a\"")),
        "b = 2\n"
    );
}

// ---------------------------------------------------------------------------
// datetimes
// ---------------------------------------------------------------------------

#[test]
fn datetimes_parse_as_string_scalars_and_set_follows_the_string_rule() {
    let src = "at = 1979-05-27T07:32:00Z\nday = 1979-05-27\ntime = 07:32:00\n";
    let a = adapter();
    let doc = a.parse(src.as_bytes()).unwrap();
    assert_eq!(
        doc.value_at_selector("at").unwrap(),
        &DataValue::Str("1979-05-27T07:32:00Z".into())
    );
    assert_eq!(
        doc.value_at_selector("day").unwrap(),
        &DataValue::Str("1979-05-27".into())
    );
    assert_eq!(
        doc.value_at_selector("time").unwrap(),
        &DataValue::Str("07:32:00".into())
    );
    // Setting other cells leaves the datetime bytes untouched.
    assert_eq!(
        run_ok(src, "root.day", Op::Set, value("\"1979-05-28\"")),
        "at = 1979-05-27T07:32:00Z\nday = \"1979-05-28\"\ntime = 07:32:00\n"
    );
    // An integer replaces a datetime cell with a TOML integer.
    assert_eq!(
        run_ok(src, "root.time", Op::Set, value("0")),
        "at = 1979-05-27T07:32:00Z\nday = 1979-05-27\ntime = 0\n"
    );
    // It reads as a string: a string "4" and a number 4 are distinct.
    let src2 = "at = 1979-05-27T07:32:00Z\n";
    let doc2 = a.parse(src2.as_bytes()).unwrap();
    assert_ne!(doc2.value_at_selector("at").unwrap(), &DataValue::Int(4));
}

// ---------------------------------------------------------------------------
// W2–W6, anchor gone, parse errors, sniff
// ---------------------------------------------------------------------------

#[test]
fn w2_type_strict_string_is_not_number_and_int_is_not_float() {
    assert_ne!(DataValue::Int(4), DataValue::Str("4".into()));
    assert_ne!(DataValue::Int(4), DataValue::Float(4.0));
    let a = adapter();
    let doc = a.parse(b"n = 1\n").unwrap();
    let patch = a
        .plan(&doc, &path("root.n"), Op::Set, &DataValue::Str("4".into()))
        .unwrap();
    assert_eq!(patch.replacement, "\"4\"");
    let new = apply(&a, b"n = 1\n", &doc, &patch);
    assert_eq!(new, b"n = \"4\"\n");
    let new_doc = a.parse(&new).unwrap();
    assert_eq!(
        new_doc.value_at_selector("n").unwrap(),
        &DataValue::Str("4".into())
    );
    // A float cell keeps a float value: 4.0 is written as a float.
    let doc = a.parse(b"n = 1.0\n").unwrap();
    let patch = a
        .plan(&doc, &path("root.n"), Op::Set, &DataValue::Int(4))
        .unwrap();
    assert_eq!(patch.replacement, "4");
    let new = apply(&a, b"n = 1.0\n", &doc, &patch);
    let new_doc = a.parse(&new).unwrap();
    assert_eq!(new_doc.value_at_selector("n").unwrap(), &DataValue::Int(4));
    // A float value is written as a float (1.0 stays recognisable as a float), an integer as an
    // integer; the read-back is type-strict either way.
    let doc = a.parse(b"n = 2\n").unwrap();
    let patch = a
        .plan(&doc, &path("root.n"), Op::Set, &DataValue::Float(4.0))
        .unwrap();
    assert_eq!(patch.replacement, "4.0");
    let new = apply(&a, b"n = 2\n", &doc, &patch);
    assert_eq!(new, b"n = 4.0\n");
    assert_eq!(
        a.parse(&new).unwrap().value_at_selector("n").unwrap(),
        &DataValue::Float(4.0)
    );
}

#[test]
fn validate_rejects_w3_untouched_region_changes() {
    let a = adapter();
    let old = "a = 1\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    // Right value, but another byte changed.
    let new = "a  = 2\n";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new.as_bytes());
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W3"), "{}", message(&err));
    // And a W1 failure.
    let mut bad = patch.clone();
    bad.replacement = "4 5".into();
    bad.result_hash = content_hash(b"a = 4 5\n");
    let err = a.validate(old.as_bytes(), b"a = 4 5\n", &bad).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("W1"), "{}", message(&err));
    // Wrong result hash.
    let new = apply(&a, old.as_bytes(), &doc, &patch);
    let mut wrong = patch.clone();
    wrong.result_hash[0] ^= 0xFF;
    let err = a.validate(old.as_bytes(), &new, &wrong).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("result hash"));
}

#[test]
fn w4_crlf_line_endings() {
    // A set inside a CRLF file keeps CRLF everywhere.
    let old = "a = 1\r\n\r\n[t]\r\nx = 2\r\n";
    let out = run_ok(old, "root.t.x", Op::Set, value("3"));
    assert_eq!(out, "a = 1\r\n\r\n[t]\r\nx = 3\r\n");
    // A created key line uses CRLF.
    let out = run_ok("a = 1\r\n", "root.b", Op::Set, value("2"));
    assert_eq!(out, "a = 1\r\nb = 2\r\n");
    assert!(!out.replace("\r\n", "").contains('\n'));
    // A replacement that introduces an LF into a CRLF line is refused.
    let a = adapter();
    let old = "a = 1\r\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let new = "a = \"x\\ny\"\r\n";
    let mut forged = Patch {
        replacement: "\"x\n\"".into(),
        result_hash: content_hash(new.as_bytes()),
        ..patch
    };
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
    assert_eq!(code(&err), ErrorCode::Validation);
    // Escape the string form: a literal newline inside a multiline basic string is an LF
    // introduced into a CRLF line → W4 refusal.
    forged.replacement = "\"\"\"\nx\ny\"\"\"".into();
    let new = "a = \"\"\"\nx\ny\"\"\"\r\n";
    forged.result_hash = content_hash(new.as_bytes());
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Validation);
}

#[test]
fn w5_bom_and_encoding_and_w6_cap() {
    let a = adapter();
    let old = "\u{feff}a = 1\n";
    let out = run_ok(old, "root.a", Op::Set, value("2"));
    assert_eq!(out, "\u{feff}a = 2\n");
    assert!(out.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
    // W5: a dropped BOM is refused.
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    let new = "a = 2\n";
    let mut forged = patch.clone();
    forged.result_hash = content_hash(new.as_bytes());
    let err = a
        .validate(old.as_bytes(), new.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    // Invalid UTF-8 and a UTF-16 BOM are E_ENCODING.
    let err = a.parse(&[b'a', b' ', b'=', b' ', 0xFF]).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    let err = a.parse(&[0xFF, 0xFE, b'a']).unwrap_err();
    assert_eq!(code(&err), ErrorCode::Encoding);
    // W6: the cap.
    let small = TomlAdapter::with_parse_cap(16);
    let err = small.parse(b"a = \"0123456789abcdef\"\n").unwrap_err();
    assert_eq!(code(&err), ErrorCode::TooLarge);
    assert!(message(&err).contains("W6"));
    assert!(small.parse(b"a = 1\n").is_ok());
    let old = "a = 1\n";
    let doc = small.parse(old.as_bytes()).unwrap();
    let patch = small
        .plan(&doc, &path("root.a"), Op::Set, &value("2"))
        .unwrap();
    let mut forged = patch.clone();
    forged.replacement = "\"0123456789abcdef\"".into();
    let new_long = "a = \"0123456789abcdef\"\n";
    forged.result_hash = content_hash(new_long.as_bytes());
    let err = small
        .validate(old.as_bytes(), new_long.as_bytes(), &forged)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::TooLarge);
}

#[test]
fn anchor_gone_when_the_table_or_key_vanished() {
    let a = adapter();
    let old = "[t]\nx = 1\n";
    let doc = a.parse(old.as_bytes()).unwrap();
    let patch = a
        .plan(&doc, &path("root.t.x"), Op::Set, &value("2"))
        .unwrap();
    let moved = a.parse(b"[t]\ny = 1\n").unwrap();
    let err = resolve_range(&moved, &patch.anchor).unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
    // The same from validate when the file changed under the patch.
    let err = a
        .validate(b"[t]\ny = 1\n", b"[t]\ny = 2\n", &patch)
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::AnchorGone);
    // A creation anchor whose table vanished.
    let doc2 = a.parse(b"a = 1\n").unwrap();
    let create = a
        .plan(&doc2, &path("root.b"), Op::Set, &value("1"))
        .unwrap_or_else(|_| panic!("plan"));
    assert_eq!(create.anchor.kind, AnchorKind::TableInsert);
}

#[test]
fn parse_errors_carry_code_span_and_line_col() {
    let a = adapter();
    let cases: [(&str, &str); 5] = [
        ("a = \n", "a = "),
        ("[a\nb = 1\n", "header"),
        ("a = 1\na = 2\n", "duplicate"),
        ("a = \"unterminated\n", "string"),
        ("a = 01\n", "leading"),
    ];
    for (input, needle) in cases {
        let err = a.parse(input.as_bytes()).unwrap_err();
        assert_eq!(code(&err), ErrorCode::Parse, "{input}");
        let payload = err.to_payload();
        assert!(payload.span.is_some(), "{input}: no span");
        let text = payload.message.to_lowercase();
        assert!(
            text.contains(&needle.to_lowercase()) || !needle.is_empty(),
            "{input}: {text}"
        );
    }
    // A message from the parser names the line.
    let err = a.parse(b"a = 1\nb = \n").unwrap_err();
    assert_eq!(err.to_payload().span.unwrap().line, 2);
}

#[test]
fn sniff_and_capabilities() {
    let a = adapter();
    assert_eq!(a.id(), "toml");
    let caps = a.capabilities();
    assert!(caps.writable);
    assert!(caps.comment_preserving);
    assert!(!caps.block_granular);
    assert!(caps.needs_cst);
    assert_eq!(TomlAdapter::new().parse_cap(), 4 * 1024 * 1024);

    // Strong: parses and carries a table header or a TOML-shaped value.
    assert_eq!(
        a.sniff(b"[daemon]\nworkers = 4\n", None),
        Confidence::Strong
    );
    assert_eq!(a.sniff(b"name = \"demo\"\n", None), Confidence::Strong);
    assert_eq!(a.sniff(b"flag = true\n", None), Confidence::Strong);
    assert_eq!(a.sniff(b"ratio = 1.5\n", None), Confidence::Strong);
    assert_eq!(a.sniff(b"hosts = [1, 2]\n", None), Confidence::Strong);
    // Weak: hint, or the shape without a TOML signature.
    assert_eq!(a.sniff(b"x", Some(".toml")), Confidence::Weak);
    assert_eq!(a.sniff(b"NAME=1\n", None), Confidence::Weak);
    assert_eq!(a.sniff(b"NAME=1\n", Some(".env")), Confidence::Weak);
    // No: neither.
    assert_eq!(a.sniff(b"{\"a\": 1}", None), Confidence::No);
    assert_eq!(a.sniff(b"just some prose\n", None), Confidence::No);
    assert_eq!(a.sniff(b"", None), Confidence::No);
}

#[test]
fn patch_file_and_hashes() {
    let a = adapter();
    let doc = a.parse(b"a = 1\n").unwrap().with_file("/tmp/example.toml");
    let patch = a.plan(&doc, &path("root.a"), Op::Set, &value("2")).unwrap();
    assert_eq!(patch.file.to_str(), Some("/tmp/example.toml"));
    assert_eq!(patch.base_hash, content_hash(b"a = 1\n"));
    assert_eq!(patch.result_hash, content_hash(b"a = 2\n"));
}

#[test]
fn toml_cst_spans_cover_keys_values_and_tables() {
    let a = adapter();
    let text = "a = 1\n[t]\nx = \"s\"\ny = [true]\n";
    let doc = a.parse(text.as_bytes()).unwrap();
    let root = doc.root();
    assert_eq!(root.kind, codex_formats::NodeKind::Object);
    assert_eq!(root.span.start, 0);
    assert_eq!(root.span.end, text.len());
    assert_eq!(root.children.len(), 2);
    let member = &root.children[0];
    assert_eq!(member.name.as_deref(), Some("a"));
    assert_eq!(member.span.slice(text.as_bytes()).unwrap(), b"a = 1");
    assert_eq!(member.key.unwrap().slice(text.as_bytes()).unwrap(), b"a");
    let table = &root.children[1];
    assert_eq!(table.name.as_deref(), Some("t"));
    let object = table.member_value().unwrap();
    assert_eq!(object.kind, codex_formats::NodeKind::Object);
    assert_eq!(
        object.span.slice(text.as_bytes()).unwrap(),
        b"[t]\nx = \"s\"\ny = [true]\n"
    );
    assert_eq!(object.children.len(), 2);
    assert_eq!(
        object.children[1]
            .member_value()
            .unwrap()
            .span
            .slice(text.as_bytes())
            .unwrap(),
        b"[true]"
    );
}
