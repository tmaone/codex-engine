//! Integration tests for `codex-elevated` — allowlist enforcement and config persistence.

use codex_elevated::{Allowlist, AllowlistEntry, ElevatedConfig, ElevatedOp, ElevatedServer};

fn config_with(ops: Vec<AllowlistEntry>) -> ElevatedConfig {
    ElevatedConfig {
        allowlist: Allowlist { operations: ops },
        socket_path: None,
        capability_token: None,
    }
}

#[tokio::test]
async fn allowlisted_op_is_allowed_but_outside_op_is_refused() {
    let config = config_with(vec![AllowlistEntry {
        op: ElevatedOp::WriteFile {
            path: std::path::PathBuf::from("/etc/test"),
            content: "test".to_string(),
        },
        description: "write /etc/test".to_string(),
        enabled: true,
    }]);
    let server = ElevatedServer::new(config);

    let allowed = ElevatedOp::WriteFile {
        path: std::path::PathBuf::from("/etc/test"),
        content: "test".to_string(),
    };
    assert!(server.is_allowed(&allowed).await);

    let refused = ElevatedOp::InstallPackage {
        manager: "brew".to_string(),
        package: "jq".to_string(),
    };
    assert!(!server.is_allowed(&refused).await);
    let err = server.execute(refused).await.expect_err("not allowed");
    assert!(err.to_string().contains("not allowed"));
}

#[tokio::test]
async fn disabled_allowlist_entry_is_refused() {
    let config = config_with(vec![AllowlistEntry {
        op: ElevatedOp::Systemctl {
            args: vec!["start".to_string(), "foo".to_string()],
        },
        description: "systemctl".to_string(),
        enabled: false,
    }]);
    let server = ElevatedServer::new(config);
    let op = ElevatedOp::Systemctl {
        args: vec!["start".to_string(), "foo".to_string()],
    };
    assert!(!server.is_allowed(&op).await);
}

#[test]
fn allowlist_roundtrips_through_json() {
    let op = ElevatedOp::WriteFile {
        path: std::path::PathBuf::from("/etc/x"),
        content: "y".to_string(),
    };
    let json = serde_json::to_string(&op).expect("serialize");
    let back: ElevatedOp = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(op, back);
}

#[test]
fn config_roundtrips_through_toml() {
    let config = config_with(vec![AllowlistEntry {
        op: ElevatedOp::CreateDir {
            path: std::path::PathBuf::from("/usr/local/lib/foo"),
            mode: 0o755,
        },
        description: "create dir".to_string(),
        enabled: true,
    }]);
    let text = toml::to_string_pretty(&config).expect("toml");
    let back: ElevatedConfig = toml::from_str(&text).expect("parse");
    assert_eq!(
        config.allowlist.operations.len(),
        back.allowlist.operations.len()
    );
}
