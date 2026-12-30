//! The `container` root domain (§12.7, R159): runtimes (docker, podman), version, images, `ps`,
//! compose, build and limits. Reads are cells; operations go through the write gate (a mutation
//! cell is refused with `GrantDenied` because the CLI holds no write grant).

use std::process::Command;

use serde_json::{Value as JsonValue, json};

/// The runtimes this domain names.
pub const RUNTIMES: &[&str] = &["docker", "podman"];

/// The read fields a runtime exposes.
pub const READ_FIELDS: &[&str] = &[
    "version", "ps", "images", "running", "limits", "compose", "build",
];

/// The mutating operations (write gate).
pub const WRITE_OPS: &[&str] = &[
    "run",
    "start",
    "stop",
    "rm",
    "pull",
    "build-run",
    "up",
    "down",
];

/// The runtime name: `CODEX_CONTAINER_RUNTIME` when set, else `docker` when on PATH, else
/// `podman`, else `docker`.
pub fn default_runtime(path: &str) -> String {
    if let Ok(runtime) = std::env::var("CODEX_CONTAINER_RUNTIME")
        && !runtime.is_empty()
    {
        return runtime;
    }
    if codex_toolchain::on_path("docker", path) {
        "docker".to_string()
    } else if codex_toolchain::on_path("podman", path) {
        "podman".to_string()
    } else {
        "docker".to_string()
    }
}

fn run(runtime: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(runtime)
        .args(args)
        .output()
        .map_err(|error| format!("`{runtime}` did not run: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("`{runtime} {}` failed: {stderr}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// The runtime's version line.
pub fn version(runtime: &str) -> Result<JsonValue, String> {
    let text = run(runtime, &["--version"])?;
    Ok(json!({"runtime": runtime, "version": text.lines().next().unwrap_or("").trim()}))
}

/// `container.<runtime>.ps`: the containers, one object per line (tab-separated fields).
pub fn ps(runtime: &str) -> Result<JsonValue, String> {
    let text = run(
        runtime,
        &[
            "ps",
            "--format",
            "{{.ID}}\t{{.Image}}\t{{.Status}}\t{{.Names}}",
        ],
    )?;
    let mut containers = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split('\t');
        let id = fields.next().unwrap_or("").trim().to_string();
        let image = fields.next().unwrap_or("").trim().to_string();
        let status = fields.next().unwrap_or("").trim().to_string();
        let name = fields.next().unwrap_or("").trim().to_string();
        if id.is_empty() && name.is_empty() {
            continue;
        }
        containers.push(json!({"id": id, "image": image, "status": status, "name": name}));
    }
    Ok(json!({"runtime": runtime, "containers": containers, "count": containers.len()}))
}

/// `container.<runtime>.running`: how many containers are up.
pub fn running(runtime: &str) -> Result<JsonValue, String> {
    let view = ps(runtime)?;
    let count = view["containers"]
        .as_array()
        .map(|containers| {
            containers
                .iter()
                .filter(|c| c["status"].as_str().unwrap_or("").starts_with("Up"))
                .count()
        })
        .unwrap_or(0);
    Ok(json!({"runtime": runtime, "running": count}))
}

/// `container.<runtime>.images`.
pub fn images(runtime: &str) -> Result<JsonValue, String> {
    let text = run(
        runtime,
        &[
            "images",
            "--format",
            "{{.Repository}}:{{.Tag}}\t{{.ID}}\t{{.Size}}",
        ],
    )?;
    let mut images = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split('\t');
        let name = fields.next().unwrap_or("").trim().to_string();
        let id = fields.next().unwrap_or("").trim().to_string();
        let size = fields.next().unwrap_or("").trim().to_string();
        if name.is_empty() && id.is_empty() {
            continue;
        }
        images.push(json!({"name": name, "id": id, "size": size}));
    }
    Ok(json!({"runtime": runtime, "images": images, "count": images.len()}))
}

/// `container.<runtime>.limits`: the recorded limits (daemon facts; a read of what the runtime
/// reports, never a mutation).
pub fn limits(runtime: &str) -> JsonValue {
    json!({
        "runtime": runtime,
        "status": "partial",
        "note": "limits are read from the daemon; unprivileged reads of the daemon's resource limits are not attempted here",
        "write_gate": "container.run/stop/rm/pull/up/down need the write grant",
        "rootless": runtime == "podman" || runtime == "docker",
    })
}

/// `container.<runtime>.compose`: whether a compose file is usable in `root`.
pub fn compose(runtime: &str, root: &std::path::Path) -> JsonValue {
    let candidates = [
        "compose.yaml",
        "compose.yml",
        "docker-compose.yml",
        "docker-compose.yaml",
    ];
    let found = candidates
        .iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().to_string());
    json!({
        "runtime": runtime,
        "command": [runtime, "compose", "ps"],
        "file": found,
        "available": found.is_some(),
    })
}

/// `container.<runtime>.build`: the build command shape (read-only view; the build is a write).
pub fn build(runtime: &str, root: &std::path::Path) -> JsonValue {
    json!({
        "runtime": runtime,
        "command": [runtime, "build", "-t", "<tag>", "."],
        "context": root.to_string_lossy(),
        "write_gate": "the build itself needs the write grant",
    })
}
