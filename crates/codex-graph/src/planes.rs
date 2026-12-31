//! Configuration planes and the value-precedence chain (§10.1–§10.2; R94–R96, R103, R104).
//!
//! A [`PlaneSet`] is a small ordered model of the planes a value passes through — `system` →
//! `user-login` → `user-shell` → `program` → `daemon` → `agent:<id>` | `shell` → `universal` →
//! `session` — holding the entries each plane sets. [`PlaneSet::chain`] folds them low-to-high into
//! the per-plane rows the plane view shows (`env.TMPDIR@chain`, §10.2), each row carrying the
//! **state** — what that plane did to the value — and whether the row is the effective one.
//!
//! Two rules from §10.1 are honoured literally: the launchd domain dict (`user-login`) is *not*
//! ordered against the shell's environment (`user-shell`) — they are separate rows — and a plane
//! with no entry for a name shows the value it inherits unchanged (`● inherited`). The lowest
//! plane that carries a value is the OS base when it is `system` (`● inherited` with its source,
//! e.g. `confstr(_CS_DARWIN_USER_TEMP_DIR)`), otherwise `+ added`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One plane of the chain, in §10.1 precedence order (lowest first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Plane {
    /// The OS/process environment the session started from (confstr, launchd defaults, `/etc`).
    System,
    /// The user launchd domain (`launchctl getenv` / `launchctl setenv`) — its own dict.
    UserLogin,
    /// The shell's rc files (`~/.config/fish/config.fish`, `~/.zshenv`).
    UserShell,
    /// The program plane: `program.yml` (`env:` lives here) and the process the CLI runs under.
    Program,
    /// `codexd` — the daemon's environment (§10.2).
    Daemon,
    /// The plain non-interactive tool shell.
    Shell,
    /// The universal plane (flags every tool reads: `GIT_PAGER`, `LESS`, `EDITOR`).
    Universal,
    /// The session plane (`let NAME = value`, ephemeral, recorded by the session, R104).
    Session,
}

impl Plane {
    /// The plane's name as the view prints it (`user-login`, `user-shell`, …).
    pub fn name(self) -> &'static str {
        match self {
            Plane::System => "system",
            Plane::UserLogin => "user-login",
            Plane::UserShell => "user-shell",
            Plane::Program => "program",
            Plane::Daemon => "daemon",
            Plane::Shell => "shell",
            Plane::Universal => "universal",
            Plane::Session => "session",
        }
    }

    /// Parse a plane name (`system`, `user-login`, …, `agent:<id>` is handled by the caller).
    pub fn parse(name: &str) -> Option<Plane> {
        Some(match name {
            "system" => Plane::System,
            "user-login" => Plane::UserLogin,
            "user-shell" => Plane::UserShell,
            "program" => Plane::Program,
            "daemon" => Plane::Daemon,
            "shell" => Plane::Shell,
            "universal" => Plane::Universal,
            "session" => Plane::Session,
            _ => return None,
        })
    }

    /// Whether the plane is read-only from codex's point of view (§10.6).
    pub fn is_read_only(self) -> bool {
        matches!(self, Plane::System | Plane::UserLogin | Plane::Daemon)
    }

    /// Where an edit to this plane is written (the write mechanism of §10.6).
    pub fn write_hint(self) -> &'static str {
        match self {
            Plane::System => "read-only (OS / confstr)",
            Plane::UserLogin => "read-only (launchd domain dict)",
            Plane::UserShell => "~/.config/fish/config.fish",
            Plane::Program => "~/codex/config.toml",
            Plane::Daemon => "read-only (codexd env)",
            Plane::Shell => "the tool shell",
            Plane::Universal => "the universal plane (flags)",
            Plane::Session => "session (ephemeral, `let`)",
        }
    }
}

/// What a plane did to a name relative to the planes below it (§10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChainState {
    /// No entry, or an entry repeating the value below: the value is inherited unchanged.
    Inherited,
    /// The name did not exist below; this plane introduces it.
    Added,
    /// The name existed below with a different value; this plane changes it.
    Amended,
    /// The plane unsets the name (`✕ unset`).
    Unset,
}

impl ChainState {
    /// The word the row prints.
    pub fn name(self) -> &'static str {
        match self {
            ChainState::Inherited => "inherited",
            ChainState::Added => "added",
            ChainState::Amended => "amended",
            ChainState::Unset => "unset",
        }
    }

    /// The §21.13 mark (`●`, `+`, `~`, `✕`).
    pub fn mark(self) -> &'static str {
        match self {
            ChainState::Inherited => "●",
            ChainState::Added => "+",
            ChainState::Amended => "~",
            ChainState::Unset => "✕",
        }
    }

    /// The ASCII mark (`*`, `+`, `~`, `x`).
    pub fn mark_ascii(self) -> &'static str {
        match self {
            ChainState::Inherited => "*",
            ChainState::Added => "+",
            ChainState::Amended => "~",
            ChainState::Unset => "x",
        }
    }
}

/// One entry a plane holds: a value (or an unset), with the file/plane it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneEntry {
    /// The plane's name (`system`, `user-login`, `agent:claude`, …).
    pub plane: String,
    /// The variable name.
    pub name: String,
    /// The value, or `None` when the plane unsets the name.
    pub value: Option<String>,
    /// The file or mechanism it comes from (`confstr(_CS_DARWIN_USER_TEMP_DIR)`, `~/.config/fish/config.fish:12`).
    pub source: String,
}

/// One row of the chain: what a plane holds for a name and what it did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainRow {
    /// The plane's name as the view prints it.
    pub plane: String,
    /// The value shown in the row (`None` = unset, or no value on this plane).
    pub value: Option<String>,
    /// What this plane did to the value (§10.2).
    pub state: ChainState,
    /// The file or mechanism the entry came from (`inherited` when there is no entry).
    pub source: String,
    /// Whether this row's entry is the one the process ends up seeing.
    pub effective: bool,
}

impl ChainRow {
    /// The row's mark: `✕` for an unset, `←` when this plane sets a value a higher plane replaces
    /// (superseded), otherwise the state's own mark.
    pub fn mark(&self) -> &'static str {
        if self.state == ChainState::Unset {
            return "✕";
        }
        if !self.effective && self.state != ChainState::Inherited {
            return "←";
        }
        self.state.mark()
    }

    /// The ASCII mark.
    pub fn mark_ascii(&self) -> &'static str {
        if self.state == ChainState::Unset {
            return "x";
        }
        if !self.effective && self.state != ChainState::Inherited {
            return "<";
        }
        self.state.mark_ascii()
    }

    /// Whether the row sets a value that a higher plane replaces.
    pub fn is_superseded(&self) -> bool {
        self.state != ChainState::Unset && self.state != ChainState::Inherited && !self.effective
    }

    /// One line of the chain view: `  user-shell  ~  /tmp/codex  ~/.config/fish/config.fish:12`.
    pub fn line(&self, ascii: bool) -> String {
        let mark = if ascii {
            self.mark_ascii()
        } else {
            self.mark()
        };
        let value = self.value.as_deref().unwrap_or("(unset)");
        let source = if self.state == ChainState::Inherited && self.source == "inherited" {
            String::new()
        } else {
            format!("  {}", self.source)
        };
        format!(
            "  {:<11} {} {:<10} {}{}",
            self.plane,
            mark,
            self.state.name(),
            value,
            source
        )
    }
}

/// The planes and the entries they hold: the input to [`PlaneSet::chain`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneSet {
    /// The planes present, in precedence order (lowest first): `system`, `user-login`,
    /// `user-shell`, `program`, `daemon`, `agent:<id>` / `shell`, `universal`, `session`.
    pub planes: Vec<String>,
    /// Every entry any plane holds.
    pub entries: Vec<PlaneEntry>,
}

impl PlaneSet {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The four-plane set of the §10.2 example: `system`, `user-login`, `user-shell`, `program`.
    pub fn standard() -> Self {
        Self {
            planes: ["system", "user-login", "user-shell", "program"]
                .iter()
                .map(|plane| (*plane).to_string())
                .collect(),
            entries: Vec::new(),
        }
    }

    /// Ensure `plane` is in the set (appended in precedence order if not).
    pub fn ensure_plane(&mut self, plane: &str) {
        if !self.planes.iter().any(|existing| existing == plane) {
            self.planes.push(plane.to_string());
            self.planes.sort_by_key(|name| plane_order(name));
        }
    }

    /// Add an entry: `value: None` records an unset.
    pub fn add(&mut self, plane: &str, name: &str, value: Option<&str>, source: &str) {
        self.ensure_plane(plane);
        self.entries
            .retain(|entry| !(entry.plane == plane && entry.name == name));
        self.entries.push(PlaneEntry {
            plane: plane.to_string(),
            name: name.to_string(),
            value: value.map(str::to_string),
            source: source.to_string(),
        });
    }

    /// The entry `plane` holds for `name`, if any.
    pub fn entry(&self, plane: &str, name: &str) -> Option<&PlaneEntry> {
        self.entries
            .iter()
            .find(|entry| entry.plane == plane && entry.name == name)
    }

    /// Every variable name any plane mentions, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The chain for `name`: one row per plane in the set, lowest first (§10.2).
    pub fn chain(&self, name: &str) -> Vec<ChainRow> {
        let mut rows: Vec<ChainRow> = Vec::new();
        let mut current: Option<String> = None;
        // whether a plane *entry* below set the name (the `system` base row is the OS default,
        // not an entry: the first real entry above it is `+ added`, as §10.2's example shows)
        let mut exists = false;
        let mut last_setter: Option<usize> = None;
        for plane in &self.planes {
            let index = rows.len();
            let (value, state, source) = match self.entry(plane, name) {
                None => (
                    current.clone(),
                    ChainState::Inherited,
                    "inherited".to_string(),
                ),
                Some(entry) => match &entry.value {
                    None => {
                        exists = true;
                        current = None;
                        last_setter = Some(index);
                        (None, ChainState::Unset, entry.source.clone())
                    }
                    Some(value) => {
                        let same = current.as_deref() == Some(value.as_str());
                        let state = if plane == "system" && !exists {
                            // the OS base: a value with its source, shown as inherited
                            ChainState::Inherited
                        } else if same {
                            ChainState::Inherited
                        } else if !exists {
                            ChainState::Added
                        } else {
                            ChainState::Amended
                        };
                        current = Some(value.clone());
                        last_setter = Some(index);
                        if plane != "system" || exists {
                            exists = true;
                        }
                        (Some(value.clone()), state, entry.source.clone())
                    }
                },
            };
            rows.push(ChainRow {
                plane: plane.clone(),
                value,
                state,
                source,
                effective: false,
            });
        }
        if let Some(index) = last_setter {
            rows[index].effective = true;
        }
        rows
    }

    /// The effective value of `name` (what the process sees): `None` when unset or unknown.
    pub fn effective_value(&self, name: &str) -> Option<String> {
        let rows = self.chain(name);
        let effective = rows.iter().find(|row| row.effective)?;
        effective.value.clone()
    }

    /// The whole effective environment, sorted.
    pub fn effective_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for name in self.names() {
            if let Some(value) = self.effective_value(&name) {
                map.insert(name, value);
            }
        }
        map
    }

    /// The plane a row's value was inherited from: the nearest lower row that carries a value
    /// (with a real source, not `inherited`).
    pub fn inherited_from(&self, rows: &[ChainRow], index: usize) -> Option<String> {
        rows[..index]
            .iter()
            .rev()
            .find(|row| row.value.is_some() && row.source != "inherited")
            .map(|row| row.plane.clone())
    }

    /// The number of variables a plane holds entries for.
    pub fn plane_var_count(&self, plane: &str) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.plane == plane)
            .count()
    }
}

/// The precedence order of a plane name (unknown names — agents — sort after `shell`).
pub fn plane_order(name: &str) -> u8 {
    if let Some(plane) = Plane::parse(name) {
        return match plane {
            Plane::System => 0,
            Plane::UserLogin => 1,
            Plane::UserShell => 2,
            Plane::Program => 3,
            Plane::Daemon => 4,
            Plane::Shell => 5,
            Plane::Universal => 7,
            Plane::Session => 8,
        };
    }
    if name.starts_with("agent:") { 6 } else { 9 }
}
