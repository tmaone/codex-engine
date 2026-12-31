//! T171 convergence B — dev ensure plans for every subdomain, the baseline plan, reported
//! container limits.

use codex_dev::{DevModel, baseline_plan, container, db};
use codex_toolchain::ToolchainId;

fn toolchain(path: &str) -> ToolchainId {
    ToolchainId::host(path)
}

#[test]
fn dev_subdomain_ensure_plan_names_the_manager_for_a_missing_tool() {
    let dir = tempfile::tempdir().expect("tempdir");
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let brew = bin.join("brew");
    std::fs::write(&brew, "#!/bin/sh\nexit 0\n").expect("write brew");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&brew, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = bin.to_string_lossy().to_string();
    let model = DevModel::builtin();
    let plan = db::ensure_plan(&model, "build", &toolchain(&path), &path, true).expect("node plan");
    assert_eq!(plan["subdomain"], "build");
    assert_eq!(plan["manager"], "brew");
    assert!(plan["simulate"].as_bool().expect("simulate"));
    let missing: Vec<String> = serde_json::from_value(plan["missing"].clone()).expect("missing");
    assert!(
        !missing.is_empty(),
        "every build tool should be missing on a bare PATH"
    );
    let tool = &missing[0];
    let rows = plan["tools"].as_array().expect("tools");
    let row = rows
        .iter()
        .find(|r| r["tool"] == serde_json::json!(tool))
        .expect("row for the missing tool");
    assert_eq!(row["dry_run"], true);
    assert_eq!(row["manager"], "brew");
    assert_eq!(row["argv"][0], "install");
    assert_eq!(row["argv"][1], serde_json::json!(tool));
    // an unknown subdomain has no plan
    assert!(db::ensure_plan(&model, "no-such-subdomain", &toolchain(&path), &path, true).is_none());
}

#[test]
fn baseline_plan_is_a_report_never_an_execution() {
    let plan = baseline_plan("debian", "", &toolchain(""));
    assert_eq!(plan["dry_run"], true);
    assert!(
        plan["elevation"]
            .as_str()
            .expect("elevation")
            .contains("sudo")
    );
    let baseline = plan["baseline"].as_array().expect("baseline");
    assert!(baseline[0].as_str().expect("argv").contains("apt-get"));
    let macos = baseline_plan("macos", "", &toolchain(""));
    assert!(
        macos["baseline"][0]
            .as_str()
            .expect("argv")
            .contains("xcode-select")
    );
}

#[test]
fn container_limits_read_what_the_runtime_reports() {
    let report = r#"{"NCPU":8,"MemTotal":17179869184,"SecurityOptions":["name=rootless"]}"#;
    let limits = container::limits_from_info("docker", report).expect("reported limits");
    assert_eq!(limits["status"], "reported");
    assert_eq!(limits["cpus"], 8);
    assert_eq!(limits["memory_bytes"], 17_179_869_184u64);
    assert_eq!(limits["rootless"], true);
    // a report with neither field is not a report
    assert!(container::limits_from_info("docker", r#"{"ServerVersion":"x"}"#).is_none());
    // no runtime on PATH stays `partial`
    let partial = container::limits("definitely-not-a-runtime");
    assert_eq!(partial["status"], "partial");
}
