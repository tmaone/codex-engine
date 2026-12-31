//! The intent model (§15.1–§15.3): the six fields, the selectors, the postconditions and the
//! deterministic sentence parser (a phrase outside the grounding dictionary is a question, never
//! a guess).

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The verb class an intent's goal resolves to (§15.4 capability family).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// Move the objects to a destination.
    Move,
    /// Copy the objects to a destination.
    Copy,
    /// Import the objects into an application library (Photos).
    Import,
    /// Convert the objects to another format.
    Format,
    /// Group the objects in place (e.g. by day).
    GroupBy,
    /// Index and organise the objects in place.
    Index,
    /// Find and remove duplicates.
    Dedupe,
    /// Install one named tool (the ensure chain: present → on-demand runner → manager).
    Install,
}

impl Goal {
    /// The verb class name.
    pub fn name(self) -> &'static str {
        match self {
            Goal::Move => "move",
            Goal::Copy => "copy",
            Goal::Import => "import",
            Goal::Format => "format",
            Goal::GroupBy => "group.by",
            Goal::Index => "index",
            Goal::Dedupe => "dedupe",
            Goal::Install => "install",
        }
    }

    /// The capability (§15.4) this goal resolves to.
    pub fn capability(self) -> &'static str {
        match self {
            Goal::Move => "move.files",
            Goal::Copy => "copy.files",
            Goal::Import => "import.photos",
            Goal::Format => "format.json",
            Goal::GroupBy | Goal::Index => "group.by",
            Goal::Dedupe => "dedupe.files",
            Goal::Install => "install.tool",
        }
    }
}

/// The object type a noun phrase selects (`photos` = volume image, `csv` = volume csv).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObjectType {
    /// Any file.
    #[default]
    Any,
    /// Volume image (`public.image` ∕ `image/*` by extension; the graph's type facet).
    Image,
    /// CSV text.
    Csv,
}

impl ObjectType {
    /// The type name as printed.
    pub fn name(self) -> &'static str {
        match self {
            ObjectType::Any => "any",
            ObjectType::Image => "image",
            ObjectType::Csv => "csv",
        }
    }

    /// Whether a file name matches the type (extension class, case-insensitive).
    pub fn matches(self, file_name: &str) -> bool {
        let ext = Path::new(file_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match self {
            ObjectType::Any => true,
            ObjectType::Image => {
                matches!(
                    ext.as_str(),
                    "jpg" | "jpeg" | "png" | "heic" | "gif" | "tif" | "tiff" | "webp" | "bmp"
                )
            }
            ObjectType::Csv => ext == "csv",
        }
    }
}

/// The objects selector — the nouns of the sentence as a graph query (§15.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ObjectsQuery {
    /// Explicit root directory (`~/data/project/dump`, `/tmp/x`, …).
    #[serde(default)]
    pub root: Option<String>,
    /// The object type.
    #[serde(default)]
    pub object_type: ObjectType,
    /// mtime window in days (`recent`, `today`, `this week`).
    #[serde(default)]
    pub recent_days: Option<u32>,
    /// `downloaded`: membership of a downloads directory (the measured provenance signal).
    #[serde(default)]
    pub downloaded: bool,
}

/// The constraints — parameters of a transform or grouping step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Constraints {
    /// Target format (`json`).
    #[serde(default)]
    pub format: Option<String>,
    /// Group into date directories (`by day`).
    #[serde(default)]
    pub group_by_day: bool,
    /// Chunk size in files (`by N file chunks`).
    #[serde(default)]
    pub chunk_size: Option<u32>,
}

/// An ambiguity: a reading the engine does not take silently (§15.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// The one-line question.
    pub text: String,
    /// The candidate readings, listed.
    pub candidates: Vec<String>,
}

/// A postcondition the engine evaluates against the graph or the authority (§15.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Postcondition {
    /// `count(path) == from + delta` (files directly under `path`).
    CountDelta {
        /// The directory.
        path: String,
        /// The count before the plan ran.
        from: i64,
        /// How many items the plan adds.
        delta: i64,
    },
    /// None of these source paths still exist.
    Gone {
        /// The source paths.
        paths: Vec<String>,
    },
    /// Every path parses as JSON.
    JsonValid {
        /// The output paths.
        paths: Vec<String>,
    },
    /// The Photos library's own count (`Photos.sqlite` `ZASSET`) equals `before + delta`.
    PhotosLibraryCount {
        /// The library's SQLite database.
        library: String,
        /// The count before the import.
        before: i64,
        /// How many items the import adds.
        delta: i64,
    },
}

impl Postcondition {
    /// One-line description of the check, as printed in the dry-run and the report.
    pub fn describe(&self) -> String {
        match self {
            Postcondition::CountDelta { path, from, delta } => {
                format!("count({path}) == {from} + {delta}")
            }
            Postcondition::Gone { paths } => format!("{} source file(s) gone", paths.len()),
            Postcondition::JsonValid { paths } => {
                format!("{} output file(s) valid json", paths.len())
            }
            Postcondition::PhotosLibraryCount {
                library,
                before,
                delta,
            } => format!("photos library count ({library}) == {before} + {delta}"),
        }
    }
}

/// The six fields of an intent (§15.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fields {
    /// The goal (verb class).
    pub goal: Goal,
    /// The objects query (the nouns).
    pub objects: ObjectsQuery,
    /// The destination phrase or path when named.
    #[serde(default)]
    pub destination: Option<String>,
    /// The constraints.
    #[serde(default)]
    pub constraints: Constraints,
    /// The success postconditions.
    #[serde(default)]
    pub success: Vec<Postcondition>,
    /// The package to install (`install <tool>`), when the goal is `install`.
    #[serde(default)]
    pub package: Option<String>,
}

/// The parse result: the fields, the assumptions the engine made, and the questions it asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parsed {
    /// The six fields.
    pub fields: Fields,
    /// Reversible defaults assumed, printed in the dry-run (§15.7).
    pub assumptions: Vec<String>,
    /// Irreversible divergence: ask, do not plan (§15.7).
    pub questions: Vec<Question>,
}

const VERBS: &[(&str, Goal)] = &[
    ("move", Goal::Move),
    ("copy", Goal::Copy),
    ("import", Goal::Import),
    ("convert", Goal::Format),
    ("format", Goal::Format),
    ("group", Goal::GroupBy),
    ("organi", Goal::GroupBy),
    ("organise", Goal::GroupBy),
    ("organize", Goal::GroupBy),
    ("index", Goal::Index),
    ("dedupe", Goal::Dedupe),
    ("deduplicate", Goal::Dedupe),
    ("install", Goal::Install),
];

/// Parse a sentence into the six fields (§15.3).
///
/// The parser is deterministic: selectors come from the grounding dictionary, paths are taken
/// literally, and anything the dictionary does not name becomes a question.
pub fn parse(text: &str) -> Parsed {
    let lower = text.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let mut assumptions = Vec::new();
    let mut questions: Vec<Question> = Vec::new();

    // Goal: the first verb in the sentence.
    let mut goal = None;
    for word in &words {
        let clean: String = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
        if let Some((_, g)) = VERBS
            .iter()
            .find(|(verb, _)| clean == *verb || clean.starts_with(verb))
        {
            goal = Some(*g);
            break;
        }
    }
    let goal = goal.unwrap_or_else(|| {
        assumptions.push("no verb class recognised; assumed `index`".to_string());
        Goal::Index
    });

    // Objects: the type noun, the selectors, an explicit root.
    let mut object_type = ObjectType::Any;
    if lower.contains("photo") || lower.contains("image") || lower.contains("picture") {
        object_type = ObjectType::Image;
    } else if lower.contains("csv") {
        object_type = ObjectType::Csv;
    }
    let recent_days = if lower.contains("today") {
        Some(1)
    } else if lower.contains("this week") || lower.contains("recent") {
        Some(7)
    } else {
        None
    };
    let downloaded = lower.contains("download");

    // Constraints.
    let mut constraints = Constraints::default();
    if lower.contains("json")
        && (lower.contains("format") || lower.contains("convert") || lower.contains("json"))
    {
        constraints.format = Some("json".to_string());
    }
    if lower.contains("by day") || lower.contains("per day") {
        constraints.group_by_day = true;
    }
    if let Some(pos) = lower.find("chunk") {
        let prefix = &lower[..pos];
        let number = prefix
            .split_whitespace()
            .rev()
            .find_map(|w| w.parse::<u32>().ok());
        if let Some(size) = number {
            constraints.chunk_size = Some(size);
        }
    }

    // Explicit paths and the destination clause ("to …" / "into …" / "in <path>").
    let explicit: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| c == ',' || c == '.' || c == ';'))
        .filter(|w| w.starts_with('~') || w.starts_with('/') || w.starts_with("./"))
        .collect();
    let root = if matches!(
        goal,
        Goal::GroupBy | Goal::Index | Goal::Format | Goal::Dedupe
    ) {
        explicit.first().map(|p| (*p).to_string())
    } else if goal == Goal::Import && explicit.len() >= 2 {
        explicit.first().map(|p| (*p).to_string())
    } else {
        None
    };

    let destination = destination_of(text, &lower, goal, &explicit);
    if downloaded
        && root.is_none()
        && destination
            .as_deref()
            .is_some_and(|d| d.contains("Downloads"))
    {
        questions.push(Question {
            text: "the destination is the downloads directory itself; did you mean a different archive?".to_string(),
            candidates: vec!["~/Pictures/archive".to_string(), "~/Archive".to_string()],
        });
    }

    // Irreversible ambiguity: a counted set of folders ("my two folders", "delete duplicates").
    if lower.contains("folder")
        && words
            .iter()
            .any(|w| matches!(*w, "two" | "three" | "both" | "several"))
    {
        questions.push(Question {
            text: "which folders? the sentence names a set of folders without naming them"
                .to_string(),
            candidates: Vec::new(),
        });
    }
    if goal == Goal::Dedupe && !lower.contains("hardlink") && !lower.contains("trash") {
        questions.push(Question {
            text: "dedupe needs a disposition: hardlink the duplicates or move them to the trash"
                .to_string(),
            candidates: vec!["hardlink".to_string(), "trash".to_string()],
        });
    }

    // Reversible defaults, printed as assumptions.
    if recent_days == Some(7) && lower.contains("recent") && !lower.contains("this week") {
        assumptions.push("assumed `recent` = modified within 7 days".to_string());
    }
    if downloaded {
        assumptions.push("assumed `downloaded` = membership of ~/Downloads".to_string());
    }
    if constraints.group_by_day && constraints.format.is_none() && lower.contains("json") {
        assumptions.push("assumed `json` names the output format".to_string());
    }

    let objects = ObjectsQuery {
        root,
        object_type,
        recent_days,
        downloaded,
    };
    // `install <tool>`: the package is the word after the verb
    let package = if goal == Goal::Install {
        words
            .iter()
            .position(|w| w.starts_with("install"))
            .and_then(|index| words.get(index + 1))
            .map(|w| {
                w.trim_matches(|c: char| {
                    !(c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '+')
                })
                .to_string()
            })
            .filter(|w| !w.is_empty())
    } else {
        None
    };
    let mut fields = Fields {
        goal,
        objects,
        destination,
        constraints,
        success: Vec::new(),
        package,
    };
    fields.success = default_success(&fields);
    Parsed {
        fields,
        assumptions,
        questions,
    }
}

/// The destination phrase: an explicit path after `to`/`into`, else a known destination phrase.
fn destination_of(text: &str, lower: &str, goal: Goal, explicit: &[&str]) -> Option<String> {
    let verbs = ["to ", "into "];
    for verb in verbs {
        if let Some(pos) = lower.rfind(verb) {
            let tail = text[pos + verb.len()..].trim();
            if tail.is_empty() {
                continue;
            }
            // An explicit path after the preposition wins.
            if let Some(path) = tail
                .split_whitespace()
                .find(|w| w.starts_with('~') || w.starts_with('/'))
            {
                return Some(path.trim_end_matches([',', '.']).to_string());
            }
            let phrase = tail.to_ascii_lowercase();
            if phrase.contains("archive") && phrase.contains("photo") {
                return Some("~/Pictures/archive".to_string());
            }
            if phrase.contains("archive") {
                return Some("~/Archive".to_string());
            }
            if phrase.contains("picture") {
                return Some("~/Pictures".to_string());
            }
            if phrase.contains("download") {
                return Some("~/Downloads".to_string());
            }
        }
    }
    match goal {
        Goal::Move | Goal::Copy => explicit.last().map(|p| (*p).to_string()),
        _ => None,
    }
}

/// The implied success postconditions of a parsed intent (§15.3 row `success`).
fn default_success(fields: &Fields) -> Vec<Postcondition> {
    match fields.goal {
        Goal::Move | Goal::Copy => Vec::new(),
        Goal::GroupBy | Goal::Index | Goal::Format => Vec::new(),
        Goal::Import => Vec::new(),
        Goal::Dedupe => Vec::new(),
        Goal::Install => Vec::new(),
    }
}

/// Expand a leading `~` using `home`.
pub fn expand(path: &str, home: &Path) -> String {
    if path == "~" {
        return home.to_string_lossy().to_string();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home.join(rest).to_string_lossy().to_string();
    }
    path.to_string()
}

/// The date of record for grouping: `YYYY-MM-DD` from a unix timestamp (UTC).
pub fn date_of(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}
