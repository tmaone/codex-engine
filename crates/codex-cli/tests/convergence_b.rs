//! T171 convergence B — `dev.<subdomain>.ensure` / `dev.baseline` cells, `pkg.nix.installer`,
//! and a `jobs.toml` verb-sequence job through `codex job run`.

use std::path::Path;
use std::process::Command;

fn codex(home: &Path, path: &str, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .output()
        .expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn script(dir: &Path, name: &str) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

/// `codex get <cell> --json` prints the cell envelope: the value is `facets.value`.
fn value_of(out: &str) -> serde_json::Value {
    let envelope: serde_json::Value = serde_json::from_str(out).expect("json");
    envelope["facets"]["value"].clone()
}

#[test]
fn dev_subdomain_ensure_cell_names_the_manager_in_a_dry_run() {
    let home = tempfile::tempdir().expect("tempdir");
    let bin = home.path().join("bin");
    script(&bin, "brew");
    let path = bin.to_string_lossy().to_string();
    let (ok, out, err) = codex(home.path(), &path, &["get", "dev.build.ensure", "--json"]);
    assert!(ok, "{out}\n{err}");
    let value = value_of(&out);
    assert_eq!(value["subdomain"], "build");
    assert_eq!(value["manager"], "brew");
    assert_eq!(value["simulate"], true);
    let missing = value["missing"].as_array().expect("missing");
    assert!(!missing.is_empty(), "{out}");
    let first = missing[0].as_str().expect("tool");
    let row = value["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|r| r["tool"] == serde_json::json!(first))
        .expect("row");
    assert_eq!(row["dry_run"], true);
    assert_eq!(row["manager"], "brew");
    // baseline plan: report only
    let (ok, out, err) = codex(home.path(), &path, &["get", "dev.baseline", "--json"]);
    assert!(ok, "{out}\n{err}");
    let baseline = value_of(&out);
    assert_eq!(baseline["dry_run"], true);
    assert!(baseline["baseline"].as_array().expect("argv").len() == 1);
}

#[test]
fn pkg_nix_installer_cell_offers_the_installer_when_nix_is_absent() {
    let home = tempfile::tempdir().expect("tempdir");
    let bin = home.path().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let path = bin.to_string_lossy().to_string();
    let (ok, out, err) = codex(home.path(), &path, &["get", "pkg.nix.installer", "--json"]);
    assert!(ok, "{out}\n{err}");
    let status = value_of(&out);
    assert_eq!(status["nix_present"], false);
    assert_eq!(status["offer"]["preferred"], "nix-installer");
}

#[test]
fn verbs_job_in_jobs_toml_runs_through_the_resolver_and_records_a_run() {
    let home = tempfile::tempdir().expect("tempdir");
    let config = home.path().join(".config/codex");
    std::fs::create_dir_all(&config).expect("mkdir");
    std::fs::write(
        config.join("jobs.toml"),
        "[verb-probe]\nname = \"verb-probe\"\nverbs = [\"1 + 1\"]\nschedule = { type = \"interval\", interval = \"1h\" }\n",
    )
    .expect("write jobs.toml");
    let path = "/usr/bin:/bin".to_string();
    let (ok, out, err) = codex(home.path(), &path, &["job", "run", "verb-probe"]);
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("Job 'verb-probe' completed: success (1 verb(s))"),
        "{out}"
    );
    assert!(out.contains("2"), "the verb result: {out}");
    // the run is in the job state (`@last_run`)
    let (ok, out, err) = codex(
        home.path(),
        &path,
        &["job", "status", "verb-probe", "--json"],
    );
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("\"success\""), "{out}");
}
