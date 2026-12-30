//! §25.1 Card JSON golden test: field names, `match` lowercase values, optional `more`.

use codex_index::{Card, MatchKind};

const GOLDEN: &str = r#"{
  "rank": 1,
  "match": "semantic",
  "cell_path": "shell.fish.config.paths",
  "tier": 2,
  "kind": "block",
  "value_preview": "[./local/bin, /opt/homebrew/bin]",
  "value_type": "List<Path>",
  "source": "~/.config/fish/config.fish:12",
  "hash": "5c1d0e8a7f0b1234",
  "desc": "PATH assignment (set -gx); 2 entries; effective after conf.d",
  "desc_origin": "generated",
  "ops": ["set", "append", "remove", "rollback"],
  "hint": "set shell.fish.config.paths += \"/opt/homebrew/bin\"",
  "stale": false,
  "epoch": 8412
}"#;

#[test]
fn card_golden_shape_round_trips_and_omits_more_when_none() {
    let card: Card = serde_json::from_str(GOLDEN).expect("golden card parses");
    assert_eq!(card.rank, 1);
    assert_eq!(card.match_kind, MatchKind::Semantic);
    assert_eq!(card.cell_path, "shell.fish.config.paths");
    assert_eq!(card.tier, 2);
    assert_eq!(card.kind, "block");
    assert_eq!(card.value_preview, "[./local/bin, /opt/homebrew/bin]");
    assert_eq!(card.value_type, "List<Path>");
    assert_eq!(card.source, "~/.config/fish/config.fish:12");
    assert_eq!(card.hash, "5c1d0e8a7f0b1234");
    assert_eq!(
        card.desc,
        "PATH assignment (set -gx); 2 entries; effective after conf.d"
    );
    assert_eq!(card.desc_origin, "generated");
    assert_eq!(card.ops, ["set", "append", "remove", "rollback"]);
    assert_eq!(
        card.hint,
        "set shell.fish.config.paths += \"/opt/homebrew/bin\""
    );
    assert!(!card.stale);
    assert_eq!(card.epoch, 8412);
    assert_eq!(card.more, None);

    let value = serde_json::to_value(&card).expect("serializes");
    assert_eq!(value["match"], "semantic");
    assert!(
        value.get("more").is_none(),
        "more must be omitted when None"
    );
    for field in [
        "rank",
        "match",
        "cell_path",
        "tier",
        "kind",
        "value_preview",
        "value_type",
        "source",
        "hash",
        "desc",
        "desc_origin",
        "ops",
        "hint",
        "stale",
        "epoch",
    ] {
        assert!(value.get(field).is_some(), "missing field {field}");
    }

    let text = serde_json::to_string(&card).expect("serializes to string");
    let round_tripped: Card = serde_json::from_str(&text).expect("round-trips");
    assert_eq!(round_tripped, card);
}

#[test]
fn more_is_present_when_a_file_is_collapsed() {
    let mut card: Card = serde_json::from_str(GOLDEN).expect("golden card parses");
    card.match_kind = MatchKind::Fuzzy;
    card.more = Some(4);
    let value = serde_json::to_value(&card).expect("serializes");
    assert_eq!(value["more"], 4);
    assert_eq!(value["match"], "fuzzy");
    let text = serde_json::to_string(&card).expect("serializes to string");
    assert!(text.contains("\"more\":4"));
    let round_tripped: Card = serde_json::from_str(&text).expect("round-trips");
    assert_eq!(round_tripped.more, Some(4));
}

#[test]
fn match_kind_wire_names_are_lowercase() {
    let cases = [
        (MatchKind::Fuzzy, "fuzzy"),
        (MatchKind::Lexical, "lexical"),
        (MatchKind::Semantic, "semantic"),
        (MatchKind::Hybrid, "hybrid"),
    ];
    for (kind, wire) in cases {
        assert_eq!(kind.as_str(), wire);
        let encoded = serde_json::to_string(&kind).expect("serializes");
        assert_eq!(encoded, format!("\"{wire}\""));
        let decoded: MatchKind = serde_json::from_str(&encoded).expect("deserializes");
        assert_eq!(decoded, kind);
    }
}
