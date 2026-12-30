//! T131 in-process tests for `resources/read` (public `Server::read_resource_as` seam).

use std::fs;
use std::path::PathBuf;

use codex_mcp::{Server, ServerOptions, Session, audit, init_agent, verify_chain};
use serde_json::{Value, json};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    state_root: PathBuf,
    config_root: PathBuf,
    fish_dir: PathBuf,
    fish_config: PathBuf,
    outside_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home with space");
        let cache = home.join(".cache").join("codex");
        let config_root = home.join(".config").join("codex");
        let fish_dir = home.join(".config").join("fish");
        let outside_dir = dir.path().join("outside");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_root).expect("config root");
        fs::create_dir_all(&outside_dir).expect("outside dir");
        let fish_config = fish_dir.join("config.fish");
        fs::write(
            &fish_config,
            "set -gx EDITOR vim\nset -gx WORKER_PROCESSES 4\n",
        )
        .expect("write fish");
        let session = Session::for_home(&home, Some(cache.clone()));
        let state_root = session.state_root();
        Self {
            _dir: dir,
            home,
            cache,
            state_root,
            config_root,
            fish_dir,
            fish_config,
            outside_dir,
        }
    }

    fn server(&self) -> Server {
        Server::new(
            Session::for_home(&self.home, Some(self.cache.clone())),
            ServerOptions {
                read_only: false,
                agent: None,
            },
        )
    }

    fn install_agent(&self, id: &str, roots: &[&std::path::Path]) -> String {
        init_agent(&self.config_root, &self.home, id).expect("init agent");
        let token_path = self.config_root.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let config_path = self.config_root.join("agents").join(format!("{id}.toml"));
        let roots_toml: Vec<String> = roots
            .iter()
            .map(|root| {
                format!(
                    "\"{}\"",
                    root.display()
                        .to_string()
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"")
                )
            })
            .collect();
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = false\nexec = false\nnetwork = false\nconfirm = \"never\"\n",
            token_path.display().to_string().replace('\\', "\\\\"),
            roots_toml.join(", "),
        );
        fs::write(&config_path, body).expect("write config");
        token
    }

    fn cell_path(&self, key: &str) -> String {
        format!("config.\"{}\".{key}", self.fish_config.display())
    }
}

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn resource_uri(cell_path: &str, facet: Option<&str>) -> String {
    let mut uri = format!("codex://node/{}", percent_encode(cell_path));
    if let Some(facet) = facet {
        uri.push('@');
        uri.push_str(facet);
    }
    uri
}

fn code(result: &codex_mcp::ToolResult) -> &str {
    result
        .structured
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("")
}

#[test]
fn resource_read_returns_node_json_meta_facet_root_and_audit() {
    let fixture = Fixture::new();
    let token = fixture.install_agent("reader", &[&fixture.fish_dir]);
    let server = fixture.server();
    let path = fixture.cell_path("EDITOR");
    let uri = resource_uri(&path, None);
    assert!(uri.contains("%20"));
    assert!(uri.contains("%22"));

    let read = server.read_resource_as(&uri, Some(&token));
    assert!(!read.is_error, "error: {}", read.text);
    let contents = read.structured["contents"].as_array().expect("contents");
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0]["uri"], json!(uri));
    assert_eq!(contents[0]["mimeType"], json!("application/json"));
    let text = contents[0]["text"].as_str().expect("text");
    let body: Value = serde_json::from_str(text).expect("node JSON");
    assert_eq!(body["cell"], json!(path));
    assert_eq!(body["value"], json!(["vim"]));
    assert_eq!(body["facets"]["value"], json!(["vim"]));
    assert_eq!(body["ttlMs"], json!(1000));
    assert_eq!(body["cacheScope"], json!("private"));
    assert_eq!(read.structured["ttlMs"], json!(1000));
    assert_eq!(read.structured["cacheScope"], json!("private"));

    let meta_uri = resource_uri(&path, Some("meta"));
    let meta = server.read_resource_as(&meta_uri, Some(&token));
    assert!(!meta.is_error, "error: {}", meta.text);
    let meta_body: Value = serde_json::from_str(
        meta.structured["contents"][0]["text"]
            .as_str()
            .expect("meta text"),
    )
    .expect("meta JSON");
    assert!(
        meta_body["facets"]["meta"]["source"]
            .as_str()
            .is_some_and(|source| source.contains("config.fish"))
    );
    assert!(meta_body["facets"].get("value").is_none());
    assert!(meta_body["facets"]["meta"]["hash"].is_string());

    let root = server.read_resource_as("codex://node/", Some(&token));
    assert!(!root.is_error, "error: {}", root.text);
    let root_body: Value = serde_json::from_str(
        root.structured["contents"][0]["text"]
            .as_str()
            .expect("root text"),
    )
    .expect("root JSON");
    assert_eq!(root_body["fn"], json!(true));
    assert!(root_body["roots"].as_array().is_some_and(|roots| {
        roots
            .iter()
            .any(|value| value == &json!(fixture.fish_dir.display().to_string()))
    }));
    assert_eq!(root.structured["ttlMs"], json!(5000));

    let lines = audit::read_lines(&fixture.state_root).expect("audit lines");
    let reads: Vec<_> = lines
        .iter()
        .filter(|line| line.record.op == "resources/read")
        .collect();
    assert!(
        reads.iter().any(|line| {
            line.record.agent == "reader"
                && line.record.path.as_deref() == Some(path.as_str())
                && line.record.result == "ok"
                && line.record.code.is_none()
        }),
        "{reads:?}"
    );
    assert!(verify_chain(&fixture.state_root).expect("verify").ok);
}

#[test]
fn resource_read_enforces_grant_and_uri_errors() {
    let fixture = Fixture::new();
    let outside_token = fixture.install_agent("outside", &[&fixture.outside_dir]);
    let reader = fixture.install_agent("reader", &[&fixture.fish_dir]);
    let server = fixture.server();
    let path = fixture.cell_path("EDITOR");
    let uri = resource_uri(&path, None);

    let denied = server.read_resource_as(&uri, Some(&outside_token));
    assert!(denied.is_error);
    assert_eq!(code(&denied), "E_GRANT_DENIED");

    let unknown_agent = server.read_resource_as(&uri, Some("00"));
    assert!(unknown_agent.is_error);
    assert_eq!(code(&unknown_agent), "E_GRANT_DENIED");

    let missing_path = fixture.cell_path("DOES_NOT_EXIST");
    let missing = server.read_resource_as(&resource_uri(&missing_path, None), Some(&reader));
    assert!(missing.is_error);
    assert_eq!(code(&missing), "E_NOT_FOUND");

    let bad_scheme = server.read_resource_as("file:///tmp/config", Some(&reader));
    assert_eq!(code(&bad_scheme), "E_VALIDATION");
    let bad_percent = server.read_resource_as("codex://node/%ZZ", Some(&reader));
    assert_eq!(code(&bad_percent), "E_VALIDATION");
    let bad_facet = server.read_resource_as(&resource_uri(&path, Some("bogus")), Some(&reader));
    assert_eq!(code(&bad_facet), "E_VALIDATION");
    let non_utf8 = server.read_resource_as("codex://node/%FF%FE", Some(&reader));
    assert_eq!(code(&non_utf8), "E_VALIDATION");

    let lines = audit::read_lines(&fixture.state_root).expect("audit lines");
    assert!(
        lines.iter().any(|line| {
            line.record.op == "resources/read"
                && line.record.agent == "outside"
                && line.record.result == "error"
                && line.record.code.as_deref() == Some("E_GRANT_DENIED")
        }),
        "{lines:?}"
    );
    assert!(verify_chain(&fixture.state_root).expect("verify").ok);
}
