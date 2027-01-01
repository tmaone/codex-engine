//! `workspace.toml` — the workspace UI config (2-R101 §10.1, §10.3; ORD-196).
//!
//! One schema ([`SCHEMA`]): every key's type, default and one-line description. `--init` writes
//! the file fully defaulted from it (a comment on every key) and [`WorkspaceConfig::load`] reads
//! the same keys back through the same table, so the generator cannot drift from the reader.
//! A YAML sibling is not read (§10.2: TOML only); an unknown table, an unknown key or a wrong
//! type is an error naming the file and the key — never a silent default.
//!
//! Path: `~/.config/codex/workspace.toml` (§10.1) — the config root the CLI's `config.toml`
//! uses (`CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex` → `~/.config/codex`).
//!
//! Precedence (§10.4): a command-line flag > the file > the built-in defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app::{App, Motion};
use crate::glyph_tier::GlyphTier;
use crate::keys::Preset;
use crate::layout::{SplitDir, Workspace};
use crate::metrics::MetricKind;
use crate::theme::{ColorDepth, Theme};
use crate::views::ViewId;

/// The file's name inside the config root (`~/.config/codex/workspace.toml`).
pub const FILE: &str = "workspace.toml";

/// The workspace startup program's name (§10.1: `workspace.codex` in the config root).
pub const STARTUP_FILE: &str = "workspace.codex";

/// A key's value type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// A string.
    Str,
    /// A boolean.
    Bool,
    /// One of a closed set.
    Enum(&'static [&'static str]),
    /// An array of strings.
    Array,
}

impl Ty {
    /// The type name the errors print.
    pub fn name(self) -> &'static str {
        match self {
            Ty::Str => "string",
            Ty::Bool => "bool",
            Ty::Enum(_) => "enum",
            Ty::Array => "array of strings",
        }
    }
}

/// One key of `workspace.toml`: the table, the key, the type, the default and the one-line
/// description the `--init` dump prints as its comment.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    /// The table (`layout`, `panes`, `bars`, `widgets`, `views`, `theme`, `keymaps`, `prompt`).
    pub table: &'static str,
    /// The key inside the table.
    pub key: &'static str,
    /// The value type.
    pub ty: Ty,
    /// The default as a TOML literal.
    pub default: &'static str,
    /// The one-line description (the comment `--init` writes above the key).
    pub desc: &'static str,
}

/// The segments the default bars show (the segment registry's ids, in bar order).
const DEFAULT_SEGMENTS: &str = r#"["state", "fg", "loc", "dir", "tree", "dirsize", "git", "clock", "project", "shell", "toolchain", "host", "alerts", "daemon"]"#;

/// The order the tables are written in.
pub const TABLES: [&str; 8] = [
    "layout", "panes", "bars", "widgets", "views", "theme", "keymaps", "prompt",
];

/// The schema: every key `workspace.toml` holds — the single source of truth for `--init` and
/// for the loader.
pub const SCHEMA: &[KeySpec] = &[
    KeySpec {
        table: "layout",
        key: "split",
        ty: Ty::Enum(&["horizontal", "vertical"]),
        default: "\"horizontal\"",
        desc: "how the two starter panes divide the screen: horizontal (side by side) or vertical",
    },
    KeySpec {
        table: "panes",
        key: "graph",
        ty: Ty::Bool,
        default: "true",
        desc: "open the graph pane at start",
    },
    KeySpec {
        table: "panes",
        key: "prompt",
        ty: Ty::Bool,
        default: "true",
        desc: "open the prompt pane at start",
    },
    KeySpec {
        table: "bars",
        key: "top",
        ty: Ty::Bool,
        default: "true",
        desc: "show the segments docked on the top bar",
    },
    KeySpec {
        table: "bars",
        key: "segments",
        ty: Ty::Array,
        default: DEFAULT_SEGMENTS,
        desc: "the segments the bars compose, in registry order (ids from `--keys`)",
    },
    KeySpec {
        table: "widgets",
        key: "dock",
        ty: Ty::Array,
        default: "[]",
        desc: "metric widgets docked at start: cpu, mem, disk",
    },
    KeySpec {
        table: "views",
        key: "start",
        ty: Ty::Enum(&["work", "sessions", "jobs", "metrics", "planes"]),
        default: "\"work\"",
        desc: "the view the workspace opens on",
    },
    KeySpec {
        table: "theme",
        key: "name",
        ty: Ty::Str,
        default: "\"catppuccin-mocha\"",
        desc: "the theme: a built-in id (`--theme-lint` lists them) or terminal, mono",
    },
    KeySpec {
        table: "theme",
        key: "glyphs",
        ty: Ty::Enum(&["nerd", "unicode", "ascii"]),
        default: "\"unicode\"",
        desc: "the glyph tier: nerd, unicode or ascii",
    },
    KeySpec {
        table: "theme",
        key: "depth",
        ty: Ty::Enum(&["auto", "truecolor", "ansi256", "ansi16", "mono"]),
        default: "\"auto\"",
        desc: "the colour depth; auto detects it from NO_COLOR, COLORTERM and TERM",
    },
    KeySpec {
        table: "theme",
        key: "motion",
        ty: Ty::Enum(&["full", "reduced", "none"]),
        default: "\"full\"",
        desc: "the motion setting: full, reduced or none",
    },
    KeySpec {
        table: "keymaps",
        key: "preset",
        ty: Ty::Enum(&["codex", "tmux", "zellij"]),
        default: "\"codex\"",
        desc: "the keymap preset: codex, tmux or zellij",
    },
    KeySpec {
        table: "prompt",
        key: "ghost",
        ty: Ty::Bool,
        default: "true",
        desc: "offer a single strong candidate as ghost text (the popup is unaffected)",
    },
];

/// The workspace UI configuration, resolved: every key with its value (the file's, or the
/// schema default).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceConfig {
    /// `layout.split`.
    pub layout_split: String,
    /// `panes.graph`.
    pub panes_graph: bool,
    /// `panes.prompt`.
    pub panes_prompt: bool,
    /// `bars.top`.
    pub bars_top: bool,
    /// `bars.segments`.
    pub bars_segments: Vec<String>,
    /// `widgets.dock`.
    pub widgets_dock: Vec<String>,
    /// `views.start`.
    pub views_start: String,
    /// `theme.name`.
    pub theme_name: String,
    /// `theme.glyphs`.
    pub theme_glyphs: String,
    /// `theme.depth`.
    pub theme_depth: String,
    /// `theme.motion`.
    pub theme_motion: String,
    /// `keymaps.preset`.
    pub keymaps_preset: String,
    /// `prompt.ghost`.
    pub prompt_ghost: bool,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self::defaults()
    }
}

impl WorkspaceConfig {
    /// The schema defaults.
    pub fn defaults() -> Self {
        Self {
            layout_split: "horizontal".to_string(),
            panes_graph: true,
            panes_prompt: true,
            bars_top: true,
            bars_segments: default_segments(),
            widgets_dock: Vec::new(),
            views_start: "work".to_string(),
            theme_name: "catppuccin-mocha".to_string(),
            theme_glyphs: "unicode".to_string(),
            theme_depth: "auto".to_string(),
            theme_motion: "full".to_string(),
            keymaps_preset: "codex".to_string(),
            prompt_ghost: true,
        }
    }

    /// The config root: `CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex` → `~/.config/codex`
    /// (the same rule `config.toml` uses).
    pub fn config_root() -> Option<PathBuf> {
        codex_client::state::config_root()
    }

    /// The config root when it can be resolved, else `None` (no file is read: the defaults).
    pub fn default_path() -> Option<PathBuf> {
        Self::config_root().map(|root| root.join(FILE))
    }

    /// Load `workspace.toml` from the config root: absent → the defaults; present → parsed and
    /// validated against the schema. Unknown tables, unknown keys and mistyped values are an
    /// error naming the file and the key.
    pub fn load_default() -> Result<Self, String> {
        match Self::default_path() {
            Some(path) => Self::load(&path),
            None => Ok(Self::defaults()),
        }
    }

    /// Load one `workspace.toml` file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::defaults());
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Self::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Parse the file text against the schema.
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut values: BTreeMap<(&str, &str), Resolved> = BTreeMap::new();
        let mut defaults = Self::defaults();
        for (table_name, entry) in &table {
            if !TABLES.contains(&table_name.as_str()) {
                return Err(format!(
                    "unknown table `[{table_name}]`; tables: {}",
                    TABLES.join(", ")
                ));
            }
            let Some(keys) = entry.as_table() else {
                return Err(format!(
                    "`{table_name}` must be a table of keys (write `[{table_name}]`)"
                ));
            };
            for (key_name, value) in keys {
                let spec = SCHEMA
                    .iter()
                    .find(|spec| spec.table == table_name && spec.key == key_name)
                    .ok_or_else(|| {
                        let known: Vec<&str> = SCHEMA
                            .iter()
                            .filter(|spec| spec.table == table_name)
                            .map(|spec| spec.key)
                            .collect();
                        format!(
                            "unknown key `{table_name}.{key_name}`; keys of `[{table_name}]`: {}",
                            known.join(", ")
                        )
                    })?;
                let resolved = resolve(spec, value)?;
                values.insert((spec.table, spec.key), resolved);
            }
        }
        defaults.layout_split = values
            .remove(&("layout", "split"))
            .map(|value| value.text)
            .unwrap_or(defaults.layout_split);
        defaults.panes_graph = values
            .remove(&("panes", "graph"))
            .map(|value| value.flag)
            .unwrap_or(defaults.panes_graph);
        defaults.panes_prompt = values
            .remove(&("panes", "prompt"))
            .map(|value| value.flag)
            .unwrap_or(defaults.panes_prompt);
        defaults.bars_top = values
            .remove(&("bars", "top"))
            .map(|value| value.flag)
            .unwrap_or(defaults.bars_top);
        defaults.bars_segments = values
            .remove(&("bars", "segments"))
            .map(|value| value.list)
            .unwrap_or(defaults.bars_segments);
        defaults.widgets_dock = values
            .remove(&("widgets", "dock"))
            .map(|value| value.list)
            .unwrap_or(defaults.widgets_dock);
        defaults.views_start = values
            .remove(&("views", "start"))
            .map(|value| value.text)
            .unwrap_or(defaults.views_start);
        defaults.theme_name = values
            .remove(&("theme", "name"))
            .map(|value| value.text)
            .unwrap_or(defaults.theme_name);
        defaults.theme_glyphs = values
            .remove(&("theme", "glyphs"))
            .map(|value| value.text)
            .unwrap_or(defaults.theme_glyphs);
        defaults.theme_depth = values
            .remove(&("theme", "depth"))
            .map(|value| value.text)
            .unwrap_or(defaults.theme_depth);
        defaults.theme_motion = values
            .remove(&("theme", "motion"))
            .map(|value| value.text)
            .unwrap_or(defaults.theme_motion);
        defaults.keymaps_preset = values
            .remove(&("keymaps", "preset"))
            .map(|value| value.text)
            .unwrap_or(defaults.keymaps_preset);
        defaults.prompt_ghost = values
            .remove(&("prompt", "ghost"))
            .map(|value| value.flag)
            .unwrap_or(defaults.prompt_ghost);
        Ok(defaults)
    }

    /// The fully-defaulted file: every schema key with its default under its table and a
    /// one-line comment above it (the `--init` dump, §10.3).
    pub fn render_default() -> String {
        let mut out = String::new();
        out.push_str(
            "# workspace.toml — the workspace UI config (codex-workspace; 2-R101 §10.1)\n\
             # Written fully defaulted by `codex-workspace --init`; every key is read by\n\
             # `codex-workspace`. A flag on the command line beats this file, this file beats\n\
             # the built-in defaults.\n",
        );
        for table in TABLES {
            out.push('\n');
            out.push_str(&format!("[{table}]\n"));
            for spec in SCHEMA.iter().filter(|spec| spec.table == table) {
                out.push_str(&format!("# {}\n", spec.desc));
                out.push_str(&format!("{} = {}\n", spec.key, spec.default));
            }
        }
        out
    }

    /// Write the fully-defaulted file to `path`; refuses to overwrite an existing file unless
    /// `force` is set (the caller prints the message and exits 2).
    pub fn write_default(path: &Path, force: bool) -> Result<String, String> {
        if path.exists() && !force {
            return Err(format!(
                "{}: already exists (pass --force to overwrite it)",
                path.display()
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        let text = Self::render_default();
        // the written file must read back as the defaults: the schema is the contract
        Self::parse(&text)?;
        std::fs::write(path, &text).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path.display().to_string())
    }

    /// Apply the configured values to a fresh [`App`]: the layout, the theme, the depth, the
    /// keymap, the bars' segments, the docked widgets, the opening view and the prompt ghost.
    /// An unknown theme, widget or preset is an error naming the key.
    pub fn apply(&self, app: &mut App) -> Result<(), String> {
        let split = match self.layout_split.as_str() {
            "horizontal" => SplitDir::Horizontal,
            "vertical" => SplitDir::Vertical,
            other => {
                return Err(format!(
                    "layout.split = \"{other}\" is not horizontal or vertical"
                ));
            }
        };
        app.workspace = Workspace::from_panes(split, self.panes_graph, self.panes_prompt);
        let theme = Theme::builtin(&self.theme_name).ok_or_else(|| {
            format!(
                "theme.name = \"{}\" is not a built-in theme (terminal and mono are; \
                 `codex-workspace --theme-lint` lists the curated set)",
                self.theme_name
            )
        })?;
        app.theme = theme;
        let tier = match self.theme_glyphs.as_str() {
            "nerd" => GlyphTier::Nerd,
            "unicode" => GlyphTier::Unicode,
            "ascii" => GlyphTier::Ascii,
            other => {
                return Err(format!(
                    "theme.glyphs = \"{other}\" is not nerd, unicode or ascii"
                ));
            }
        };
        app.set_glyph_tier(tier);
        app.depth = match self.theme_depth.as_str() {
            "auto" => ColorDepth::detect(
                std::env::var("COLORTERM").ok().as_deref(),
                std::env::var("TERM").ok().as_deref(),
                std::env::var("NO_COLOR")
                    .map(|value| !value.is_empty())
                    .unwrap_or(false),
            ),
            "truecolor" => ColorDepth::TrueColor,
            "ansi256" => ColorDepth::Ansi256,
            "ansi16" => ColorDepth::Ansi16,
            "mono" => ColorDepth::Mono,
            other => {
                return Err(format!(
                    "theme.depth = \"{other}\" is not auto, truecolor, ansi256, ansi16 or mono"
                ));
            }
        };
        app.motion = Motion::parse(&self.theme_motion).ok_or_else(|| {
            format!(
                "theme.motion = \"{}\" is not full, reduced or none",
                self.theme_motion
            )
        })?;
        let preset = Preset::parse(&self.keymaps_preset).ok_or_else(|| {
            format!(
                "keymaps.preset = \"{}\" is not codex, tmux or zellij",
                self.keymaps_preset
            )
        })?;
        app.keymap = crate::keys::Keymap::new(preset);
        let registered = crate::bars::default_segments();
        for id in &self.bars_segments {
            if !registered.iter().any(|segment| segment.id == id) {
                let known: Vec<&str> = registered.iter().map(|segment| segment.id).collect();
                return Err(format!(
                    "bars.segments names `{id}`, not a registered segment ({})",
                    known.join(", ")
                ));
            }
        }
        app.segments = registered
            .into_iter()
            .filter(|segment| self.bars_segments.iter().any(|id| id == segment.id))
            .filter(|segment| self.bars_top || segment.bar == crate::bars::BarSlot::Bottom)
            .collect();
        for name in &self.widgets_dock {
            let kind = MetricKind::parse(name).ok_or_else(|| {
                format!("widgets.dock names `{name}`, not a widget (cpu, mem, disk)")
            })?;
            app.metrics.attach(kind);
        }
        let view = ViewId::parse(&self.views_start).ok_or_else(|| {
            format!(
                "views.start = \"{}\" is not a view (work, sessions, jobs, metrics, planes)",
                self.views_start
            )
        })?;
        app.switch_view(view);
        app.prompt.ghost_enabled = self.prompt_ghost;
        Ok(())
    }
}

/// One resolved value from the file: whichever of the three shapes the schema's type allows.
#[derive(Debug, Clone, Default)]
struct Resolved {
    text: String,
    flag: bool,
    list: Vec<String>,
}

/// Check one value against its schema type and turn it into a [`Resolved`].
fn resolve(spec: &KeySpec, value: &toml::Value) -> Result<Resolved, String> {
    match spec.ty {
        Ty::Str => value
            .as_str()
            .map(|text| Resolved {
                text: text.to_string(),
                ..Resolved::default()
            })
            .ok_or_else(|| type_error(spec, value)),
        Ty::Bool => value
            .as_bool()
            .map(|flag| Resolved {
                flag,
                ..Resolved::default()
            })
            .ok_or_else(|| type_error(spec, value)),
        Ty::Enum(options) => {
            let text = value.as_str().ok_or_else(|| type_error(spec, value))?;
            if !options.contains(&text) {
                return Err(format!(
                    "`{}.{}` = \"{text}\" is not one of: {}",
                    spec.table,
                    spec.key,
                    options.join(", ")
                ));
            }
            Ok(Resolved {
                text: text.to_string(),
                ..Resolved::default()
            })
        }
        Ty::Array => {
            let items = value.as_array().ok_or_else(|| type_error(spec, value))?;
            let mut list = Vec::with_capacity(items.len());
            for item in items {
                let text = item.as_str().ok_or_else(|| type_error(spec, value))?;
                list.push(text.to_string());
            }
            Ok(Resolved {
                list,
                ..Resolved::default()
            })
        }
    }
}

fn type_error(spec: &KeySpec, value: &toml::Value) -> String {
    format!(
        "`{}.{}` must be {} (got `{value}`)",
        spec.table,
        spec.key,
        spec.ty.name()
    )
}

/// The default `bars.segments` ids, parsed from the schema default.
fn default_segments() -> Vec<String> {
    let spec = SCHEMA
        .iter()
        .find(|spec| spec.table == "bars" && spec.key == "segments")
        .expect("bars.segments is in the schema");
    let table: toml::Table =
        toml::from_str(&format!("v = {}", spec.default)).expect("the schema default parses");
    let value = table
        .get("v")
        .cloned()
        .unwrap_or(toml::Value::Boolean(false));
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_dump_reads_back_as_the_defaults() {
        let text = WorkspaceConfig::render_default();
        let parsed = WorkspaceConfig::parse(&text).expect("the default dump parses");
        assert_eq!(parsed, WorkspaceConfig::defaults());
        for spec in SCHEMA {
            assert!(
                text.contains(&format!("{} = {}", spec.key, spec.default)),
                "missing key {} in the dump",
                spec.key
            );
            assert!(
                text.contains(&format!("# {}\n", spec.desc)),
                "missing the comment for {}",
                spec.key
            );
        }
    }

    #[test]
    fn a_value_overrides_the_default_and_a_wrong_type_is_named() {
        let parsed = WorkspaceConfig::parse(
            "[theme]\nname = \"gruvbox-dark\"\n[prompt]\nghost = false\n[widgets]\ndock = [\"cpu\"]\n",
        )
        .expect("parses");
        assert_eq!(parsed.theme_name, "gruvbox-dark");
        assert!(!parsed.prompt_ghost);
        assert_eq!(parsed.widgets_dock, vec!["cpu".to_string()]);
        assert_eq!(parsed.keymaps_preset, "codex");
        let error = WorkspaceConfig::parse("[bars]\ntop = \"yes\"\n").expect_err("mistyped");
        assert!(error.contains("bars.top"), "{error}");
        assert!(error.contains("bool"), "{error}");
        let error = WorkspaceConfig::parse("[views]\nstart = \"nope\"\n").expect_err("bad enum");
        assert!(error.contains("views.start"), "{error}");
        let error = WorkspaceConfig::parse("[nope]\nx = 1\n").expect_err("unknown table");
        assert!(error.contains("unknown table"), "{error}");
        let error = WorkspaceConfig::parse("[theme]\nnope = 1\n").expect_err("unknown key");
        assert!(error.contains("theme.nope"), "{error}");
    }
}
