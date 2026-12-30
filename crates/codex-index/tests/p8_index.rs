//! T124 P8 index/card test: planted secrets (assembled at runtime) never enter the index, the
//! dictionary or the cards. Covers a whole-secret value node, a secret key name (searchable key,
//! unsearchable value), an embedded secret scrubbed to `<REDACTED:secret>`, stored-document
//! inspection, every indexed field (tokenised per field, including the raw exact-path field), the
//! denylisted `.netrc`, and a denylisted `.docker/config.json` parsed by `ConfigFileSource`.

use std::fs;
use std::path::PathBuf;

use codex_index::{
    ConfigFileSource, IndexLayout, IndexNode, IndexNode as Node, NodeSource, PathDictionary,
    SECRET_PREVIEW, build_index, card_for_path, hash_bytes, lexical_search,
};
use codex_redact::SecretScrubber;
use tantivy::collector::TopDocs;
use tantivy::query::{AllQuery, TermQuery};
use tantivy::schema::{FieldType, IndexRecordOption, Term};
use tantivy::{Document, Index, TantivyDocument};

fn runtime_secret() -> String {
    // Built at runtime from parts: no literal secret-shaped string in the repository.
    format!("{}-{}", "sk", "Q7".repeat(16))
}

fn temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "codex-index-p8-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    dir
}

fn node(cell_path: &str, preview: String, value_text: String, secret: bool) -> IndexNode {
    Node::generated(
        cell_path.to_string(),
        2,
        "key",
        preview,
        "Str".to_string(),
        format!("{cell_path}:1:1"),
        hash_bytes(value_text.as_bytes()),
        format!(
            "config key {}; Str",
            cell_path.rsplit('.').next().unwrap_or("key")
        ),
        vec!["set".to_string(), "rollback".to_string()],
        secret,
        value_text,
    )
}

#[test]
fn p8_secret_never_enters_index_dictionary_or_cards() {
    let secret = runtime_secret();
    let scrubber = SecretScrubber::new();
    let dir = temp_dir("programmatic");
    let layout = IndexLayout::at_cache_root(dir.join("cache"));

    let secret_node = node(
        "config.\"corpus/secrets.toml\".service",
        SECRET_PREVIEW.to_string(),
        String::new(),
        true,
    );
    assert!(secret_node.secret);
    assert_eq!(secret_node.value_preview, "••••••");
    assert!(secret_node.value_text.is_empty());

    let key_node = node(
        "config.\"corpus/secrets.toml\".DATABASE_KEY",
        SECRET_PREVIEW.to_string(),
        String::new(),
        true,
    );
    let embedded_raw = format!("prefix {secret} suffix");
    let embedded_node = node(
        "config.\"corpus/secrets.toml\".note",
        embedded_raw.clone(),
        embedded_raw.clone(),
        false,
    );
    let ordinary = node(
        "config.\"corpus/secrets.toml\".ordinary",
        "ordinary value".to_string(),
        "ordinary value".to_string(),
        false,
    );
    let nodes = vec![secret_node, key_node, embedded_node, ordinary];
    build_index(&layout, &nodes).expect("build index");

    // The dictionary contains paths only and never the secret.
    let dict = PathDictionary::read(&layout.dict_path()).expect("dict");
    assert_eq!(dict.len(), nodes.len());
    for path in dict.as_slice() {
        assert!(!path.contains(&secret), "secret in dictionary path {path}");
    }

    // Every stored document is free of the secret (raw and JSON-escaped form).
    let index = Index::open_in_dir(layout.tantivy_dir()).expect("open index");
    let schema = index.schema();
    let reader = index.reader().expect("reader");
    let searcher = reader.searcher();
    let all = searcher
        .search(&AllQuery, &TopDocs::with_limit(100).order_by_score())
        .expect("all docs");
    assert_eq!(all.len(), nodes.len());
    for (_score, address) in all {
        let document: TantivyDocument = searcher.doc(address).expect("stored doc");
        let json = document.to_json(&schema);
        assert!(!json.contains(&secret), "secret in stored doc: {json}");
        assert!(!json.contains(&json_escaped(&secret)));
    }

    // Search the secret in EVERY indexed field (tokenised with that field's own tokenizer):
    // zero hits. This includes the raw exact-path field and the tokenised text fields.
    for (field, entry) in schema.fields() {
        let FieldType::Str(options) = entry.field_type() else {
            continue;
        };
        let Some(indexing) = options.get_indexing_options() else {
            continue;
        };
        if !entry.is_indexed() {
            continue;
        }
        let text = secret.clone();
        let mut stream = {
            let mut analyzer = index
                .tokenizers()
                .get(indexing.tokenizer())
                .expect("registered tokenizer")
                .clone();
            let mut tokens = Vec::new();
            let mut token_stream = analyzer.token_stream(&text);
            while token_stream.advance() {
                tokens.push(token_stream.token().text.clone());
            }
            tokens
        };
        for token in stream.drain(..) {
            let term = Term::from_field_text(field, &token);
            let query = TermQuery::new(term, IndexRecordOption::Basic);
            let hits = searcher
                .search(&query, &TopDocs::with_limit(1).order_by_score())
                .expect("field secret search");
            assert!(
                hits.is_empty(),
                "secret token {token:?} matched field {}",
                entry.name()
            );
        }
    }

    // The @secret key's key name is searchable; its value is not.
    let key_hits = lexical_search(&layout, "DATABASE_KEY", 10).expect("key search");
    assert!(
        key_hits
            .iter()
            .any(|card| card.cell_path.ends_with(".DATABASE_KEY")),
        "secret key name must be searchable: {key_hits:?}"
    );
    assert_eq!(key_hits[0].value_preview, "••••••");
    let value_hits = lexical_search(&layout, &secret, 10).expect("secret search");
    assert!(value_hits.is_empty(), "secret value must not be searchable");

    // The embedded secret was scrubbed before indexing: no secret substring hit, a hit for the
    // scrubbed `<REDACTED:secret>` token.
    let embedded_hits = lexical_search(&layout, "REDACTED", 10).expect("redacted search");
    assert!(
        embedded_hits
            .iter()
            .any(|card| card.cell_path.ends_with(".note")),
        "scrubbed token must be searchable: {embedded_hits:?}"
    );
    assert!(
        embedded_hits
            .iter()
            .all(|card| !card.value_preview.contains(&secret)),
        "card preview leaked secret"
    );
    assert!(
        embedded_hits
            .iter()
            .find(|card| card.cell_path.ends_with(".note"))
            .is_some_and(|card| card.value_preview.contains("<REDACTED:secret>"))
    );
    let embedded_secret_hits =
        lexical_search(&layout, &secret, 10).expect("embedded secret search");
    assert!(embedded_secret_hits.is_empty());

    // card_for_path keeps the mask and never exposes the secret.
    let secret_card = card_for_path(&layout, "config.\"corpus/secrets.toml\".service")
        .expect("card_for_path")
        .expect("secret card");
    assert_eq!(secret_card.value_preview, "••••••");
    let key_card = card_for_path(&layout, "config.\"corpus/secrets.toml\".DATABASE_KEY")
        .expect("card_for_path key")
        .expect("key card");
    assert_eq!(key_card.value_preview, "••••••");
    let card_json = serde_json::to_string(&secret_card).expect("card json");
    assert!(!card_json.contains(&secret));
    let _ = scrubber;
}

#[test]
fn p8_denylisted_paths_and_config_source_secret_nodes() {
    let secret = runtime_secret();
    let scrubber = SecretScrubber::new();
    assert!(
        scrubber
            .is_secret_path(std::path::Path::new("/tmp/.netrc"))
            .is_some(),
        ".netrc must be denylisted"
    );
    let dir = temp_dir("denylist");
    let netrc = dir.join(".netrc");
    fs::write(
        &netrc,
        format!("machine api.example.test\nlogin fixture\npassword {secret}\n"),
    )
    .expect("write .netrc");
    let docker = dir.join(".docker");
    fs::create_dir_all(&docker).expect("docker dir");
    let docker_config = docker.join("config.json");
    fs::write(&docker_config, format!("{{\"auth\": \"{secret}\"}}\n"))
        .expect("write docker config");

    let source = ConfigFileSource::new(vec![netrc.clone(), docker_config.clone()]);
    assert!(source.diagnostics().is_empty());
    let nodes = source.nodes();
    assert_eq!(
        nodes.len(),
        1,
        "netrc is skipped; docker config yields one node"
    );
    let node = &nodes[0];
    assert!(
        node.secret,
        "denylisted .docker/config.json node must be secret"
    );
    assert_eq!(node.value_preview, "••••••");
    assert!(node.value_text.is_empty());
    let node_json = serde_json::to_string(&nodes).expect("nodes json");
    assert!(!node_json.contains(&secret));

    let layout = IndexLayout::at_cache_root(dir.join("cache"));
    build_index(&layout, &nodes).expect("build index");
    let hits = lexical_search(&layout, &secret, 10).expect("secret search");
    assert!(hits.is_empty());
    let dict = PathDictionary::read(&layout.dict_path()).expect("dict");
    assert!(dict.as_slice().iter().all(|path| !path.contains(&secret)));
    let json = codex_index::lexical_search(&layout, "auth", 10).expect("auth key search");
    assert!(
        json.iter()
            .any(|card| card.cell_path.ends_with("config.json\".auth")),
        "denylisted key name remains searchable: {json:?}"
    );
    assert!(json.iter().all(|card| card.value_preview == "••••••"));
}

fn json_escaped(text: &str) -> String {
    serde_json::to_string(text)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}
