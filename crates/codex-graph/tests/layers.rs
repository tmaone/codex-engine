//! §7.8 layer vocabulary, pair table, `@layers` and the host-seam shell / PATH fixtures.

use std::path::{Path, PathBuf};

use codex_graph::layers::{
    Layer, LayerEntry, PAIR_TABLE, PairEnv, layers_of, siblings_with, winning_entry, winning_layer,
};
use codex_graph::{Graph, Host, PathSource, Platform};
use codex_proto::{Cell, CellKind, DataValue, Facet};

fn layer_names(cell: &Cell) -> Vec<String> {
    let Some(DataValue::List(items)) = cell.facet_value(Facet::Layers) else {
        panic!("no @layers list on {}", cell.path);
    };
    items
        .iter()
        .map(|item| {
            let DataValue::Map(map) = item else {
                panic!("layer entry is not a map: {item:?}");
            };
            let Some(DataValue::Str(name)) = map.get("layer") else {
                panic!("layer entry has no layer name");
            };
            name.clone()
        })
        .collect()
}

fn layer_entry<'a>(cell: &'a Cell, layer: &str) -> &'a DataValue {
    let Some(DataValue::List(items)) = cell.facet_value(Facet::Layers) else {
        panic!("no @layers list on {}", cell.path);
    };
    items
        .iter()
        .find_map(|item| {
            let DataValue::Map(map) = item else {
                return None;
            };
            let DataValue::Str(name) = map.get("layer")? else {
                return None;
            };
            (name == layer).then_some(item)
        })
        .unwrap_or_else(|| panic!("no {layer} layer on {}", cell.path))
}

fn field<'a>(entry: &'a DataValue, key: &str) -> &'a DataValue {
    let DataValue::Map(map) = entry else {
        panic!("entry is not a map");
    };
    map.get(key).unwrap_or_else(|| panic!("no field {key}"))
}

fn entry(layer: Layer, value: &str) -> LayerEntry {
    LayerEntry::new(
        layer,
        format!("source-{}", layer.name()),
        DataValue::Str(value.to_string()),
    )
}

#[test]
fn the_vocabulary_is_closed_and_snake_case() {
    let names: Vec<&str> = Layer::ALL.iter().map(|layer| layer.name()).collect();
    assert_eq!(
        names,
        vec![
            "os_default",
            "declaration",
            "package",
            "admin",
            "user",
            "env"
        ]
    );
    for layer in Layer::ALL {
        assert_eq!(
            serde_json::to_string(&layer).expect("serialize"),
            format!("\"{}\"", layer.name())
        );
        assert_eq!(
            serde_json::from_str::<Layer>(&format!("\"{}\"", layer.name())).expect("deserialize"),
            layer
        );
    }
    assert!(serde_json::from_str::<Layer>("\"bogus\"").is_err());
    assert_eq!(Layer::ALL.len(), 6);
}

#[test]
fn precedence_is_total_and_declaration_never_wins() {
    for a in Layer::ALL {
        for b in Layer::ALL {
            if a == Layer::Declaration {
                assert!(!a.wins_over(b), "{a:?} must never win");
            } else if b == Layer::Declaration {
                assert!(a.wins_over(b), "{a:?} beats declaration");
            } else {
                assert_eq!(
                    a.wins_over(b),
                    a.precedence() > b.precedence(),
                    "{a:?} vs {b:?}"
                );
            }
        }
    }
    let ordered = layers_of(vec![
        entry(Layer::Env, "env"),
        entry(Layer::Admin, "admin"),
        entry(Layer::User, "user"),
        entry(Layer::Declaration, "decl"),
        entry(Layer::Package, "pkg"),
        entry(Layer::OsDefault, "os"),
    ]);
    let names: Vec<&str> = ordered.iter().map(|entry| entry.layer.name()).collect();
    assert_eq!(
        names,
        vec![
            "os_default",
            "declaration",
            "package",
            "admin",
            "user",
            "env"
        ]
    );
    assert_eq!(winning_layer(&ordered), Some(Layer::Env));
    assert_eq!(
        winning_entry(&ordered).map(|entry| entry.value.clone()),
        Some(DataValue::Str("env".to_string()))
    );
    assert!(!ordered[1].shadowed, "declaration is never shadowed");
    assert!(!ordered[5].shadowed, "winner is never shadowed");
    for index in [0, 2, 3, 4] {
        assert!(ordered[index].shadowed, "index {index}");
    }

    let with_declaration = layers_of(vec![
        entry(Layer::Declaration, "decl"),
        entry(Layer::OsDefault, "os"),
    ]);
    assert_eq!(winning_layer(&with_declaration), Some(Layer::OsDefault));
    assert_eq!(with_declaration[0].layer, Layer::OsDefault);
    assert!(!with_declaration[0].shadowed);
    assert_eq!(with_declaration[1].layer, Layer::Declaration);
    assert!(!with_declaration[1].shadowed);
}

#[test]
fn the_pair_table_rows_resolve_with_xdg_and_system_config_dirs() {
    let expected = [
        ("/etc", "~/.config"),
        ("/usr/share", "~/.local/share"),
        ("/usr/share/man", "~/.local/share/man"),
        ("/Library/LaunchDaemons", "~/Library/LaunchAgents"),
        ("/Library/Preferences", "~/Library/Preferences"),
        (
            "/Library/Application Support",
            "~/Library/Application Support",
        ),
        ("/var/lib", "~/.local/state"),
        ("/var/cache", "~/.cache"),
    ];
    assert_eq!(PAIR_TABLE.len(), expected.len());
    for (pair, (admin, user)) in PAIR_TABLE.iter().zip(expected) {
        assert_eq!(pair.admin, admin);
        assert_eq!(pair.user, user);
    }

    let home = Path::new("/home/tester");
    let env = PairEnv::new(home);
    for (admin, user) in [
        ("/etc/app/conf", "/home/tester/.config/app/conf"),
        ("/usr/share/app", "/home/tester/.local/share/app"),
        (
            "/usr/share/man/man1/x.1",
            "/home/tester/.local/share/man/man1/x.1",
        ),
        (
            "/Library/LaunchDaemons/a.plist",
            "/home/tester/Library/LaunchAgents/a.plist",
        ),
        (
            "/Library/Preferences/a.plist",
            "/home/tester/Library/Preferences/a.plist",
        ),
        (
            "/Library/Application Support/App/x",
            "/home/tester/Library/Application Support/App/x",
        ),
        ("/var/lib/app", "/home/tester/.local/state/app"),
        ("/var/cache/app", "/home/tester/.cache/app"),
    ] {
        assert_eq!(
            siblings_with(Path::new(admin), &env),
            Some(PathBuf::from(user)),
            "admin {admin}"
        );
        assert_eq!(
            siblings_with(Path::new(user), &env),
            Some(PathBuf::from(admin)),
            "user {user}"
        );
    }
    assert_eq!(siblings_with(Path::new("/tmp/other"), &env), None);
    assert_eq!(
        siblings_with(Path::new("~/Library/Preferences/a"), &env),
        Some(PathBuf::from("/Library/Preferences/a"))
    );

    let xdg = PairEnv::new(home)
        .with_system_config_dirs(vec![PathBuf::from("/opt/etc")])
        .with_config_home("/x/config")
        .with_data_home("/x/data")
        .with_state_home("/x/state")
        .with_cache_home("/x/cache");
    assert_eq!(
        siblings_with(Path::new("/opt/etc/app"), &xdg),
        Some(PathBuf::from("/x/config/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/usr/share/app"), &xdg),
        Some(PathBuf::from("/x/data/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/usr/share/man/app"), &xdg),
        Some(PathBuf::from("/x/data/man/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/var/lib/app"), &xdg),
        Some(PathBuf::from("/x/state/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/var/cache/app"), &xdg),
        Some(PathBuf::from("/x/cache/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/x/config/app"), &xdg),
        Some(PathBuf::from("/opt/etc/app"))
    );
    assert_eq!(
        siblings_with(Path::new("/etc/app"), &xdg),
        None,
        "SYSTEM_CONFIG_DIRS replaces the /etc admin base"
    );
    assert_eq!(
        siblings_with(Path::new("/Library/Preferences/a"), &xdg),
        Some(PathBuf::from("/home/tester/Library/Preferences/a")),
        "macOS rows are not XDG-overridden"
    );
}

#[test]
fn shell_default_layers_are_hermetic_through_the_host_seam() {
    let temp = tempfile::tempdir().expect("tempdir");
    let host = Host::new(Platform::MacOs, temp.path())
        .with_login_shells(
            "/etc/shells",
            vec![
                "/bin/bash".to_string(),
                "/bin/zsh".to_string(),
                "/opt/homebrew/bin/fish".to_string(),
            ],
        )
        .with_os_default_shell("/bin/zsh")
        .with_account_shell(
            "/opt/homebrew/bin/fish",
            "dscl . -read /Users/tester UserShell",
        );
    let graph = Graph::with_host(host);

    let default = graph.resolve_str("shell.default").expect("shell.default");
    assert_eq!(default.kind, Some(CellKind::Shell));
    assert_eq!(
        default.value,
        DataValue::Path("/opt/homebrew/bin/fish".into())
    );
    assert_eq!(
        default.facet_value(Facet::Layer),
        Some(&DataValue::Str("user".into()))
    );
    assert_eq!(
        default.facet_value(Facet::DescOrigin),
        Some(&DataValue::Str("generated".into()))
    );
    assert_eq!(
        layer_names(&default),
        vec!["os_default", "declaration", "user"]
    );
    let os = layer_entry(&default, "os_default");
    assert_eq!(field(os, "value"), &DataValue::Path("/bin/zsh".into()));
    assert_eq!(field(os, "shadowed"), &DataValue::Bool(true));
    let declaration = layer_entry(&default, "declaration");
    assert_eq!(
        field(declaration, "source"),
        &DataValue::Str("/etc/shells".into())
    );
    assert_eq!(field(declaration, "shadowed"), &DataValue::Bool(false));
    let user = layer_entry(&default, "user");
    assert_eq!(
        field(user, "source"),
        &DataValue::Str("dscl . -read /Users/tester UserShell".into())
    );
    assert_eq!(
        field(user, "value"),
        &DataValue::Path("/opt/homebrew/bin/fish".into())
    );
    assert_eq!(field(user, "shadowed"), &DataValue::Bool(false));
    assert_eq!(
        default.facet_value(Facet::Allowed),
        Some(&DataValue::List(vec![
            DataValue::Path("/bin/bash".into()),
            DataValue::Path("/bin/zsh".into()),
            DataValue::Path("/opt/homebrew/bin/fish".into()),
        ]))
    );

    let os_default = graph
        .resolve_str("shell.os_default")
        .expect("shell.os_default");
    assert_eq!(os_default.value, DataValue::Path("/bin/zsh".into()));
    assert_eq!(
        os_default.facet_value(Facet::Layer),
        Some(&DataValue::Str("os_default".into()))
    );

    let valid = graph.resolve_str("shell.valid").expect("shell.valid");
    assert_eq!(
        valid.value,
        DataValue::List(vec![
            DataValue::Path("/bin/bash".into()),
            DataValue::Path("/bin/zsh".into()),
            DataValue::Path("/opt/homebrew/bin/fish".into()),
        ])
    );
    assert_eq!(
        valid.facet_value(Facet::Layer),
        Some(&DataValue::Str("declaration".into()))
    );
    assert_eq!(layer_names(&valid), vec!["declaration"]);
    assert!(!matches!(
        field(layer_entry(&valid, "declaration"), "shadowed"),
        DataValue::Bool(true)
    ));

    let children: Vec<String> = graph
        .children(&"shell".parse().expect("path"))
        .expect("children")
        .iter()
        .map(|cell| cell.path.to_string())
        .collect();
    assert_eq!(
        children,
        vec![
            "shell.config",
            "shell.default",
            "shell.endpoints",
            "shell.installed",
            "shell.os_default",
            "shell.valid"
        ]
    );
}

#[test]
fn shell_env_layer_wins_when_shell_is_set() {
    let temp = tempfile::tempdir().expect("tempdir");
    let host = Host::new(Platform::Linux, temp.path())
        .with_login_shells("/etc/shells", vec!["/bin/bash".to_string()])
        .with_account_shell("/bin/bash", "getent passwd tester")
        .with_var("SHELL", "/bin/dash");
    let graph = Graph::with_host(host);
    let default = graph.resolve_str("shell.default").expect("shell.default");
    assert_eq!(default.value, DataValue::Path("/bin/dash".into()));
    assert_eq!(
        default.facet_value(Facet::Layer),
        Some(&DataValue::Str("env".into()))
    );
    assert_eq!(
        layer_names(&default),
        vec!["os_default", "declaration", "user", "env"]
    );
    assert!(!matches!(
        field(layer_entry(&default, "env"), "shadowed"),
        DataValue::Bool(true)
    ));
    for layer in ["os_default", "user"] {
        assert_eq!(
            field(layer_entry(&default, layer), "shadowed"),
            &DataValue::Bool(true),
            "{layer}"
        );
    }
    assert_eq!(
        field(layer_entry(&default, "declaration"), "shadowed"),
        &DataValue::Bool(false)
    );
}

#[test]
fn env_path_layers_are_hermetic_through_the_host_seam() {
    let temp = tempfile::tempdir().expect("tempdir");
    let home = temp.path();
    let fish_dir = home.join(".config/fish");
    std::fs::create_dir_all(&fish_dir).expect("fish dir");
    let fish_config = fish_dir.join("config.fish");
    std::fs::write(
        &fish_config,
        "# user PATH\nfish_add_path ~/.local/bin\nset -gx EDITOR vim\nset -gx PATH /opt/user/bin /usr/bin\n",
    )
    .expect("fish config");
    std::fs::create_dir_all(home.join(".local/bin")).expect("local bin");

    let host = Host::new(Platform::MacOs, home)
        .with_os_default_path(PathSource::new(
            "/etc/paths",
            vec!["/usr/bin".to_string(), "/bin".to_string()],
        ))
        .with_admin_paths(vec![PathSource::new(
            "/etc/paths.d/brew",
            vec!["/opt/homebrew/bin".to_string()],
        )])
        .with_package_paths(vec![PathSource::new(
            "package provider Homebrew macOS arm64: /opt/homebrew/bin",
            vec!["/opt/homebrew/bin".to_string()],
        )])
        .with_fish_config(&fish_config)
        .with_var("PATH", "/usr/bin:/bin");
    let graph = Graph::with_host(host);
    let cell = graph.resolve_str("env.PATH").expect("env.PATH");
    assert_eq!(
        cell.value,
        DataValue::List(vec![
            DataValue::Path("/usr/bin".into()),
            DataValue::Path("/bin".into()),
        ])
    );
    assert_eq!(
        cell.facet_value(Facet::Layer),
        Some(&DataValue::Str("env".into()))
    );
    assert_eq!(
        cell.facet_value(Facet::DescOrigin),
        Some(&DataValue::Str("derived".into()))
    );
    assert_eq!(
        layer_names(&cell),
        vec!["os_default", "package", "admin", "user", "env"]
    );
    assert_eq!(
        field(layer_entry(&cell, "os_default"), "source"),
        &DataValue::Str("/etc/paths".into())
    );
    assert_eq!(
        field(layer_entry(&cell, "admin"), "source"),
        &DataValue::Str("/etc/paths.d/brew".into())
    );
    let user = layer_entry(&cell, "user");
    assert_eq!(
        field(user, "source"),
        &DataValue::Str(fish_config.display().to_string())
    );
    let DataValue::List(user_paths) = field(user, "value") else {
        panic!("user PATH is not a list");
    };
    assert_eq!(
        user_paths,
        &vec![
            DataValue::Path("/opt/user/bin".into()),
            DataValue::Path("/usr/bin".into()),
            DataValue::Path(home.join(".local/bin")),
        ]
    );
    assert_eq!(
        field(layer_entry(&cell, "env"), "source"),
        &DataValue::Str("daemon".into())
    );
    for layer in ["os_default", "package", "admin", "user"] {
        assert_eq!(
            field(layer_entry(&cell, layer), "shadowed"),
            &DataValue::Bool(true),
            "{layer}"
        );
    }
    assert_eq!(
        field(layer_entry(&cell, "env"), "shadowed"),
        &DataValue::Bool(false)
    );
}
