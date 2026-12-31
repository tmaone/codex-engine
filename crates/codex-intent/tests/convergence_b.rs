//! T171 convergence B — per-manager ensure argv/preview (brew, nix, apt, dnf, pacman) and the
//! ephemeral `nix run` offer.

use codex_intent::{InstallSpec, ManagerInstall, manager_install};

fn spec(manager: &str, package: &str) -> InstallSpec {
    InstallSpec {
        manager: manager.to_string(),
        package: package.to_string(),
        argv: vec!["install".to_string(), package.to_string()],
    }
}

#[test]
fn manager_install_renders_argv_preview_and_undo_for_all_five() {
    let brew: ManagerInstall = manager_install("brew", "jq").expect("brew");
    assert_eq!(brew.tool, "brew");
    assert_eq!(brew.argv, ["install", "jq"]);
    assert_eq!(brew.preview.expect("brew preview"), ["install", "-n", "jq"]);
    assert_eq!(brew.undo.expect("brew undo"), ["uninstall", "jq"]);

    let nix = manager_install("nix", "jq").expect("nix");
    assert_eq!(nix.tool, "nix-env");
    assert_eq!(nix.argv, ["-iA", "nixpkgs.jq"]);
    assert_eq!(
        nix.preview.expect("nix preview"),
        ["--dry-run", "-iA", "nixpkgs.jq"]
    );
    assert_eq!(nix.undo.expect("nix undo"), ["-e", "jq"]);

    for manager in ["apt", "apt-get"] {
        let apt = manager_install(manager, "jq").expect("apt");
        assert_eq!(apt.tool, "apt-get");
        assert_eq!(apt.argv, ["install", "jq"]);
        assert_eq!(apt.preview.expect("apt preview"), ["install", "-s", "jq"]);
        assert_eq!(apt.undo.expect("apt undo"), ["remove", "jq"]);
    }

    let dnf = manager_install("dnf", "jq").expect("dnf");
    assert_eq!(dnf.tool, "dnf");
    assert_eq!(dnf.argv, ["install", "jq"]);
    assert_eq!(
        dnf.preview.expect("dnf preview"),
        ["install", "--assumeno", "jq"]
    );
    assert_eq!(dnf.undo.expect("dnf undo"), ["remove", "jq"]);

    let pacman = manager_install("pacman", "jq").expect("pacman");
    assert_eq!(pacman.tool, "pacman");
    assert_eq!(pacman.argv, ["-S", "jq"]);
    assert_eq!(
        pacman.preview.expect("pacman preview"),
        ["-S", "--print", "jq"]
    );
    assert_eq!(pacman.undo.expect("pacman undo"), ["-R", "jq"]);

    // an unmodelled manager falls through to the spec's own argv
    assert!(manager_install("cargo-install", "jq").is_none());
}

#[test]
fn ephemeral_is_only_nix_run_and_the_other_runners_are_on_demand_not_ephemeral() {
    assert!(spec("nix run", "jq").is_ephemeral());
    assert!(spec("nix run", "jq").is_on_demand());
    assert!(spec("uvx", "ruff").is_on_demand());
    assert!(!spec("uvx", "ruff").is_ephemeral());
    assert!(spec("npx", "prettier").is_on_demand());
    assert!(!spec("npx", "prettier").is_ephemeral());
    assert!(!spec("brew", "jq").is_ephemeral());
    assert!(!spec("apt", "jq").is_on_demand());
}
