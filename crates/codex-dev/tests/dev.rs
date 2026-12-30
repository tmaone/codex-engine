//! Unit-level checks for the dev domain: coverage rule, tiers, views, PEP 668, ext mapping.

use codex_dev::{DevModel, Tier, pep668_answer, tree_json, views};

#[test]
fn every_subdomain_default_covers_at_least_sixty_percent() {
    let model = DevModel::builtin();
    let names = model.subdomain_names();
    assert!(names.len() >= 8, "subdomains: {names:?}");
    for name in &names {
        let toolset = model.subdomain(name).expect("toolset");
        assert!(
            toolset.default_coverage() >= 0.60,
            "{name} default coverage {} < 0.60",
            toolset.default_coverage()
        );
        assert!(toolset.full_coverage() >= 0.90);
        assert!(!toolset.default.is_empty(), "{name} has no defaults");
    }
    // the spec names the subdomains
    for expected in [
        "build", "db", "web", "data", "docs", "shell", "lsp", "edit", "pkg",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "missing subdomain {expected}"
        );
    }
}

#[test]
fn tiers_place_python_in_core_rust_go_ts_sql_in_preferred_and_the_rest_in_optional() {
    let model = DevModel::builtin();
    let core = model.tier(Tier::Core);
    let preferred = model.tier(Tier::Preferred);
    let optional = model.tier(Tier::Optional);
    assert!(core.contains(&"python".to_string()));
    assert!(core.contains(&"c".to_string()));
    assert!(core.contains(&"shell".to_string()));
    for lang in ["rust", "go", "typescript", "sql"] {
        assert!(
            preferred.contains(&lang.to_string()),
            "{lang} not preferred"
        );
    }
    for lang in [
        "java", "csharp", "ruby", "php", "swift", "kotlin", "dart", "r", "julia",
    ] {
        assert!(optional.contains(&lang.to_string()), "{lang} not optional");
    }
}

#[test]
fn language_rows_carry_the_fixed_toolchain_row_and_the_lsp_licence() {
    let model = DevModel::builtin();
    let python = model.lang("python").expect("python row");
    assert_eq!(python.compiler, "python3");
    assert_eq!(python.package_manager, "uv");
    assert_eq!(python.lint, "ruff check");
    assert_eq!(python.format, "ruff format");
    assert_eq!(python.lsp, "pyright");
    assert_eq!(python.lsp_provider, "third-party");
    assert_eq!(python.lsp_licence, "MIT");
    assert_eq!(python.version_manager, "uv");
    let rust = model.lang("rust").expect("rust row");
    assert_eq!(rust.lsp_provider, "first-party");
    assert_eq!(rust.package_manager, "cargo");
    // every language names a compiler, a package manager and an LSP
    for (id, row) in model.languages() {
        assert!(!row.compiler.is_empty(), "{id} compiler");
        assert!(!row.package_manager.is_empty(), "{id} package_manager");
        assert!(!row.lsp.is_empty(), "{id} lsp");
        assert!(
            row.lsp_provider == "first-party" || row.lsp_provider == "third-party",
            "{id} lsp_provider"
        );
        assert!(!row.lsp_licence.is_empty(), "{id} lsp_licence");
    }
}

#[test]
fn pep668_detects_externally_managed_and_answers_a_venv_never_a_deleted_marker() {
    let dir = tempfile::tempdir().expect("tempdir");
    let bin = dir.path().join("bin");
    let site = dir.path().join("lib/python3.12");
    std::fs::create_dir_all(&bin).expect("bin");
    std::fs::create_dir_all(&site).expect("site");
    let python = bin.join("python3");
    std::fs::write(&python, "#!/bin/sh\n").expect("python");
    // no marker yet
    assert!(pep668_answer(&python).is_none());
    std::fs::write(site.join("EXTERNALLY-MANAGED"), "[externally-managed]\n").expect("marker");
    let answer = pep668_answer(&python).expect("managed");
    assert_eq!(answer["managed"], true);
    assert!(
        answer["marker"]
            .as_str()
            .unwrap_or("")
            .ends_with("EXTERNALLY-MANAGED")
    );
    let answers = answer["answers"].as_array().expect("answers");
    assert!(answers.iter().any(|a| a[0] == "uv" && a[1] == "venv"));
    assert!(
        answers
            .iter()
            .any(|a| a[0] == "python3" && a[1] == "-m" && a[2] == "venv")
    );
    assert!(
        answer["action"]
            .as_str()
            .unwrap_or("")
            .contains("never delete")
    );
    // the marker is untouched
    assert!(site.join("EXTERNALLY-MANAGED").exists());
}

#[test]
fn markdown_view_reads_headings_outside_code_fences_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let readme = dir.path().join("README.md");
    std::fs::write(
        &readme,
        "# Title\n\ntext\n\n```sh\n# not a heading\n```\n\n## Section A\n\n### Deep\n",
    )
    .expect("write");
    let headings = views::view(dir.path(), "md", "README.md", "headings").expect("headings");
    let list = headings.as_array().expect("array");
    assert_eq!(list.len(), 3, "fence content is not a heading: {list:?}");
    assert_eq!(list[0]["level"], 1);
    assert_eq!(list[0]["text"], "Title");
    assert_eq!(list[1]["text"], "Section A");
    assert_eq!(list[2]["level"], 3);
    let words = views::view(dir.path(), "md", "README.md", "words").expect("words");
    assert!(words.as_u64().unwrap_or(0) > 0);
}

#[test]
fn json_and_csv_views_read_structure_not_raw_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("data.json"),
        "{\"alpha\": 1, \"beta\": [2, 3]}",
    )
    .expect("json");
    let keys = views::view(dir.path(), "json", "data.json", "keys").expect("keys");
    let keys = keys.as_array().expect("array");
    assert!(keys.contains(&serde_json::json!("alpha")));
    assert!(keys.contains(&serde_json::json!("beta")));
    assert_eq!(
        views::view(dir.path(), "json", "data.json", "valid").expect("valid"),
        true
    );
    std::fs::write(dir.path().join("t.csv"), "a,b,c\n1,2,3\n4,5,6\n").expect("csv");
    let columns = views::view(dir.path(), "csv", "t.csv", "columns").expect("columns");
    assert_eq!(columns, serde_json::json!(["a", "b", "c"]));
    assert_eq!(
        views::view(dir.path(), "csv", "t.csv", "rows").expect("rows"),
        2
    );
    // an unknown field is an error naming the fields
    let error = views::view(dir.path(), "json", "data.json", "raw").expect_err("no raw field");
    assert!(error.contains("keys"), "{error}");
}

#[test]
fn ext_data_enables_dev_data_and_dev_db_only() {
    let model = DevModel::builtin();
    let enabled = model.enabled_subdomains(&["data".to_string()]);
    assert!(enabled.contains(&"data".to_string()));
    assert!(enabled.contains(&"db".to_string()));
    assert!(!enabled.contains(&"web".to_string()));
    assert!(model.enabled_subdomains(&[]).is_empty());
    // csv views are offered only when the data toolset is enabled
    assert!(!model.view_offered("csv", &[]));
    assert!(model.view_offered("csv", &["data".to_string()]));
    assert!(model.view_offered("md", &[]));
    let tree = tree_json(&model, &["data".to_string()]);
    let enabled = tree["enabled"].as_array().expect("enabled");
    assert!(enabled.iter().any(|s| s == "db"));
}

#[test]
fn edit_view_has_user_editors_and_agent_transforms_with_dry_run_and_undo() {
    let model = DevModel::builtin();
    let view = model.edit_view();
    assert!(
        view["user"]["editors"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false)
    );
    assert_eq!(view["agent"]["requires_editor"], false);
    let transforms = view["agent"]["transforms"].as_array().expect("transforms");
    assert!(!transforms.is_empty());
    for transform in transforms {
        assert!(transform["dry_run"].is_array(), "{transform}");
        assert!(!transform["undo"].is_null(), "{transform}");
        assert!(transform["argv"].is_array(), "{transform}");
    }
}

#[test]
fn os_dev_baseline_names_the_right_command_per_platform() {
    let (argv, name) = codex_dev::os_dev_baseline("darwin");
    assert_eq!(argv, vec!["xcode-select", "--install"]);
    assert!(name.unwrap_or_default().contains("xcode-select"));
    let (_, name) = codex_dev::os_dev_baseline("debian");
    assert_eq!(name.as_deref(), Some("build-essential"));
    let (_, name) = codex_dev::os_dev_baseline("fedora");
    assert_eq!(name.as_deref(), Some("@c-development"));
    let (_, name) = codex_dev::os_dev_baseline("arch");
    assert_eq!(name.as_deref(), Some("base-devel"));
    let (_, name) = codex_dev::os_dev_baseline("alpine");
    assert_eq!(name.as_deref(), Some("build-base"));
    let (_, name) = codex_dev::os_dev_baseline("suse");
    assert_eq!(name.as_deref(), Some("devel_basis"));
}
