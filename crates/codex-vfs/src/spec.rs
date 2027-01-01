//! [`MountSpec`] — a mount declared as data (2-R100 §13.1–§13.2; ORD-192 / T196).
//!
//! A mount is no longer only a command line: `{source, alias, prefix, read_only, grant,
//! mountpoint?, audit_tag}` is the record the CLI builds, `codex-mountd` opens the volume from
//! and `<state>/mountd/specs.json` keeps. It round-trips through JSON (the graph/config form) —
//! the same object is what a `mounts.<alias>` graph cell would hold.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Every source a mount can name, in the order they are listed.
pub const SOURCES: [&str; 7] = [
    "share", "home", "graph", "sessions", "seed", "models", "claims",
];

/// The sources that are read-only by construction (the `graph` source is read-only unless its
/// spec says otherwise: the gate-written path is opt-in).
pub const READ_ONLY_SOURCES: [&str; 4] = ["sessions", "seed", "models", "claims"];

/// One declared mount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountSpec {
    /// The source: `share`, `home`, `graph`, `sessions`, `seed`, `models`, `claims`.
    pub source: String,
    /// The mount's name (the volume name; the peer alias for `share`/`home`).
    #[serde(default)]
    pub alias: String,
    /// The subpath of the source (a share prefix, a graph domain).
    #[serde(default)]
    pub prefix: String,
    /// Mount read-only (`--ro`).
    #[serde(default)]
    pub read_only: bool,
    /// The grant the volume acts under (`read`, `codex-set` for a writable graph mount).
    #[serde(default)]
    pub grant: String,
    /// The mountpoint, when the spec names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mountpoint: Option<String>,
    /// The audit tag recorded on every write the mount performs (the history agent).
    #[serde(default)]
    pub audit_tag: String,
}

impl MountSpec {
    /// A spec for `source` with its default grant and audit tag. A new spec is read-only unless
    /// [`MountSpec::writable`] is called (the `graph` source's `--rw`).
    pub fn new(source: &str, alias: &str) -> Self {
        Self {
            source: source.to_string(),
            alias: alias.to_string(),
            prefix: String::new(),
            read_only: true,
            grant: "read".to_string(),
            mountpoint: None,
            audit_tag: format!("mount:{source}"),
        }
    }

    /// The gate-written path of the `graph` source: `--rw`.
    pub fn writable(mut self) -> Self {
        self.read_only = false;
        self.grant = "codex-set".to_string();
        self
    }

    /// Whether the source can be writable at all (a read-only source never is).
    pub fn writable_source(&self) -> bool {
        self.source == "graph" || self.source == "share" || self.source == "home"
    }

    /// The spec's identity in the spec book: source, alias and prefix.
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.source, self.alias, self.prefix)
    }

    /// Check the spec: a known source, an alias without a slash, a read-only source not marked
    /// writable.
    pub fn validate(&self) -> Result<(), String> {
        if !SOURCES.contains(&self.source.as_str()) {
            return Err(format!(
                "unknown mount source `{}` (sources: {})",
                self.source,
                SOURCES.join(", ")
            ));
        }
        if self.alias.is_empty() {
            return Err(format!("the `{}` mount needs an alias", self.source));
        }
        if self.alias.contains('/') {
            return Err(format!(
                "the mount alias `{}` must not contain a slash",
                self.alias
            ));
        }
        if !self.read_only && !self.writable_source() {
            return Err(format!(
                "the `{}` source is read-only and cannot be opened writable",
                self.source
            ));
        }
        Ok(())
    }

    /// The mount's `fsname`: `codex:<source>` (2-R100 §13.5 — the volume name carries the
    /// source).
    pub fn fsname(&self) -> String {
        format!("codex:{}", self.source)
    }

    /// The mount's `volname`: `codex <source>`.
    pub fn volname(&self) -> String {
        format!("codex {}", self.source)
    }

    /// The JSON form (sorted keys, the round-trip record).
    pub fn to_json(&self) -> Value {
        let mut object = serde_json::Map::new();
        object.insert("alias".to_string(), json!(self.alias));
        object.insert("audit_tag".to_string(), json!(self.audit_tag));
        object.insert("grant".to_string(), json!(self.grant));
        object.insert(
            "mountpoint".to_string(),
            self.mountpoint
                .as_ref()
                .map_or(Value::Null, |mountpoint| json!(mountpoint)),
        );
        object.insert("prefix".to_string(), json!(self.prefix));
        object.insert("read_only".to_string(), json!(self.read_only));
        object.insert("source".to_string(), json!(self.source));
        Value::Object(object)
    }

    /// Read a spec back from its JSON form.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let spec: Self = serde_json::from_value(value.clone())
            .map_err(|error| format!("bad mount spec: {error}"))?;
        spec.validate()?;
        Ok(spec)
    }
}

/// The spec book: `<state>/mountd/specs.json`.
pub fn specs_path(state_dir: &Path) -> PathBuf {
    state_dir.join("mountd").join("specs.json")
}

/// The declared specs of a state directory (an absent or unreadable file is an empty book).
pub fn load_specs(state_dir: &Path) -> Vec<MountSpec> {
    let Ok(text) = std::fs::read_to_string(specs_path(state_dir)) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    value["specs"]
        .as_array()
        .map(|specs| {
            specs
                .iter()
                .filter_map(|spec| MountSpec::from_json(spec).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Save one spec into the book (replaced by key), sorted by key; returns the book.
pub fn save_spec(state_dir: &Path, spec: &MountSpec) -> Result<Vec<MountSpec>, String> {
    spec.validate()?;
    let mut specs = load_specs(state_dir);
    specs.retain(|existing| existing.key() != spec.key());
    specs.push(spec.clone());
    specs.sort_by_key(|a| a.key());
    let path = specs_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let json: Vec<Value> = specs.iter().map(MountSpec::to_json).collect();
    let text = serde_json::to_string_pretty(&json!({ "specs": json }))
        .map_err(|error| error.to_string())?;
    std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(specs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_round_trips_through_json_and_names_its_source() {
        let mut spec = MountSpec::new("graph", "graph");
        spec.prefix = "env".to_string();
        spec.mountpoint = Some("/mnt/graph".to_string());
        assert!(spec.read_only, "graph is read-only by default");
        assert_eq!(spec.fsname(), "codex:graph");
        assert_eq!(spec.volname(), "codex graph");
        let json = spec.to_json();
        assert_eq!(json["source"], "graph");
        assert_eq!(json["prefix"], "env");
        assert_eq!(json["grant"], "read");
        assert_eq!(json["audit_tag"], "mount:graph");
        let back = MountSpec::from_json(&json).expect("round trip");
        assert_eq!(back, spec);
        let writable = MountSpec::new("graph", "graph").writable();
        assert!(!writable.read_only);
        assert_eq!(writable.grant, "codex-set");
        // serde round-trips the same object
        let text = serde_json::to_string(&writable).expect("serde");
        let parsed: MountSpec = serde_json::from_str(&text).expect("serde back");
        assert_eq!(parsed, writable);
    }

    #[test]
    fn a_spec_refuses_an_unknown_source_and_a_writable_read_only_source() {
        let mut spec = MountSpec::new("graph", "graph");
        spec.source = "nope".to_string();
        assert!(spec.validate().is_err());
        let mut sessions = MountSpec::new("sessions", "sessions");
        sessions.read_only = false;
        assert!(sessions.validate().is_err());
        let mut bad_alias = MountSpec::new("seed", "a/b");
        bad_alias.alias = "a/b".to_string();
        assert!(bad_alias.validate().is_err());
        assert!(MountSpec::new("claims", "claims").validate().is_ok());
    }

    #[test]
    fn the_spec_book_replaces_by_key() {
        let temp = tempfile::tempdir().expect("tempdir");
        let state = temp.path().join("state");
        let mut seed = MountSpec::new("seed", "seed");
        seed.mountpoint = Some("/mnt/seed".to_string());
        save_spec(&state, &seed).expect("save");
        let graph = MountSpec::new("graph", "graph");
        save_spec(&state, &graph).expect("save");
        assert_eq!(load_specs(&state).len(), 2);
        let mut again = seed.clone();
        again.mountpoint = Some("/mnt/seed2".to_string());
        save_spec(&state, &again).expect("save");
        let specs = load_specs(&state);
        assert_eq!(specs.len(), 2);
        assert_eq!(
            specs
                .iter()
                .find(|spec| spec.source == "seed")
                .expect("seed")
                .mountpoint
                .as_deref(),
            Some("/mnt/seed2")
        );
        assert!(specs_path(&state).ends_with("mountd/specs.json"));
    }
}
