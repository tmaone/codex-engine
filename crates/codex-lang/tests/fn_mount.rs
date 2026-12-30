//! T113 mounted functions: export, registry load, call resolution, node records and diagnostics.

use std::path::Path;

use codex_lang::{
    Ctx, EvalErrorCode, EvalValue, FnNode, FnRegistry, ProgramOutcome, evaluate_program,
    export_def, fn_file_path, fn_root, parse, write_canonical,
};
use codex_proto::ErrorCode;
use tempfile::tempdir;

const MARKDOWNS: &str = "#: List markdown files\n#: in a directory\nexport fn files.markdowns(dir: ExistingPath{dir} = \".\") {\n  dir + \"!\"\n}\n";

fn export_source(home: &Path, src: &str) -> Vec<FnNode> {
    let program = parse(src).unwrap_or_else(|error| panic!("parse `{src}`: {error}"));
    let mut ctx = Ctx::with_config_home(home);
    let outcome = evaluate_program(&program, &mut ctx);
    assert!(
        outcome.error.is_none(),
        "export program failed: {:?}",
        outcome.error
    );
    ctx.exported_nodes().to_vec()
}

fn run_home(home: &Path, src: &str) -> (ProgramOutcome, Ctx) {
    let program = parse(src).unwrap_or_else(|error| panic!("parse `{src}`: {error}"));
    let mut ctx = Ctx::with_config_home(home);
    let outcome = evaluate_program(&program, &mut ctx);
    (outcome, ctx)
}

fn value(home: &Path, src: &str) -> EvalValue {
    let (outcome, _) = run_home(home, src);
    assert!(
        outcome.error.is_none(),
        "expected `{src}` to succeed, got {:?}",
        outcome.error
    );
    outcome.value
}

fn error_code(home: &Path, src: &str) -> (EvalErrorCode, String) {
    let (outcome, _) = run_home(home, src);
    let error = outcome
        .error
        .unwrap_or_else(|| panic!("expected `{src}` to fail, got {:?}", outcome.value));
    assert!(error.span.is_some(), "error without span: {error:?}");
    (error.code, error.message)
}

#[test]
fn export_writes_canonical_file_and_node_record() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let nodes = export_source(home, MARKDOWNS);
    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert_eq!(node.id, "fn.user.files.markdowns");
    assert_eq!(node.name(), "files.markdowns");
    assert_eq!(node.desc, "List markdown files in a directory");
    assert_eq!(node.switches.len(), 1);
    assert_eq!(node.switches[0].name, "dir");
    assert_eq!(node.switches[0].ty, "ExistingPath{dir}");
    assert!(node.switches[0].default);
    assert_eq!(node.kind, "routine");
    assert!(
        node.source.ends_with("fn/files/markdowns.codex:2:1"),
        "source: {}",
        node.source
    );
    assert_eq!(
        node.embedding,
        "files.markdowns — List markdown files in a directory (params: dir: ExistingPath{dir})"
    );

    // File location follows the mount path rule (<root>/fn/files/markdowns.codex).
    let file = fn_file_path(home, &["files".to_string(), "markdowns".to_string()]);
    assert_eq!(file, fn_root(home).join("files").join("markdowns.codex"));
    assert!(file.is_file());
    let text = std::fs::read_to_string(&file).expect("read exported file");
    assert_eq!(
        text,
        "#: List markdown files in a directory\nfn files.markdowns(dir: ExistingPath{dir} = \".\") {\n  dir + \"!\"\n}\n"
    );
    assert!(!text.contains("export "));
    assert_eq!(write_canonical(&parse(&text).expect("reparse")), text);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).expect("stat").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = std::fs::metadata(file.parent().expect("parent"))
            .expect("stat")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
    }

    // Unannotated plain function: Any, no default, no doc, embedding "none".
    let plain = export_source(home, "export fn greet(name) {\n  \"hi \" + name\n}\n");
    assert_eq!(plain[0].id, "fn.user.greet");
    assert_eq!(plain[0].desc, "");
    assert_eq!(plain[0].switches[0].ty, "Any");
    assert!(!plain[0].switches[0].default);
    assert!(plain[0].source.ends_with("fn/greet.codex:1:1"));
    assert_eq!(plain[0].embedding, "greet —  (params: name: Any)");
    let empty = export_source(home, "export fn zero() {\n  1\n}\n");
    assert_eq!(empty[0].embedding, "zero —  (params: none)");
    assert!(empty[0].switches.is_empty());
}

#[test]
fn reload_fresh_ctx_and_call_mounted_forms() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let _ = export_source(home, MARKDOWNS);

    // A fresh Ctx (new "process") loads the registry and resolves the dotted call chain.
    assert_eq!(
        value(home, "files.markdowns(\"doc\")"),
        EvalValue::Str("doc!".into())
    );
    // The explicit `fn.*` qualifier always addresses the registry.
    assert_eq!(
        value(home, "fn.files.markdowns(\"doc\")"),
        EvalValue::Str("doc!".into())
    );
    // Default evaluated at call time.
    assert_eq!(
        value(home, "files.markdowns()"),
        EvalValue::Str(".!".into())
    );
    // Pipeline into a mounted path.
    assert_eq!(
        value(home, "\"doc\" |> files.markdowns"),
        EvalValue::Str("doc!".into())
    );

    // Lexical Map-field closure wins over the mounted method.
    assert_eq!(
        value(
            home,
            "let files = {markdowns: x => \"local\"}\nfiles.markdowns(\"doc\")"
        ),
        EvalValue::Str("local".into())
    );
    // The explicit spelling bypasses the lexical map.
    assert_eq!(
        value(
            home,
            "let files = {markdowns: x => \"local\"}\nfn.files.markdowns(\"doc\")"
        ),
        EvalValue::Str("doc!".into())
    );

    // Arity mismatch is E_TYPE with the signature.
    let (code, message) = error_code(home, "files.markdowns(\"a\", \"b\")");
    assert_eq!(code, EvalErrorCode::Type);
    assert!(message.contains("arity mismatch"), "{message}");
    assert!(message.contains("files.markdowns(dir = …)"), "{message}");

    // Missing mounted path names the full path in E_NOT_FOUND.
    let (code, message) = error_code(home, "files.markdowns.missing(1)");
    assert_eq!(code, EvalErrorCode::NotFound);
    assert!(message.contains("files.markdowns.missing"), "{message}");
}

#[test]
fn mounted_function_reads_caller_scope_but_writes_are_isolated() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let _ = export_source(home, "export fn files.reads(x) {\n  prefix + x\n}\n");
    let _ = export_source(
        home,
        "export fn files.assigns() {\n  let old = x\n  x = \"inside\"\n  old + \":\" + x\n}\n",
    );
    assert_eq!(
        value(home, "let prefix = \"pre-\"\nfiles.reads(\"x\")"),
        EvalValue::Str("pre-x".into())
    );
    // Reads see the caller binding; the assignment mutates only the mounted call snapshot.
    assert_eq!(
        value(
            home,
            "let x = \"outside\"\nlet y = files.assigns()\nx + \":\" + y"
        ),
        EvalValue::Str("outside:outside:inside".into())
    );
}

#[test]
fn recursion_in_a_mounted_function_hits_the_depth_budget() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let _ = export_source(home, "export fn rec.loop(n) {\n  rec.loop(n - 1)\n}\n");
    let (code, message) = error_code(home, "rec.loop(1)");
    assert_eq!(code, EvalErrorCode::Budget);
    assert!(
        message.contains("depth") || message.contains("recursion"),
        "{message}"
    );
}

#[test]
fn re_export_replaces_the_file() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let _ = export_source(home, "export fn x.value() {\n  1\n}\n");
    assert_eq!(value(home, "x.value()"), EvalValue::Int(1));
    let _ = export_source(home, "export fn x.value() {\n  2\n}\n");
    assert_eq!(value(home, "x.value()"), EvalValue::Int(2));
    let file = fn_file_path(home, &["x".to_string(), "value".to_string()]);
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(text.contains("  2\n"), "{text}");
    assert!(!text.contains("  1\n"), "{text}");
    let registry = FnRegistry::load(home);
    assert_eq!(registry.len(), 1);
}

#[test]
fn corrupt_file_is_skipped_and_diagnosed() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let _ = export_source(home, MARKDOWNS);
    std::fs::create_dir_all(home.join("fn")).expect("fn dir");
    let bad = home.join("fn").join("broken.codex");
    std::fs::write(&bad, "fn files.broken( {\n  this is not codex\n").expect("write bad");
    let registry = FnRegistry::load(home);
    assert_eq!(registry.len(), 1);
    assert!(
        registry
            .get(&["files".into(), "markdowns".into()])
            .is_some()
    );
    assert_eq!(registry.diagnostics().len(), 1);
    assert_eq!(registry.diagnostics()[0].file, bad);
    assert!(!registry.diagnostics()[0].message.is_empty());
    // A fresh Ctx still calls the valid mounted function.
    assert_eq!(
        value(home, "files.markdowns(\"ok\")"),
        EvalValue::Str("ok!".into())
    );
}

#[test]
fn reserved_roots_are_refused_with_validation() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    let (code, message) = error_code(home, "export fn fs.markdowns() {\n  1\n}\n");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("reserved"), "{message}");
    assert!(message.contains("fs"), "{message}");
    assert!(!home.join("fn/fs/markdowns.codex").exists());
    // Session mounts under a reserved root are refused too.
    let (code, message) = error_code(home, "fn pkg.x() {\n  1\n}\n");
    assert_eq!(code, EvalErrorCode::Validation);
    assert!(message.contains("pkg"), "{message}");
    // Every documented reserved root is refused.
    for root in [
        "fs", "pkg", "config", "env", "shell", "proc", "net", "sys", "graph", "recall",
    ] {
        let src = format!("export fn {root}.probe() {{\n  1\n}}\n");
        let (code, message) = error_code(home, &src);
        assert_eq!(code, EvalErrorCode::Validation, "root {root}");
        assert!(message.contains(root), "root {root}: {message}");
    }
}

#[test]
fn self_mounting_is_a_static_validation_error() {
    let error = parse("fn fn.a() {\n  1\n}\n").expect_err("fn.fn path must fail");
    let payload = error.to_payload();
    assert_eq!(payload.code, ErrorCode::Validation);
    assert!(
        payload.message.contains("registry namespace"),
        "{}",
        payload.message
    );
    let error =
        parse("fn a.b() {\n  fn a.b() {\n    1\n  }\n}\n").expect_err("nested same path must fail");
    let payload = error.to_payload();
    assert_eq!(payload.code, ErrorCode::Validation);
    assert!(
        payload.message.contains("inside itself"),
        "{}",
        payload.message
    );
}

#[test]
fn sorted_file_order_duplicate_last_wins() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    std::fs::create_dir_all(home.join("fn")).expect("fn dir");
    std::fs::write(home.join("fn/a.codex"), "fn x.y() {\n  1\n}\n").expect("write a");
    std::fs::write(home.join("fn/z.codex"), "fn x.y() {\n  2\n}\n").expect("write z");
    let registry = FnRegistry::load(home);
    assert_eq!(registry.len(), 1);
    assert!(
        registry
            .get(&["x".into(), "y".into()])
            .expect("x.y")
            .node
            .source
            .ends_with("z.codex:1:1")
    );
    assert_eq!(value(home, "x.y()"), EvalValue::Int(2));
}

#[test]
fn session_mounts_work_without_export_and_explicit_qualifier() {
    let dir = tempdir().expect("tempdir");
    let home = dir.path();
    assert_eq!(
        value(home, "fn files.temp(x) {\n  x + 1\n}\nfiles.temp(4)"),
        EvalValue::Int(5)
    );
    assert_eq!(
        value(home, "fn greet(x) {\n  \"hi \" + x\n}\nfn.greet(\"a\")"),
        EvalValue::Str("hi a".into())
    );
    // A dotted definition does not bind the first segment as an identifier.
    let (code, _) = error_code(home, "fn a.b() {\n  1\n}\na");
    assert_eq!(code, EvalErrorCode::NotFound);
}

#[test]
fn typed_parameters_and_docs_roundtrip_through_the_canonical_writer() {
    let src = "#: First line\n#: second line\nexport fn files.markdowns(dir: ExistingPath{dir} = \".\", limit: Int = 10) {\n  dir\n}\n";
    let program = parse(src).expect("parse");
    let canonical = write_canonical(&program);
    assert!(canonical.starts_with("#: First line second line\nexport fn files.markdowns("));
    assert!(
        canonical.contains("dir: ExistingPath{dir} = \".\""),
        "{canonical}"
    );
    assert!(canonical.contains("limit: Int = 10"), "{canonical}");
    let reparsed = parse(&canonical).expect("reparse canonical");
    assert_eq!(write_canonical(&reparsed), canonical);
    // export_def on the parsed statement writes the definition without `export`.
    let dir = tempdir().expect("tempdir");
    let node = export_def(dir.path(), &program.stmts[0]).expect("export_def");
    assert_eq!(node.switches.len(), 2);
    assert_eq!(node.switches[1].ty, "Int");
    assert!(node.switches[1].default);
}
