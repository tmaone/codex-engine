//! The `seed` source — the type-universe seed pack as files (ORD-192 / T196).
//!
//! The compiled seed (`codex_ground::seed::Seed::embedded()`: `seed/types.json`, embedded at
//! build time) presented read-only: `version` (its SHA-256), `built` (provenance date),
//! `refreshed` (null until the first refresh), `types.json` (the merged records by MIME) and
//! `rules.json` (the magic rules and the counts).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::ro::{RoTree, ro_volume};

/// The `seed` source: the embedded seed pack.
#[derive(Debug, Clone)]
pub struct SeedSource {
    tree: RoTree,
}

impl SeedSource {
    /// Build the seed view from the embedded seed.
    pub fn open() -> Self {
        let seed = codex_ground::seed::Seed::embedded();
        let mut tree = RoTree::new("seed");
        tree.file("version", format!("{}\n", seed.version()).into_bytes());
        tree.file("built", format!("{}\n", seed.built()).into_bytes());
        tree.file(
            "refreshed",
            format!(
                "{}\n",
                seed.refreshed().map_or("null".to_string(), str::to_string)
            )
            .into_bytes(),
        );
        let mut records: BTreeMap<String, &codex_ground::types::TypeRecord> = BTreeMap::new();
        for record in seed.records() {
            records.insert(record.mime.clone(), record);
        }
        let types = serde_json::to_vec_pretty(&records).unwrap_or_else(|_| b"{}".to_vec());
        tree.file("types.json", types);
        let rules: Value = json!({
            "magic_rules": seed.magic_rules(),
            "types": records.len(),
            "extensions": seed.extension_count(),
        });
        let rules = serde_json::to_vec_pretty(&rules).unwrap_or_else(|_| b"{}".to_vec());
        tree.file("rules.json", rules);
        Self { tree }
    }

    /// The source's name.
    pub fn name(&self) -> &str {
        self.tree.name()
    }
}

ro_volume!(SeedSource);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Volume;

    #[test]
    fn the_seed_pack_shows_its_version_types_and_rules() {
        let source = SeedSource::open();
        let mut names: Vec<String> = source
            .readdir("/")
            .expect("readdir")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["built", "refreshed", "rules.json", "types.json", "version"]
        );
        let version = source.read("/version", 0, 128).expect("version");
        assert_eq!(version.len(), 65, "a sha256 + newline");
        let types: Value =
            serde_json::from_slice(&source.read("/types.json", 0, 1 << 26).expect("types"))
                .expect("types json");
        assert!(types.as_object().is_some_and(|map| !map.is_empty()));
        let rules: Value =
            serde_json::from_slice(&source.read("/rules.json", 0, 1 << 22).expect("rules"))
                .expect("rules json");
        assert!(rules["types"].as_u64().unwrap_or(0) > 0);
        assert_eq!(
            String::from_utf8_lossy(&source.read("/refreshed", 0, 16).expect("refreshed")),
            "null\n"
        );
    }
}
