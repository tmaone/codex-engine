//! `DataValue` — the serialisable half of the §7.1 `Value` split (C87-21).
//!
//! §7.1 separates pure `DataValue` (serde-serialisable: `Null, Bool, Int, Float, Str, Bytes,
//! Path, List, Map, Table, Ref, Error`, plus `Size { bytes, base }` with SI/IEC bases,
//! `Duration(i128 ns)`, `Percent(f64)`, `Date(TimeWindow)`, `Regex { pattern, flags }`,
//! `Range { lo, hi, inclusive }`) from the runtime `EvalValue`, which adds `Opaque`, `Routine`,
//! `Stream`, `Closure`. M0 has no evaluator (M0-DoR §2), so this crate carries `DataValue` only;
//! `EvalValue` lands with `codex-lang` (M1.5).
//!
//! ## JSON mapping
//!
//! The wire form is JSON-natural where that is unambiguous and tagged where it is not, so a
//! round trip is lossless and a reader sees `"PATH"` for a `Str`, `["a", "b"]` for a `List` and
//! an object for a `Map`. Tagged forms are single-key objects whose key begins with `$`:
//! `$bytes`, `$path`, `$path_bytes` (non-UTF-8, Unix), `$ref`, `$error`, `$size`, `$duration`
//! (decimal nanoseconds as a string, `i128`), `$percent`, `$date`, `$regex`, `$range`, `$table`,
//! `$float` (non-finite `"NaN"`/`"inf"`/`"-inf"`) and `$map` (a one-entry map whose key starts
//! with `$`, escaped so it cannot be read as a tag). `Int` and `Float` are told apart by the JSON
//! number itself (`1` is `Int`, `1.0` is `Float`).

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::de::{self, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use crate::error::ErrorPayload;
use crate::path::CellPath;

/// A string-keyed map that preserves insertion order, as written in the file (§7.1).
///
/// Re-inserting an existing key replaces its value and keeps the key's original position (the
/// `IndexMap` behaviour the §7.1 sketch names). Iteration is insertion order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Map {
    entries: Vec<(String, DataValue)>,
}

impl Map {
    /// An empty map.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// An empty map with room for `capacity` entries.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Insert a key and value. An existing key keeps its position; its old value is returned.
    pub fn insert(&mut self, key: impl Into<String>, value: DataValue) -> Option<DataValue> {
        let key = key.into();
        if let Some((_, slot)) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            return Some(std::mem::replace(slot, value));
        }
        self.entries.push((key, value));
        None
    }

    /// Look a key up.
    pub fn get(&self, key: &str) -> Option<&DataValue> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Whether a key is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    /// Remove a key, returning its value. Later entries keep their order.
    pub fn remove(&mut self, key: &str) -> Option<DataValue> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(index).1)
    }

    /// Iterate `(key, value)` in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &DataValue)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Iterate keys in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    /// The raw entries in insertion order.
    pub fn entries(&self) -> &[(String, DataValue)] {
        &self.entries
    }

    /// Iterate values in insertion order.
    pub fn values(&self) -> impl Iterator<Item = &DataValue> {
        self.entries.iter().map(|(_, v)| v)
    }
}

impl FromIterator<(String, DataValue)> for Map {
    fn from_iter<I: IntoIterator<Item = (String, DataValue)>>(iter: I) -> Self {
        let mut map = Map::new();
        for (k, v) in iter {
            map.insert(k, v);
        }
        map
    }
}

impl Extend<(String, DataValue)> for Map {
    fn extend<I: IntoIterator<Item = (String, DataValue)>>(&mut self, iter: I) {
        for (k, v) in iter {
            self.insert(k, v);
        }
    }
}

impl IntoIterator for Map {
    type Item = (String, DataValue);
    type IntoIter = std::vec::IntoIter<(String, DataValue)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl Serialize for Map {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_map(Some(self.entries.len()))?;
        for (k, v) in &self.entries {
            out.serialize_entry(k, v)?;
        }
        out.end()
    }
}

impl<'de> Deserialize<'de> for Map {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let object = serde_json::Map::<String, serde_json::Value>::deserialize(deserializer)?;
        let mut map = Map::with_capacity(object.len());
        for (k, v) in object {
            map.insert(k, DataValue::from_json(v).map_err(de::Error::custom)?);
        }
        Ok(map)
    }
}

/// A typed column of a [`Table`]: the name and the declared or inferred type string
/// (`Int`, `Path`, `Str`, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// Column name.
    pub name: String,
    /// Type label as the schema spells it (`"Int"`, `"Path"`, …).
    #[serde(rename = "type")]
    pub ty: String,
}

impl Column {
    /// Build a column.
    pub fn new(name: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: ty.into(),
        }
    }
}

/// A table: typed columns plus rows (§7.1 "leaf extension" of T2 — a listing has a schema
/// `(name, kind, size, mtime, mode)`, a `ps` listing another).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Table {
    /// The schema, in column order.
    pub columns: Vec<Column>,
    /// Rows; each row holds one value per column, in column order.
    pub rows: Vec<Vec<DataValue>>,
}

impl Table {
    /// An empty table with the given columns.
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            columns,
            rows: Vec::new(),
        }
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the table has no rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// A one-string schema summary as `@type` spells it: `Table[name,kind,size]`.
    pub fn type_label(&self) -> String {
        let names: Vec<&str> = self.columns.iter().map(|c| c.name.as_str()).collect();
        format!("Table[{}]", names.join(","))
    }
}

/// The base of a [`Size`]: decimal (SI, 1000) or binary (IEC, 1024) (§7.1 C87-21, §7.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeBase {
    /// Decimal multiples: kh, M, G = 1000^n.
    Si,
    /// Binary multiples: KiB, MiB, GiB = 1024^n.
    Iec,
}

impl SizeBase {
    /// The lowercase name used in JSON (`si`, `iec`).
    pub const fn as_str(self) -> &'static str {
        match self {
            SizeBase::Si => "si",
            SizeBase::Iec => "iec",
        }
    }
}

/// A byte count with its unit base (`512kb`, `2MiB`, `1.5GB`; §7.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Size {
    /// The number of bytes.
    pub bytes: u64,
    /// Whether the unit suffixes are decimal or binary.
    pub base: SizeBase,
}

/// A duration in nanoseconds (§7.1: `Duration(i128 ns)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration(pub i128);

impl Duration {
    /// Nanoseconds.
    pub const fn nanos(self) -> i128 {
        self.0
    }
}

/// A percentage (`40%`, §7.11). Stored as the numeric percent (40.0 for `40%`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Percent(pub f64);

/// A time window (`Date(TimeWindow)` in §7.1). Bounds are Unix epoch milliseconds, inclusive on
/// both ends; M0 has no date value producer, so this is the minimal shape the variant needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeWindow {
    /// Start of the window, Unix epoch milliseconds (inclusive).
    pub start_ms: i64,
    /// End of the window, Unix epoch milliseconds (inclusive).
    pub end_ms: i64,
}

/// A regex value: the pattern text and its flags (`/pattern/flags`, §7.11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regex {
    /// The pattern as written (without the delimiters).
    pub pattern: String,
    /// The flag letters as written.
    pub flags: String,
}

/// A range: bounds and whether the upper bound is included (`1..10`, §7.11). `lo..hi` is
/// half-open by default (§7.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    /// Lower bound.
    pub lo: Box<DataValue>,
    /// Upper bound.
    pub hi: Box<DataValue>,
    /// Whether `hi` is included.
    pub inclusive: bool,
}

/// A value that can cross a process boundary (§7.1 `Value` ≡ `DataValue`).
#[derive(Debug, Clone, PartialEq)]
pub enum DataValue {
    /// Absent value (the null of a null-with-reason facet, R10).
    Null,
    /// Boolean.
    Bool(bool),
    /// 64-bit signed integer.
    Int(i64),
    /// 64-bit float.
    Float(f64),
    /// UTF-8 text.
    Str(String),
    /// Raw bytes (`Bytes(Arc<[u8]>)`, §7.1).
    Bytes(Arc<[u8]>),
    /// A filesystem path.
    Path(PathBuf),
    /// An ordered list.
    List(Vec<DataValue>),
    /// An insertion-ordered map.
    Map(Map),
    /// A typed-column table.
    Table(Table),
    /// An alias to another cell (a symlink, an env indirection; §7.1).
    Ref(CellPath),
    /// A per-node error, so reading a tree never fails whole (§7.1).
    Error(ErrorPayload),
    /// A dimensioned byte size (§7.11).
    Size(Size),
    /// A duration in nanoseconds (§7.11).
    Duration(Duration),
    /// A percentage (§7.11).
    Percent(Percent),
    /// A date / time window (§7.11).
    Date(TimeWindow),
    /// A regex value (§7.11).
    Regex(Regex),
    /// A range value (§7.11).
    Range(Range),
}

impl DataValue {
    /// Whether this is `Null`.
    pub fn is_null(&self) -> bool {
        matches!(self, DataValue::Null)
    }

    /// The string inside a `Str`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            DataValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// The integer inside an `Int`.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            DataValue::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// The boolean inside a `Bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            DataValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The variant name as `@type` spells a scalar (`Null`, `Int`, `Str`, …).
    pub fn type_name(&self) -> &'static str {
        match self {
            DataValue::Null => "Null",
            DataValue::Bool(_) => "Bool",
            DataValue::Int(_) => "Int",
            DataValue::Float(_) => "Float",
            DataValue::Str(_) => "Str",
            DataValue::Bytes(_) => "Bytes",
            DataValue::Path(_) => "Path",
            DataValue::List(_) => "List",
            DataValue::Map(_) => "Map",
            DataValue::Table(_) => "Table",
            DataValue::Ref(_) => "Ref",
            DataValue::Error(_) => "Error",
            DataValue::Size(_) => "Size",
            DataValue::Duration(_) => "Duration",
            DataValue::Percent(_) => "Percent",
            DataValue::Date(_) => "Date",
            DataValue::Regex(_) => "Regex",
            DataValue::Range(_) => "Range",
        }
    }

    /// Convert to the tagged `serde_json::Value` form documented on the module.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::{Map as JMap, Value as J};
        match self {
            DataValue::Null => J::Null,
            DataValue::Bool(b) => J::Bool(*b),
            DataValue::Int(i) => J::from(*i),
            DataValue::Float(f) => {
                if f.is_finite() {
                    serde_json::Number::from_f64(*f).map_or(J::Null, J::Number)
                } else {
                    let label = if f.is_nan() {
                        "NaN"
                    } else if *f > 0.0 {
                        "inf"
                    } else {
                        "-inf"
                    };
                    tagged("$float", J::String(label.to_string()))
                }
            }
            DataValue::Str(s) => J::String(s.clone()),
            DataValue::Bytes(b) => {
                let bytes: &[u8] = b.as_ref();
                tagged("$bytes", byte_array(bytes))
            }
            DataValue::Path(p) => path_to_json(p),
            DataValue::List(items) => J::Array(items.iter().map(DataValue::to_json).collect()),
            DataValue::Map(map) => {
                // A one-entry map whose key looks like a tag is escaped as `$map`.
                if map.len() == 1
                    && let Some((key, value)) = map.entries().first()
                    && key.starts_with('$')
                {
                    let mut inner = JMap::new();
                    inner.insert(key.clone(), value.to_json());
                    return tagged("$map", J::Object(inner));
                }
                let mut out = JMap::new();
                for (k, v) in map.entries() {
                    out.insert(k.clone(), v.to_json());
                }
                J::Object(out)
            }
            DataValue::Table(table) => match serde_json::to_value(table) {
                Ok(v) => tagged("$table", v),
                Err(_) => tagged("$table", J::Null),
            },
            DataValue::Ref(path) => tagged("$ref", J::String(path.to_string())),
            DataValue::Error(payload) => match serde_json::to_value(payload) {
                Ok(v) => tagged("$error", v),
                Err(_) => tagged("$error", J::Null),
            },
            DataValue::Size(size) => match serde_json::to_value(size) {
                Ok(v) => tagged("$size", v),
                Err(_) => tagged("$size", J::Null),
            },
            DataValue::Duration(d) => tagged("$duration", J::String(d.nanos().to_string())),
            DataValue::Percent(p) => match serde_json::Number::from_f64(p.0) {
                Some(n) => tagged("$percent", J::Number(n)),
                None => {
                    let label = if p.0.is_nan() {
                        "NaN"
                    } else if p.0 > 0.0 {
                        "inf"
                    } else {
                        "-inf"
                    };
                    tagged("$percent", J::String(label.to_string()))
                }
            },
            DataValue::Date(w) => match serde_json::to_value(w) {
                Ok(v) => tagged("$date", v),
                Err(_) => tagged("$date", J::Null),
            },
            DataValue::Regex(r) => match serde_json::to_value(r) {
                Ok(v) => tagged("$regex", v),
                Err(_) => tagged("$regex", J::Null),
            },
            DataValue::Range(range) => {
                let mut inner = JMap::new();
                inner.insert("lo".to_string(), range.lo.to_json());
                inner.insert("hi".to_string(), range.hi.to_json());
                inner.insert("inclusive".to_string(), J::Bool(range.inclusive));
                tagged("$range", J::Object(inner))
            }
        }
    }

    /// Read the tagged `serde_json::Value` form back. A plain object is a `Map` (insertion order
    /// preserved); a single-entry object keyed by a `$`-tag is the tagged variant.
    pub fn from_json(value: serde_json::Value) -> Result<DataValue, String> {
        use serde_json::Value as J;
        match value {
            J::Null => Ok(DataValue::Null),
            J::Bool(b) => Ok(DataValue::Bool(b)),
            J::Number(n) => match n.as_i64() {
                Some(i) => Ok(DataValue::Int(i)),
                None => n
                    .as_f64()
                    .map(DataValue::Float)
                    .ok_or_else(|| "number out of range for Int and Float".to_string()),
            },
            J::String(s) => Ok(DataValue::Str(s)),
            J::Array(items) => {
                let mut list = Vec::with_capacity(items.len());
                for item in items {
                    list.push(DataValue::from_json(item)?);
                }
                Ok(DataValue::List(list))
            }
            J::Object(object) => {
                if object.len() == 1
                    && let Some((tag, payload)) = object.iter().next()
                    && tag.starts_with('$')
                {
                    return tag_from_json(tag, payload.clone());
                }
                let mut map = Map::with_capacity(object.len());
                for (k, v) in object {
                    map.insert(k, DataValue::from_json(v)?);
                }
                Ok(DataValue::Map(map))
            }
        }
    }
}

fn tagged(tag: &str, payload: serde_json::Value) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert(tag.to_string(), payload);
    serde_json::Value::Object(map)
}

fn byte_array(bytes: &[u8]) -> serde_json::Value {
    serde_json::Value::Array(bytes.iter().map(|b| serde_json::Value::from(*b)).collect())
}

fn path_to_json(path: &std::path::Path) -> serde_json::Value {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        match std::str::from_utf8(bytes) {
            Ok(s) => tagged("$path", serde_json::Value::String(s.to_string())),
            Err(_) => tagged("$path_bytes", byte_array(bytes)),
        }
    }
    #[cfg(not(unix))]
    {
        tagged(
            "$path",
            serde_json::Value::String(path.to_string_lossy().into_owned()),
        )
    }
}

fn decode_bytes(payload: &serde_json::Value) -> Result<Vec<u8>, String> {
    let items = payload
        .as_array()
        .ok_or_else(|| "expected an array of byte values".to_string())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let n = item
            .as_u64()
            .ok_or_else(|| "byte value is not a number".to_string())?;
        if n > 255 {
            return Err(format!("byte value {n} out of range"));
        }
        out.push(n as u8);
    }
    Ok(out)
}

fn tag_from_json(tag: &str, payload: serde_json::Value) -> Result<DataValue, String> {
    use serde_json::Value as J;
    match tag {
        "$float" => match payload.as_str() {
            Some("NaN") => Ok(DataValue::Float(f64::NAN)),
            Some("inf") => Ok(DataValue::Float(f64::INFINITY)),
            Some("-inf") => Ok(DataValue::Float(f64::NEG_INFINITY)),
            Some(other) => Err(format!("unknown $float label `{other}`")),
            None => Err("$float expects a string label".to_string()),
        },
        "$bytes" => Ok(DataValue::Bytes(Arc::from(decode_bytes(&payload)?))),
        "$path" => match payload {
            J::String(s) => Ok(DataValue::Path(PathBuf::from(s))),
            _ => Err("$path expects a string".to_string()),
        },
        "$path_bytes" => {
            #[cfg(unix)]
            {
                use std::ffi::OsString;
                use std::os::unix::ffi::OsStringExt;
                let bytes = decode_bytes(&payload)?;
                Ok(DataValue::Path(PathBuf::from(OsString::from_vec(bytes))))
            }
            #[cfg(not(unix))]
            {
                Err("$path_bytes is only supported on Unix".to_string())
            }
        }
        "$map" => match payload {
            J::Object(object) => {
                let mut map = Map::with_capacity(object.len());
                for (k, v) in object {
                    map.insert(k, DataValue::from_json(v)?);
                }
                Ok(DataValue::Map(map))
            }
            _ => Err("$map expects an object".to_string()),
        },
        "$ref" => {
            let text = payload
                .as_str()
                .ok_or_else(|| "$ref expects a string".to_string())?;
            text.parse::<CellPath>()
                .map(DataValue::Ref)
                .map_err(|e| format!("$ref: {e}"))
        }
        "$error" => serde_json::from_value::<ErrorPayload>(payload)
            .map(DataValue::Error)
            .map_err(|e| format!("$error: {e}")),
        "$size" => serde_json::from_value::<Size>(payload)
            .map(DataValue::Size)
            .map_err(|e| format!("$size: {e}")),
        "$duration" => {
            let text = payload
                .as_str()
                .ok_or_else(|| "$duration expects a decimal string".to_string())?;
            text.parse::<i128>()
                .map(|ns| DataValue::Duration(Duration(ns)))
                .map_err(|e| format!("$duration: {e}"))
        }
        "$percent" => match payload {
            J::Number(n) => n
                .as_f64()
                .map(|p| DataValue::Percent(Percent(p)))
                .ok_or_else(|| "$percent: number out of range".to_string()),
            J::String(s) if s == "NaN" => Ok(DataValue::Percent(Percent(f64::NAN))),
            J::String(s) if s == "inf" => Ok(DataValue::Percent(Percent(f64::INFINITY))),
            J::String(s) if s == "-inf" => Ok(DataValue::Percent(Percent(f64::NEG_INFINITY))),
            _ => Err("$percent expects a number".to_string()),
        },
        "$date" => serde_json::from_value::<TimeWindow>(payload)
            .map(DataValue::Date)
            .map_err(|e| format!("$date: {e}")),
        "$regex" => serde_json::from_value::<Regex>(payload)
            .map(DataValue::Regex)
            .map_err(|e| format!("$regex: {e}")),
        "$range" => match payload {
            J::Object(object) => {
                let lo = object
                    .get("lo")
                    .cloned()
                    .ok_or_else(|| "$range: missing lo".to_string())?;
                let hi = object
                    .get("hi")
                    .cloned()
                    .ok_or_else(|| "$range: missing hi".to_string())?;
                let inclusive = object
                    .get("inclusive")
                    .and_then(J::as_bool)
                    .ok_or_else(|| "$range: missing inclusive flag".to_string())?;
                Ok(DataValue::Range(Range {
                    lo: Box::new(DataValue::from_json(lo)?),
                    hi: Box::new(DataValue::from_json(hi)?),
                    inclusive,
                }))
            }
            _ => Err("$range expects an object".to_string()),
        },
        "$table" => serde_json::from_value::<Table>(payload)
            .map(DataValue::Table)
            .map_err(|e| format!("$table: {e}")),
        other => Err(format!("unknown value tag `{other}`")),
    }
}

impl Serialize for DataValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for DataValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        DataValue::from_json(raw).map_err(de::Error::custom)
    }
}

impl fmt::Display for DataValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match serde_json::to_string(self) {
            Ok(text) => f.write_str(&text),
            Err(_) => write!(f, "<{}>", self.type_name()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_round_trip(value: &DataValue) -> DataValue {
        let json = serde_json::to_value(value).expect("serialise");
        serde_json::from_value(json).expect("deserialise")
    }

    #[test]
    fn scalars_round_trip_through_natural_json() {
        assert_eq!(
            serde_json::to_value(DataValue::Null).expect("json"),
            serde_json::json!(null)
        );
        assert_eq!(
            serde_json::to_value(DataValue::Bool(true)).expect("json"),
            serde_json::json!(true)
        );
        assert_eq!(
            serde_json::to_value(DataValue::Int(-7)).expect("json"),
            serde_json::json!(-7)
        );
        assert_eq!(
            serde_json::to_value(DataValue::Float(1.5)).expect("json"),
            serde_json::json!(1.5)
        );
        assert_eq!(
            serde_json::to_value(DataValue::Str("PATH".into())).expect("json"),
            serde_json::json!("PATH")
        );
        for v in [
            DataValue::Null,
            DataValue::Bool(false),
            DataValue::Int(42),
            DataValue::Float(0.25),
            DataValue::Str("x".into()),
        ] {
            assert_eq!(json_round_trip(&v), v);
        }
    }

    #[test]
    fn int_and_float_stay_distinct() {
        let int_json = serde_json::to_string(&DataValue::Int(1)).expect("json");
        let float_json = serde_json::to_string(&DataValue::Float(1.0)).expect("json");
        assert_eq!(int_json, "1");
        assert_eq!(float_json, "1.0");
        assert_eq!(
            serde_json::from_str::<DataValue>(&int_json).expect("parse"),
            DataValue::Int(1)
        );
        assert_eq!(
            serde_json::from_str::<DataValue>(&float_json).expect("parse"),
            DataValue::Float(1.0)
        );
    }

    #[test]
    fn non_finite_floats_use_the_float_tag() {
        for f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let json = serde_json::to_value(DataValue::Float(f)).expect("json");
            assert!(json.get("$float").is_some(), "{f} must be tagged: {json}");
            let back: DataValue = serde_json::from_value(json).expect("parse");
            match back {
                DataValue::Float(g) => {
                    if f.is_nan() {
                        assert!(g.is_nan());
                    } else {
                        assert_eq!(g, f);
                    }
                }
                other => panic!("expected Float, got {other:?}"),
            }
        }
    }

    #[test]
    fn map_preserves_insertion_order_through_json() {
        let mut map = Map::new();
        map.insert("zebra", DataValue::Int(1));
        map.insert("alpha", DataValue::Int(2));
        map.insert("middle", DataValue::Int(3));
        let value = DataValue::Map(map.clone());
        let text = serde_json::to_string(&value).expect("json");
        assert_eq!(text, r#"{"zebra":1,"alpha":2,"middle":3}"#);
        let back: DataValue = serde_json::from_str(&text).expect("parse");
        match &back {
            DataValue::Map(m) => {
                let keys: Vec<&str> = m.keys().collect();
                assert_eq!(keys, vec!["zebra", "alpha", "middle"]);
            }
            other => panic!("expected Map, got {other:?}"),
        }
        assert_eq!(back, value);
    }

    #[test]
    fn map_insert_replaces_in_place_and_keeps_position() {
        let mut map = Map::new();
        map.insert("a", DataValue::Int(1));
        map.insert("b", DataValue::Int(2));
        map.insert("c", DataValue::Int(3));
        assert_eq!(map.insert("a", DataValue::Int(9)), Some(DataValue::Int(1)));
        let keys: Vec<&str> = map.keys().collect();
        assert_eq!(keys, vec!["a", "b", "c"]);
        assert_eq!(map.get("a"), Some(&DataValue::Int(9)));
        assert_eq!(map.len(), 3);
        assert!(map.contains_key("b"));
        assert_eq!(map.remove("b"), Some(DataValue::Int(2)));
        let keys: Vec<&str> = map.keys().collect();
        assert_eq!(keys, vec!["a", "c"]);
        assert_eq!(map.remove("nope"), None);
        assert_eq!(Map::new(), Map::default());
        assert!(Map::new().is_empty());
    }

    #[test]
    fn one_entry_dollar_key_map_is_escaped_as_map_tag() {
        let mut map = Map::new();
        map.insert("$path", DataValue::Str("not a path".into()));
        let value = DataValue::Map(map);
        let json = serde_json::to_value(&value).expect("json");
        assert!(json.get("$map").is_some(), "{json}");
        let back: DataValue = serde_json::from_value(json).expect("parse");
        assert_eq!(back, value);
    }

    #[test]
    fn bytes_path_ref_error_round_trip() {
        let bytes = DataValue::Bytes(Arc::from([0u8, 1, 127, 255]));
        assert_eq!(json_round_trip(&bytes), bytes);

        let path = DataValue::Path(PathBuf::from("/tmp/with space/é"));
        assert_eq!(json_round_trip(&path), path);

        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt;
            let raw = DataValue::Path(PathBuf::from(OsString::from_vec(vec![0x66, 0x6f, 0xff])));
            let json = serde_json::to_value(&raw).expect("json");
            assert!(json.get("$path_bytes").is_some(), "{json}");
            assert_eq!(json_round_trip(&raw), raw);
        }

        let reference = DataValue::Ref("env.PATH".parse::<CellPath>().expect("path"));
        assert_eq!(json_round_trip(&reference), reference);
        assert_eq!(
            serde_json::to_value(&reference).expect("json"),
            serde_json::json!({"$ref": "env.PATH"})
        );

        let error = DataValue::Error(
            ErrorPayload::new(crate::error::ErrorCode::Forbidden, "denied").with_path("/private/x"),
        );
        assert_eq!(json_round_trip(&error), error);
    }

    #[test]
    fn units_and_regex_and_table_round_trip() {
        let size = DataValue::Size(Size {
            bytes: 2 * 1024 * 1024,
            base: SizeBase::Iec,
        });
        assert_eq!(json_round_trip(&size), size);
        assert_eq!(
            serde_json::to_value(&size).expect("json"),
            serde_json::json!({"$size": {"bytes": 2097152, "base": "iec"}})
        );

        let duration = DataValue::Duration(Duration(1_500_000_000));
        assert_eq!(json_round_trip(&duration), duration);
        assert_eq!(
            serde_json::to_value(&duration).expect("json"),
            serde_json::json!({"$duration": "1500000000"})
        );

        let percent = DataValue::Percent(Percent(40.0));
        assert_eq!(json_round_trip(&percent), percent);

        let date = DataValue::Date(TimeWindow {
            start_ms: 1_000,
            end_ms: 2_000,
        });
        assert_eq!(json_round_trip(&date), date);

        let regex = DataValue::Regex(Regex {
            pattern: r"^(\w+)=".into(),
            flags: "i".into(),
        });
        assert_eq!(json_round_trip(&regex), regex);

        let range = DataValue::Range(Range {
            lo: Box::new(DataValue::Int(1)),
            hi: Box::new(DataValue::Int(10)),
            inclusive: false,
        });
        assert_eq!(json_round_trip(&range), range);

        let table = DataValue::Table(Table {
            columns: vec![Column::new("name", "Str"), Column::new("size", "Int")],
            rows: vec![
                vec![DataValue::Str("a".into()), DataValue::Int(10)],
                vec![DataValue::Str("b".into()), DataValue::Int(20)],
            ],
        });
        assert_eq!(json_round_trip(&table), table);
    }

    #[test]
    fn list_and_nested_values_round_trip() {
        let nested = DataValue::List(vec![
            DataValue::Int(1),
            DataValue::Map(Map::from_iter([
                ("k".to_string(), DataValue::Str("v".into())),
                ("n".to_string(), DataValue::Int(2)),
            ])),
            DataValue::List(vec![DataValue::Null]),
        ]);
        assert_eq!(json_round_trip(&nested), nested);
    }

    #[test]
    fn type_names_and_accessors() {
        assert_eq!(DataValue::Null.type_name(), "Null");
        assert_eq!(DataValue::Str("x".into()).type_name(), "Str");
        assert_eq!(DataValue::Str("x".into()).as_str(), Some("x"));
        assert_eq!(DataValue::Int(3).as_i64(), Some(3));
        assert_eq!(DataValue::Bool(true).as_bool(), Some(true));
        assert_eq!(DataValue::Int(3).as_str(), None);
        assert!(DataValue::Null.is_null());
        assert!(!DataValue::Int(0).is_null());
        assert_eq!(DataValue::Int(5).to_string(), "5");
    }

    #[test]
    fn table_helpers() {
        let mut table = Table::new(vec![Column::new("name", "Str"), Column::new("size", "Int")]);
        assert!(table.is_empty());
        table
            .rows
            .push(vec![DataValue::Str("a".into()), DataValue::Int(1)]);
        assert_eq!(table.len(), 1);
        assert_eq!(table.type_label(), "Table[name,size]");
        assert_eq!(Column::new("x", "Int").ty, "Int");
    }

    #[test]
    fn unknown_tag_is_an_error_not_a_panic() {
        let bad = serde_json::json!({"$nope": 1});
        assert!(DataValue::from_json(bad).is_err());
        let bad_byte = serde_json::json!({"$bytes": [256]});
        assert!(DataValue::from_json(bad_byte).is_err());
        let bad_ref = serde_json::json!({"$ref": "not a path!"});
        assert!(DataValue::from_json(bad_ref).is_err());
        let bad_dur = serde_json::json!({"$duration": "abc"});
        assert!(DataValue::from_json(bad_dur).is_err());
        let bad_range = serde_json::json!({"$range": {"lo": 1}});
        assert!(DataValue::from_json(bad_range).is_err());
    }
}
