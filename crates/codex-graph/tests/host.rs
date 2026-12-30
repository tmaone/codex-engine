//! Host integration: the graph of this machine (`Graph::host()`) — `env.PATH`, `fs.~`, `bin`,
//! absence and the epoch, against the real process, filesystem and `$PATH`.

use codex_graph::{Graph, KNOWN_DOMAINS, PROVIDED_DOMAINS};
use codex_proto::{CellKind, DataValue, ErrorCode, Facet};

#[test]
fn env_path_is_a_nonempty_list_on_the_host() {
    let graph = Graph::host();
    let cell = graph.resolve_str("env.PATH").expect("env.PATH");
    assert_eq!(cell.kind, Some(CellKind::Env));
    match &cell.value {
        DataValue::List(paths) => {
            assert!(!paths.is_empty(), "the test process has a PATH");
            assert!(
                paths.iter().all(|p| matches!(p, DataValue::Path(_))),
                "every entry is a Path"
            );
        }
        other => panic!("env.PATH should be List[Path], got {other:?}"),
    }
    assert_eq!(cell.type_label(), "List[Path]");
    assert_eq!(
        cell.facet_value(Facet::Source),
        Some(&DataValue::Str("daemon".into()))
    );
    assert_eq!(cell.facet_value(Facet::Epoch), Some(&DataValue::Int(0)));
    // $PWD and $SHELL come from the same snapshot when the test process has them.
    for name in ["PWD", "HOME"] {
        if std::env::var_os(name).is_some() {
            let cell = graph
                .resolve_str(&format!("env.{name}"))
                .unwrap_or_else(|e| panic!("env.{name}: {e}"));
            assert!(matches!(cell.value, DataValue::Str(_)), "{name}");
        }
    }
}

#[test]
fn fs_home_is_a_directory_named_by_home() {
    let graph = Graph::host();
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME is set"));
    let cell = graph.resolve_str("fs.~").expect("fs.~");
    assert_eq!(cell.kind, Some(CellKind::Directory));
    assert_eq!(cell.value, DataValue::Path(home));
    assert!(matches!(
        cell.facet_value(Facet::Size),
        Some(DataValue::Int(_))
    ));
    assert!(matches!(
        cell.facet_value(Facet::Mtime),
        Some(DataValue::Int(_))
    ));
    assert!(cell.facets.is_null(Facet::Hash));
}

#[test]
fn fs_children_of_home_are_sorted_cell_paths() {
    let graph = Graph::host();
    let path = codex_proto::parse_path("fs.~").expect("path");
    let children = graph.children(&path).expect("children");
    let names: Vec<String> = children.iter().map(|c| c.path.to_string()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "children are in byte-lexicographic order");
    for child in &children {
        assert!(child.kind.is_some());
        assert_eq!(child.facet_value(Facet::Epoch), Some(&DataValue::Int(0)));
    }
}

#[test]
fn fs_hash_of_a_host_file_is_16_hex_chars() {
    let graph = Graph::host();
    let path = codex_proto::parse_path("fs.\"/etc/hosts\"").expect("path");
    match graph.resolve(&path) {
        Ok(cell) => {
            assert_eq!(cell.kind, Some(CellKind::File));
            let facets = graph.facets(&path, &[Facet::Hash]).expect("facets");
            let hash = facets
                .value(Facet::Hash)
                .and_then(DataValue::as_str)
                .expect("hash on request");
            assert_eq!(hash.len(), 16);
            assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{hash}");
        }
        Err(err) => assert_eq!(err.code(), ErrorCode::NotFound),
    }
}

#[test]
fn bin_finds_sh_on_the_host_path() {
    let graph = Graph::host();
    let cell = graph.resolve_str("bin.sh").expect("bin.sh");
    assert_eq!(cell.kind, Some(CellKind::Binary));
    assert!(matches!(cell.value, DataValue::Path(_)));
    let children = graph
        .children(&codex_proto::parse_path("bin").expect("path"))
        .expect("children");
    assert!(!children.is_empty(), "the host PATH has commands");
    assert!(children.iter().all(|c| c.kind == Some(CellKind::Binary)));
    assert!(
        children
            .windows(2)
            .all(|w| w[0].path.to_string() <= w[1].path.to_string())
    );
}

#[test]
fn the_other_registered_domains_are_absent_and_the_unknown_one_is_an_error() {
    let graph = Graph::host();
    for domain in KNOWN_DOMAINS {
        if PROVIDED_DOMAINS.contains(&domain) {
            continue;
        }
        let cell = graph.resolve_str(domain).expect("absent domain exists");
        assert_eq!(cell.kind, None, "{domain}");
        assert_eq!(cell.value, DataValue::Null, "{domain}");
        assert_eq!(
            cell.facet_value(Facet::Status),
            Some(&DataValue::Str("absent".into())),
            "{domain}"
        );
        assert_eq!(
            cell.facet_value(Facet::ManagedBy),
            Some(&DataValue::Str("none".into())),
            "{domain}"
        );
    }
    assert_eq!(
        graph.resolve_str("widget").expect_err("unknown").code(),
        ErrorCode::UnknownDomain
    );
}

#[test]
fn epoch_advances_across_resolutions() {
    let mut graph = Graph::host();
    assert_eq!(
        graph
            .resolve_str("env.PATH")
            .expect("env")
            .facet_value(Facet::Epoch),
        Some(&DataValue::Int(0))
    );
    graph.bump();
    graph.bump();
    assert_eq!(
        graph
            .resolve_str("env.PATH")
            .expect("env")
            .facet_value(Facet::Epoch),
        Some(&DataValue::Int(2))
    );
    assert_eq!(graph.epoch().get(), 2);
}
