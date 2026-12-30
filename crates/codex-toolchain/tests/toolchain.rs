//! Unit-level checks for the toolchain id grammar, the grounding extraction and the gc rules.

use codex_toolchain::{
    Arch, Distro, Families, Pkg, Platform, Probe, Proposal, ToolchainId, extract, gc_plan,
    slice_proposal,
};
use serde_json::json;

#[test]
fn id_grammar_parses_every_example_from_the_spec() {
    let cases = [
        ("darwin-arm64-brew+nix", "darwin-arm64-brew+nix"),
        (
            "darwin-arm64-brew+nix-ext[data]",
            "darwin-arm64-brew+nix-ext[data]",
        ),
        ("linux-x86_64-debian-apt+nix", "linux-x86_64-debian-apt+nix"),
        ("linux-arm64-fedora-dnf", "linux-arm64-fedora-dnf"),
        ("linux-x86_64-arch-pacman", "linux-x86_64-arch-pacman"),
        ("linux-arm64-alpine-apk", "linux-arm64-alpine-apk"),
        ("linux-x86_64-suse-zypper", "linux-x86_64-suse-zypper"),
        ("linux-x86_64-gentoo-emerge", "linux-x86_64-gentoo-emerge"),
        ("linux-x86_64-nixos-nix", "linux-x86_64-nixos-nix"),
        ("darwin-arm64-sys", "darwin-arm64-sys"),
        ("linux-musl-x86_64-sys", "linux-musl-x86_64-sys"),
        ("linux-x86_64-debian-sys", "linux-x86_64-debian-sys"),
    ];
    for (input, canonical) in cases {
        let id = ToolchainId::parse(input).unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(id.canonical(), canonical, "{input}");
    }
}

#[test]
fn id_grammar_normalises_aliases_and_sort_extensions() {
    let id = ToolchainId::parse("macos-aarch64-homebrew-ext[media,data]").expect("alias id");
    assert_eq!(id.platform, Platform::Darwin);
    assert_eq!(id.arch, Some(Arch::Arm64));
    assert_eq!(id.pkgs, vec![Pkg::Brew]);
    assert_eq!(id.canonical(), "darwin-arm64-brew-ext[data,media]");

    let id = ToolchainId::parse("linux-amd64-debian-apt-ext[net]").expect("aliases");
    assert_eq!(id.arch, Some(Arch::X86_64));
    assert_eq!(id.distro, Some(Distro::Debian));
    assert_eq!(id.canonical(), "linux-x86_64-debian-apt-ext[net]");

    // ubuntu and rhel resolve to their families; musl is its own platform
    let ubuntu = ToolchainId::parse("linux-arm64-ubuntu-apt").expect("ubuntu");
    assert_eq!(ubuntu.canonical(), "linux-arm64-debian-apt");
    let musl = ToolchainId::parse("linux-musl-x86_64-alpine-apk").expect("musl");
    assert_eq!(musl.platform, Platform::LinuxMusl);
    assert_eq!(musl.distro, Some(Distro::Alpine));
}

#[test]
fn id_grammar_rejects_malformed_ids() {
    for bad in [
        "",
        "darwin",
        "darwin-arm64",
        "docker-ubuntu-apt",
        "darwin-arm64-debian-brew",
        "linux-x86_64-debian-dnf",
        "darwin-arm64-brew+sys",
        "darwin-arm64-brew-ext[]",
        "darwin-arm64-brew-ext[data",
        "linux-x86_64-debian-apt+",
    ] {
        assert!(
            ToolchainId::parse(bad).is_err(),
            "`{bad}` should be rejected"
        );
    }
}

#[test]
fn extension_toggle_changes_the_canonical_id() {
    let id = ToolchainId::parse("darwin-arm64-brew").expect("id");
    let enabled = id.with_ext("data", true);
    assert_eq!(enabled.canonical(), "darwin-arm64-brew-ext[data]");
    let disabled = enabled.with_ext("data", false);
    assert_eq!(disabled.canonical(), "darwin-arm64-brew");
}

fn probe(bin: &str, help: &str, man: Option<&str>, version: Option<&str>) -> Probe {
    Probe {
        bin: bin.to_string(),
        path: format!("/usr/bin/{bin}"),
        version: version.map(str::to_string),
        help: help.to_string(),
        man: man.map(str::to_string),
        completions: None,
        tldr: None,
        mtime: 7,
        man_mtime: None,
    }
}

#[test]
fn help_only_extraction_is_observed_not_documented() {
    let probe = probe(
        "jq",
        "Usage: jq [options] filter [files]\n  -c, --compact-output  compact output\n  -n, --null-input  use null as input\n",
        None,
        Some("jq-1.7"),
    );
    let card = extract(&probe, "bsd");
    assert_eq!(card.summary.confidence.name(), "inferred");
    assert_eq!(card.baseline, "bsd");
    let compact = card
        .options
        .iter()
        .find(|option| option.name == "--compact-output")
        .expect("option");
    assert_eq!(compact.confidence.name(), "observed");
    assert_eq!(compact.short.as_deref(), Some("-c"));
    assert!(
        compact
            .source
            .as_ref()
            .is_some_and(|s| s.document == "help jq")
    );
    // observed --help flags never make a verified dry-run
    assert!(!card.dry_run_verified());
    assert_eq!(
        card.version.as_ref().map(|v| v.confidence.name()),
        Some("verified")
    );
}

#[test]
fn man_options_are_documented_and_help_only_options_stay_observed() {
    let man = ".SH NAME\nfoo \\- does foo\n.SH OPTIONS\n  -a, --all  do everything\n.SH ENVIRONMENT\n  FOO  the foo path\n";
    let help = "  -a, --all  do everything\n  --extra  extra flag\n";
    let card = extract(&probe("foo", help, Some(man), None), "gnu");
    assert_eq!(card.summary.confidence.name(), "documented");
    assert_eq!(card.summary.value, json!("does foo"));
    let all = card
        .options
        .iter()
        .find(|o| o.name == "--all")
        .expect("all");
    assert_eq!(all.confidence.name(), "documented");
    let extra = card
        .options
        .iter()
        .find(|o| o.name == "--extra")
        .expect("extra");
    assert_eq!(extra.confidence.name(), "observed");
    assert_eq!(card.env.len(), 1);
    assert_eq!(card.env[0].value["var"], json!("FOO"));
}

#[test]
fn a_model_proposal_is_a_slice_of_the_document_or_nothing() {
    let doc = "mlr - Miller is a modern csv toolkit";
    let good = Proposal {
        field: "summary".to_string(),
        document: "man mlr".to_string(),
        start: 6,
        end: 34,
    };
    let field = slice_proposal(doc, &good).expect("valid slice");
    assert_eq!(field.value, json!("Miller is a modern csv toolk"));
    assert_eq!(field.confidence.name(), "inferred");
    assert_eq!(
        field.source.as_ref().map(|s| s.document.as_str()),
        Some("man mlr")
    );
    // a range past the end of the document is rejected: the model cannot invent text
    let bad = Proposal {
        field: "summary".to_string(),
        document: "man mlr".to_string(),
        start: 6,
        end: 999,
    };
    assert!(slice_proposal(doc, &bad).is_none());
    let empty = Proposal {
        field: "summary".to_string(),
        document: "man mlr".to_string(),
        start: 6,
        end: 6,
    };
    assert!(slice_proposal(doc, &empty).is_none());
}

#[test]
fn families_are_toml_data_and_cover_the_spec_list() {
    let families = Families::builtin();
    let names = families.names();
    for expected in [
        "data", "media", "archive", "sec", "net", "dev", "docs", "ai",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "missing {expected}"
        );
    }
    let data = families.get("data").expect("data family");
    assert!(data.requires.contains(&"mlr".to_string()));
    assert!(data.provides.iter().any(|p| p == "capability.format.json"));
}

#[test]
fn gc_plan_removes_only_disabled_extension_artifacts_and_requested_ones() {
    let artifact = |tool: &str, ext: Option<&str>| codex_toolchain::Artifact {
        tool: tool.to_string(),
        toolchain: "darwin-arm64-brew+nix".to_string(),
        layer: ext
            .map(|e| format!("ext[{e}]"))
            .unwrap_or("baseline".to_string()),
        source: "nix".to_string(),
        version: None,
        path: format!("/tmp/{tool}"),
        size: 1,
        date: 0,
        licence: "MIT".to_string(),
        by: "user".to_string(),
        ext: ext.map(str::to_string),
    };
    let artifacts = vec![
        artifact("mlr", Some("data")),
        artifact("ffmpeg", Some("media")),
        artifact("just", None),
    ];
    let plan = gc_plan(&artifacts, &["media".to_string()], &[]);
    let removed: Vec<&str> = plan.remove.iter().map(|a| a.tool.as_str()).collect();
    assert_eq!(removed, vec!["mlr"]);
    assert_eq!(plan.keep.len(), 2);
    // a requested removal goes even when its ext is enabled
    let plan = gc_plan(
        &artifacts,
        &["data".to_string(), "media".to_string()],
        &["ffmpeg".to_string()],
    );
    let removed: Vec<&str> = plan.remove.iter().map(|a| a.tool.as_str()).collect();
    assert_eq!(removed, vec!["ffmpeg"]);
}
