//! M5 acceptance 1 & 5 at the resolver level: `shell.default` on a Debian box (injected host) and
//! on a macOS host, the `@layers` naming the load-order layers, the installed set and the shell
//! endpoints.

use codex_graph::{Host, Platform, Resolver, ShellResolver};
use codex_proto::{DataValue, Facet};
use serde_json::Value;

fn debian_host(home: &std::path::Path) -> Host {
    Host::new(Platform::Linux, home)
        .with_login_shells(
            "/etc/shells",
            vec!["/bin/sh".into(), "/bin/bash".into(), "/usr/bin/dash".into()],
        )
        .with_os_default_shell("/bin/bash")
        .with_account_shell("/bin/bash", "getent passwd tester")
        .with_var("PATH", "/usr/bin:/bin")
}

#[test]
fn shell_default_on_a_debian_box_is_the_account_shell_and_the_layers_name_the_load_order() {
    let dir = tempfile::tempdir().expect("tempdir");
    let resolver = ShellResolver::new(debian_host(dir.path()));
    let cell = resolver
        .resolve(&"shell.default".parse().expect("path"))
        .expect("resolve");
    assert_eq!(
        cell.facet_value(Facet::Value),
        Some(&DataValue::Path("/bin/bash".into()))
    );
    let json = serde_json::to_value(&cell).expect("serialize");
    let layers = json["facets"]["layers"].as_array().expect("layers");
    let names: Vec<&str> = layers
        .iter()
        .map(|l| l["layer"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["os_default", "declaration", "user"]);
    assert_eq!(layers[0]["value"]["$path"], "/bin/bash");
    let user = layers
        .iter()
        .find(|l| l["layer"] == "user")
        .expect("user layer");
    assert_eq!(user["source"], "getent passwd tester");
    assert_eq!(user["shadowed"], false);
    // no $SHELL on the Debian host: the account shell wins
    let declaration = layers
        .iter()
        .find(|l| l["layer"] == "declaration")
        .expect("declaration layer");
    assert_eq!(declaration["source"], "/etc/shells");
}

#[test]
fn shell_default_on_macos_takes_the_env_layer_when_shell_is_set() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = Host::new(Platform::MacOs, dir.path())
        .with_os_default_shell("/bin/zsh")
        .with_login_shells(
            "/etc/shells",
            vec![
                "/bin/zsh".into(),
                "/bin/bash".into(),
                "/opt/homebrew/bin/fish".into(),
            ],
        )
        .with_account_shell(
            "/opt/homebrew/bin/fish",
            "dscl . -read /Users/tester UserShell",
        )
        .with_var("SHELL", "/bin/zsh")
        .with_var("PATH", "/usr/bin:/bin");
    let resolver = ShellResolver::new(host);
    let cell = resolver
        .resolve(&"shell.default".parse().expect("path"))
        .expect("resolve");
    assert_eq!(
        cell.facet_value(Facet::Value),
        Some(&DataValue::Path("/bin/zsh".into()))
    );
    let json = serde_json::to_value(&cell).expect("serialize");
    let layers = json["facets"]["layers"].as_array().expect("layers");
    let names: Vec<&str> = layers
        .iter()
        .map(|l| l["layer"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["os_default", "declaration", "user", "env"]);
    let env = layers
        .iter()
        .find(|l| l["layer"] == "env")
        .expect("env layer");
    assert_eq!(env["source"], "$SHELL");
    assert_eq!(env["shadowed"], false);
    let user = layers
        .iter()
        .find(|l| l["layer"] == "user")
        .expect("user layer");
    assert_eq!(user["shadowed"], true);
    assert_eq!(user["value"]["$path"], "/opt/homebrew/bin/fish");
    // without $SHELL the account shell wins
    let host = Host::new(Platform::MacOs, dir.path())
        .with_os_default_shell("/bin/zsh")
        .with_login_shells(
            "/etc/shells",
            vec!["/bin/zsh".into(), "/opt/homebrew/bin/fish".into()],
        )
        .with_account_shell(
            "/opt/homebrew/bin/fish",
            "dscl . -read /Users/tester UserShell",
        );
    let resolver = ShellResolver::new(host);
    let cell = resolver
        .resolve(&"shell.default".parse().expect("path"))
        .expect("resolve");
    assert_eq!(
        cell.facet_value(Facet::Value),
        Some(&DataValue::Path("/opt/homebrew/bin/fish".into()))
    );
}

#[test]
fn shell_installed_and_endpoints_on_a_debian_box() {
    let dir = tempfile::tempdir().expect("tempdir");
    let resolver = ShellResolver::new(debian_host(dir.path()));
    let installed = resolver
        .resolve(&"shell.installed".parse().expect("path"))
        .expect("resolve");
    let json = serde_json::to_value(&installed).expect("serialize");
    let shells = json["value"]["shells"].as_array().expect("shells");
    let find = |name: &str| -> Value {
        shells
            .iter()
            .find(|item| item["name"] == name)
            .unwrap_or_else(|| panic!("shell {name} missing"))
            .clone()
    };
    assert_eq!(find("bash")["present"], true);
    assert_eq!(find("bash")["adapter"], "bash");
    assert_eq!(find("bash")["declared"], true);
    // fish is in the default set but neither declared nor on PATH on this Debian fixture
    assert_eq!(find("fish")["present"], false);
    assert_eq!(find("fish")["adapter"], "fish");
    assert_eq!(find("dash")["posix"], true);
    assert_eq!(find("sh")["adapter"], "bash");

    let endpoints = resolver
        .resolve(&"shell.endpoints".parse().expect("path"))
        .expect("resolve");
    let json = serde_json::to_value(&endpoints).expect("serialize");
    assert_eq!(json["value"]["default"], "/bin/bash");
    let names: Vec<&str> = json["value"]["endpoints"]
        .as_array()
        .expect("endpoints")
        .iter()
        .map(|e| e["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["login", "interactive", "command", "env"]);

    // shell.config.zsh names the zsh load order and the ENV surfaces
    let zsh = resolver
        .resolve(&"shell.config.zsh".parse().expect("path"))
        .expect("resolve");
    let json = serde_json::to_value(&zsh).expect("serialize");
    let first = &json["value"].as_array().expect("files")[0]["path"];
    assert_eq!(first, "/etc/zsh/zshenv");
    let bash_order = resolver
        .resolve(&"shell.config.bash".parse().expect("path"))
        .expect("resolve");
    let json = serde_json::to_value(&bash_order).expect("serialize");
    assert_eq!(
        json["value"].as_array().expect("files")[0]["path"],
        "/etc/profile"
    );
    let home = dir.path().to_string_lossy().to_string();
    assert_eq!(
        json["value"].as_array().expect("files")[4]["path"],
        format!("{home}/.bashrc")
    );
    // shell.config.<unknown> is absent, not an error
    let absent = resolver
        .resolve(&"shell.config.csh".parse().expect("path"))
        .expect("resolve");
    let absent_json = serde_json::to_value(&absent).expect("serialize");
    assert!(absent_json.is_object());
}
