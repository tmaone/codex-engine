//! The plane view (§10.6; R96–R99, R103, R104): sidebar of planes + definitions, the grouped
//! variable tree, the chain block (`env.TMPDIR@chain`), the discovery cards (`bin.rg.env`) and
//! the edit modal that stages an edit and saves it through the write gate.

use std::path::{Path, PathBuf};

use codex_graph::env_card::CardStore;
use codex_graph::planes::PlaneSet;
use codex_proto::DataValue;

use crate::keys::{Code, Key, Mods};

/// Groups in the sidebar/tree order (§10.6).
pub const GROUPS: &[&str] = &[
    "path & temp",
    "identity",
    "locale",
    "XDG",
    "SSH/agent",
    "proxy/network",
    "package managers",
    "toolchains",
    "editor & pager",
    "terminal",
    "secrets",
    "other",
];

/// The group a variable belongs to (§10.6's example groups; `SECRET` last).
pub fn group_of(name: &str) -> &'static str {
    if is_secret_name(name) {
        return "secrets";
    }
    match name {
        "PATH" | "TMPDIR" | "TMP" | "TEMP" | "TEMPDIR" | "PWD" => "path & temp",
        "USER" | "LOGNAME" | "HOME" | "SHELL" | "HOSTNAME" => "identity",
        "LANG" | "LANGUAGE" | "LC_ALL" | "LC_CTYPE" | "LC_MESSAGES" | "LC_TIME" | "LC_COLLATE"
        | "LC_NUMERIC" | "LC_MONETARY" => "locale",
        _ if name.starts_with("XDG_") => "XDG",
        _ if name.starts_with("SSH_") => "SSH/agent",
        "HTTP_PROXY" | "HTTPS_PROXY" | "ALL_PROXY" | "NO_PROXY" | "http_proxy" | "https_proxy"
        | "all_proxy" | "no_proxy" => "proxy/network",
        _ if name.starts_with("HOMEBREW_")
            || name.starts_with("NPM_CONFIG_")
            || name.starts_with("PIP_")
            || name.starts_with("GEM_") =>
        {
            "package managers"
        }
        "CARGO_HOME" | "RUSTUP_HOME" | "CARGO_TARGET_DIR" | "GOPATH" | "GOROOT" | "NVM_DIR"
        | "PYENV_ROOT" | "JAVA_HOME" | "GEM_HOME" => "toolchains",
        "EDITOR" | "VISUAL" | "PAGER" | "LESS" | "MANPAGER" | "LESSOPEN" => "editor & pager",
        "TERM"
        | "COLORTERM"
        | "TERM_PROGRAM"
        | "TERM_PROGRAM_VERSION"
        | "TERM_SESSION_ID"
        | "TMUX"
        | "TMUX_PANE"
        | "ZELLIJ"
        | "KITTY_WINDOW_ID" => "terminal",
        _ => "other",
    }
}

/// Whether a variable name is a credential (R103: masked everywhere: view, echo, journal).
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.ends_with("_TOKEN")
        || upper.ends_with("_SECRET")
        || upper.ends_with("_PASSWORD")
        || upper.ends_with("_PASSWD")
        || upper.ends_with("_KEY")
        || upper.ends_with("_API_KEY")
        || upper.contains("SECRET")
        || upper == "GITHUB_TOKEN"
        || upper == "OPENAI_API_KEY"
        || upper == "AWS_SECRET_ACCESS_KEY"
}

/// The masked stand-in a secret value shows in the view (R103).
pub const MASK: &str = "••••••";

/// The sidebar row kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A configuration plane.
    Env,
    /// A per-binary discovery card (`bin.rg`), under definitions.
    Bin,
}

/// One sidebar row: a plane or a definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneRow {
    /// The plane id (`system`, `user-login`, `user-shell`, `program`, `daemon`, `agent:claude`,
    /// `shell`, `universal`, `session`) or the binary name for a definition.
    pub id: String,
    /// What the sidebar prints (`program`, `agent:claude`, `bin:rg`).
    pub label: String,
    /// The one-line detail (source file / mechanism).
    pub detail: String,
    /// Whether the plane is read-only.
    pub read_only: bool,
    /// The number of variables the plane holds entries for (or vars a card documents).
    pub vars: usize,
    /// Plane or definition.
    pub kind: RowKind,
}

/// One variable row of the main pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarRow {
    /// The variable name.
    pub name: String,
    /// Its group.
    pub group: &'static str,
    /// The shown value (`(unset)` when there is none, masked for a secret).
    pub value: String,
    /// The row mark (`●`, `+`, `~`, `←`, `✕`).
    pub mark: &'static str,
    /// The row state word.
    pub state: &'static str,
    /// The plane the value is inherited from.
    pub from: Option<String>,
    /// Whether the value is masked.
    pub secret: bool,
}

/// One line of the main pane's tree: a group header or a variable row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeItem {
    /// A group heading (`▾ path & temp (3)`); `folded` hides the rows below it.
    Group {
        /// The group name.
        name: &'static str,
        /// Number of rows in the group.
        count: usize,
        /// Whether the group is folded.
        folded: bool,
    },
    /// A variable row.
    Var(VarRow),
}

/// The edit modal for one variable of the selected plane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneEdit {
    /// The variable being edited.
    pub var: String,
    /// The plane it is edited on.
    pub plane: String,
    /// The file the write gate targets (`<config dir>/config.toml` for the program plane).
    pub file: PathBuf,
    /// The current value (masked for a secret).
    pub before: String,
    /// The text being typed.
    pub after: String,
    /// Whether the value is masked before display.
    pub secret: bool,
    /// A refusal from the last save attempt (the gate's error), shown in the modal.
    pub refusal: Option<String>,
    /// Whether the user confirmed the outside-root write (`Ctrl+Y`).
    pub consent: bool,
}

/// One staged plane edit: the value and the gate cell (`root.env.<VAR>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedPlaneEdit {
    /// The variable name.
    pub var: String,
    /// The plane.
    pub plane: String,
    /// The file to edit.
    pub file: PathBuf,
    /// The gate cell inside the file (`root.env.TMPDIR`).
    pub cell: String,
    /// The value to write (`(unset)` stages the gate's remove op).
    pub value: String,
    /// The value before the edit: the removed word for an unset (the shell adapters remove the
    /// value's own word), `None` when unknown.
    pub before: Option<String>,
}

/// What a key did in the plane view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanAction {
    /// Nothing (the key was consumed or ignored).
    None,
    /// An edit was staged (the value is held for the save).
    Stage(StagedPlaneEdit),
    /// `Ctrl+S`: commit the staged edits through the gate.
    Save,
    /// The edit modal was cancelled.
    Cancel,
    /// Show a line in the view's message row.
    Message(String),
}

/// Which pane of the viewport has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanFocus {
    /// The sidebar (planes + definitions).
    Sidebar,
    /// The variable tree.
    Vars,
}

/// The plane view state (§10.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanView {
    /// The planes and their entries.
    pub set: PlaneSet,
    /// The discovery cards.
    pub cards: CardStore,
    /// The sidebar rows: the planes then the definitions.
    pub rows: Vec<PlaneRow>,
    /// The selected sidebar row.
    pub selected: usize,
    /// The focused pane.
    pub focus: PlanFocus,
    /// The cursor in the variable tree (an index into [`PlanView::tree_items`]).
    pub cursor: usize,
    /// Folded groups.
    pub folded: Vec<String>,
    /// The open chain block: a variable name, or `bin:<name>` for a card.
    pub chain_open: Option<String>,
    /// The open edit modal.
    pub edit: Option<PlaneEdit>,
    /// The staged edits waiting for `Ctrl+S`.
    pub staged: Vec<StagedPlaneEdit>,
    /// The message row.
    pub message: Option<String>,
    /// ASCII glyphs.
    pub ascii: bool,
    /// The write-gate root (the codex config directory).
    pub root: PathBuf,
    /// The program plane's config file (`<root>/config.toml`).
    pub config_path: PathBuf,
}

impl PlanView {
    /// Build a view over `set` and `cards`; `root` is the write-gate root, `config_path` the
    /// program plane's TOML file.
    pub fn new(set: PlaneSet, cards: CardStore, root: PathBuf, config_path: PathBuf) -> Self {
        let mut view = Self {
            set,
            cards,
            rows: Vec::new(),
            selected: 0,
            focus: PlanFocus::Sidebar,
            cursor: 0,
            folded: Vec::new(),
            chain_open: None,
            edit: None,
            staged: Vec::new(),
            message: None,
            ascii: false,
            root,
            config_path,
        };
        view.reload();
        view
    }

    /// A view over the process environment: the `system` plane holds what the process was given
    /// (read-only observation), `program` inherits it.
    pub fn from_process_env(cards: CardStore, root: PathBuf, config_path: PathBuf) -> Self {
        let mut set = PlaneSet::new();
        set.ensure_plane("system");
        set.ensure_plane("program");
        let mut names: Vec<(String, String)> = std::env::vars().collect();
        names.sort();
        for (name, value) in names {
            set.add("system", &name, Some(&value), "process env");
        }
        Self::new(set, cards, root, config_path)
    }

    /// Rebuild the sidebar rows from the set and the cards.
    pub fn reload(&mut self) {
        let mut rows: Vec<PlaneRow> = Vec::new();
        for plane in &self.set.planes {
            if plane.starts_with("bin:") {
                continue;
            }
            let (detail, read_only) = match plane.as_str() {
                "system" => ("confstr / launchd defaults", true),
                "user-login" => ("launchctl domain dict", true),
                "user-shell" => ("~/.config/fish/config.fish", false),
                "program" => ("~/.config/codex/config.toml", false),
                "daemon" => ("codexd env", true),
                "shell" => ("tool shell", false),
                "universal" => ("universal flags", false),
                "session" => ("session (`let`)", false),
                _ if plane.starts_with("agent:") => ("scoped env file", false),
                _ => ("", false),
            };
            rows.push(PlaneRow {
                id: plane.clone(),
                label: plane.clone(),
                detail: detail.to_string(),
                read_only,
                vars: self.set.plane_var_count(plane),
                kind: RowKind::Env,
            });
        }
        for (binary, card) in &self.cards.cards {
            rows.push(PlaneRow {
                id: binary.clone(),
                label: format!("bin:{binary}"),
                detail: card
                    .tier()
                    .map(|tier| tier.name().to_string())
                    .unwrap_or_default(),
                read_only: true,
                vars: card.vars.len(),
                kind: RowKind::Bin,
            });
        }
        self.rows = rows;
        if self.selected >= self.rows.len() {
            self.selected = self.rows.len().saturating_sub(1);
        }
    }

    /// The selected sidebar row.
    pub fn selected_row(&self) -> Option<&PlaneRow> {
        self.rows.get(self.selected)
    }

    /// Whether the selected row is an env plane (not a definition).
    pub fn selected_env_plane(&self) -> Option<String> {
        let row = self.selected_row()?;
        (row.kind == RowKind::Env).then(|| row.id.clone())
    }

    /// The variables of the selected env plane as tree rows, grouped in [`GROUPS`] order.
    pub fn var_rows(&self) -> Vec<VarRow> {
        let Some(plane) = self.selected_env_plane() else {
            return Vec::new();
        };
        let mut rows: Vec<VarRow> = Vec::new();
        for name in self.set.names() {
            let chain = self.set.chain(&name);
            let Some(index) = chain.iter().position(|row| row.plane == plane) else {
                continue;
            };
            let row = &chain[index];
            let secret = is_secret_name(&name);
            let value = match &row.value {
                _ if secret && row.value.is_some() => MASK.to_string(),
                Some(value) => value.clone(),
                None => "(unset)".to_string(),
            };
            let mark = if self.ascii {
                row.mark_ascii()
            } else {
                row.mark()
            };
            let from = self.set.inherited_from(&chain, index);
            rows.push(VarRow {
                name: name.clone(),
                group: group_of(&name),
                value,
                mark,
                state: row.state.name(),
                from,
                secret,
            });
        }
        rows.sort_by_key(|row| {
            let group_index = GROUPS
                .iter()
                .position(|group| *group == row.group)
                .unwrap_or(GROUPS.len());
            (group_index, row.name.clone())
        });
        rows
    }

    /// The main pane's tree: group headers interleaved with the variable rows (folded groups
    /// hide their rows).
    pub fn tree_items(&self) -> Vec<TreeItem> {
        let mut items: Vec<TreeItem> = Vec::new();
        let mut last_group: Option<&'static str> = None;
        let mut count = 0usize;
        let mut pending: Vec<VarRow> = Vec::new();
        let flush = |items: &mut Vec<TreeItem>,
                     group: Option<&'static str>,
                     count: usize,
                     pending: &mut Vec<VarRow>,
                     folded: &[String]| {
            if let Some(group) = group {
                let is_folded = folded.iter().any(|name| name == group);
                items.push(TreeItem::Group {
                    name: group,
                    count,
                    folded: is_folded,
                });
                if !is_folded {
                    items.extend(pending.drain(..).map(TreeItem::Var));
                } else {
                    pending.clear();
                }
            }
        };
        for row in self.var_rows() {
            if last_group != Some(row.group) {
                flush(&mut items, last_group, count, &mut pending, &self.folded);
                last_group = Some(row.group);
                count = 0;
            }
            count += 1;
            pending.push(row);
        }
        flush(&mut items, last_group, count, &mut pending, &self.folded);
        items
    }

    /// The variable currently under the cursor, when the cursor is on a variable row.
    pub fn cursor_var(&self) -> Option<VarRow> {
        match self.tree_items().into_iter().nth(self.cursor) {
            Some(TreeItem::Var(row)) => Some(row),
            _ => None,
        }
    }

    /// The sidebar text: one line per row, the selected row marked with `›`.
    pub fn sidebar_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut definitions_started = false;
        for (index, row) in self.rows.iter().enumerate() {
            if row.kind == RowKind::Bin && !definitions_started {
                definitions_started = true;
                lines.push("definitions".to_string());
            }
            let cursor = if index == self.selected && self.focus == PlanFocus::Sidebar {
                "›"
            } else {
                " "
            };
            let lock = if row.kind == RowKind::Env && row.read_only {
                "ro"
            } else {
                "  "
            };
            lines.push(format!(
                "{cursor} {:<14} {lock} {:>2}  {}",
                row.label, row.vars, row.detail
            ));
        }
        lines
    }

    /// The main pane's header line for the selected row.
    pub fn main_header(&self) -> String {
        match self.selected_row() {
            Some(row) if row.kind == RowKind::Bin => {
                format!("bin.{} · {} vars · tier {}", row.id, row.vars, row.detail)
            }
            Some(row) => format!(
                "{} plane · {} variables · {}",
                row.label, row.vars, row.detail
            ),
            None => "no plane".to_string(),
        }
    }

    /// The main pane's lines: the header, then the tree (or the card), then any chain/edit block.
    pub fn main_lines(&self) -> Vec<String> {
        let mut lines = vec![self.main_header()];
        match self.selected_row().map(|row| row.kind) {
            Some(RowKind::Bin) => {
                if let Some(row) = self.selected_row() {
                    lines.extend(self.cards.lines(&row.id));
                }
            }
            _ => {
                let tree = self.tree_items();
                for item in tree.iter() {
                    match item {
                        TreeItem::Group {
                            name,
                            count,
                            folded,
                        } => {
                            let marker = if *folded { "›" } else { "▾" };
                            lines.push(format!("{marker} {name} ({count})"));
                        }
                        TreeItem::Var(row) => {
                            let cursor =
                                if self.focus == PlanFocus::Vars && self.cursor_is(item, &tree) {
                                    "›"
                                } else {
                                    " "
                                };
                            let from = row
                                .from
                                .as_deref()
                                .map(|plane| format!("  ← {plane}"))
                                .unwrap_or_default();
                            lines.push(format!(
                                "{cursor} {} {:<9} {:<16} {:<24} {}{}",
                                row.mark, row.state, row.name, row.value, row.group, from
                            ));
                        }
                    }
                }
            }
        }
        if let Some(chain) = &self.chain_open {
            lines.push(String::new());
            lines.extend(self.chain_block(chain));
        }
        if let Some(edit) = &self.edit {
            lines.push(String::new());
            lines.extend(self.edit_lines(edit));
        }
        if let Some(message) = &self.message {
            lines.push(String::new());
            lines.push(format!("  {message}"));
        }
        lines
    }

    fn cursor_is(&self, item: &TreeItem, tree: &[TreeItem]) -> bool {
        tree.get(self.cursor)
            .map(|current| current == item)
            .unwrap_or(false)
    }

    /// The chain block for a variable (`env.TMPDIR@chain`, §10.2) or a card (`bin:<name>`).
    pub fn chain_block(&self, key: &str) -> Vec<String> {
        if let Some(binary) = key.strip_prefix("bin:") {
            let mut lines = vec![format!("bin.{binary}.env · discovery card")];
            lines.extend(self.cards.lines(binary));
            return lines;
        }
        let chain = self.set.chain(key);
        let effective = chain
            .iter()
            .find(|row| row.effective)
            .and_then(|row| row.value.clone());
        let mut lines = vec![format!(
            "env.{key}@chain · {} rows · effective {}",
            chain.len(),
            match effective {
                Some(value) => {
                    if is_secret_name(key) {
                        MASK.to_string()
                    } else {
                        value
                    }
                }
                None => "(unset)".to_string(),
            }
        )];
        for row in &chain {
            let mut line = row.line(self.ascii);
            if row.effective && self.ascii {
                line.push_str("  (effective)");
            } else if row.effective {
                line.push_str("  ← effective");
            }
            lines.push(line);
        }
        lines
    }

    /// The edit modal's lines: before/after columns, the file and the gate state.
    pub fn edit_lines(&self, edit: &PlaneEdit) -> Vec<String> {
        let mut lines = vec![format!(
            "edit {} · {} plane · {}",
            edit.var,
            edit.plane,
            edit.file.display()
        )];
        lines.push(format!("  before  {:<28} (current)", edit.before));
        lines.push(format!(
            "  after   {:<28} {}",
            if edit.after.is_empty() {
                "(typing)".to_string()
            } else if edit.secret {
                MASK.to_string()
            } else {
                edit.after.clone()
            },
            if edit.after == edit.before {
                "● unchanged"
            } else {
                "~ changed"
            }
        ));
        lines.push(format!(
            "  file    {}  (write gate root: {})",
            edit.file.display(),
            self.root.display()
        ));
        if let Some(refusal) = &edit.refusal {
            lines.push(format!("  ✕ refused: {refusal}"));
            lines.push(
                "  Enter stages · Ctrl+Y consents to the outside-root write · Esc cancels"
                    .to_string(),
            );
        } else {
            lines.push(
                "  ● unchanged  ~ changed  ✕ unset — Enter stages · Ctrl+S saves · Esc cancels"
                    .to_string(),
            );
        }
        lines
    }

    /// The full body of the plane view at `width` columns: the sidebar column (or the single
    /// list below the viewport threshold) plus the main pane.
    pub fn view_lines(&self, width: usize) -> Vec<String> {
        let main = self.main_lines();
        let sidebar = self.sidebar_lines();
        if width < 80 {
            let mut lines = sidebar;
            lines.push(String::new());
            lines.extend(main);
            return lines;
        }
        let column = 30usize.min(width / 3);
        let rows = main.len().max(sidebar.len());
        let mut lines = Vec::with_capacity(rows);
        for index in 0..rows {
            let left = sidebar.get(index).cloned().unwrap_or_default();
            let right = main.get(index).cloned().unwrap_or_default();
            let left = if left.chars().count() > column {
                left.chars().take(column).collect::<String>()
            } else {
                left
            };
            let pad = column.saturating_sub(left.chars().count());
            lines.push(format!("{left}{} │ {right}", " ".repeat(pad)));
        }
        lines
    }

    /// Build the edit modal for the variable under the cursor (writable planes only).
    pub fn open_edit(&mut self) -> PlanAction {
        let Some(row) = self.selected_row().cloned() else {
            return PlanAction::None;
        };
        if row.kind != RowKind::Env {
            return PlanAction::Message(format!("bin:{} is a definition — read-only", row.id));
        }
        if row.read_only {
            return PlanAction::Message(format!(
                "{} is read-only ({}) — edit the program or user-shell plane",
                row.label, row.detail
            ));
        }
        let Some(var) = self.cursor_var() else {
            return PlanAction::None;
        };
        let file = if row.id == "program" {
            self.config_path.clone()
        } else if row.id == "user-shell" {
            self.root.join("config.fish")
        } else {
            self.root.join("config.toml")
        };
        let before = var.value.clone();
        self.edit = Some(PlaneEdit {
            var: var.name.clone(),
            plane: row.id.clone(),
            file,
            before: before.clone(),
            after: before,
            secret: var.secret,
            refusal: None,
            consent: false,
        });
        self.chain_open = None;
        PlanAction::None
    }

    /// Handle one key; see [`PlanAction`].
    pub fn handle_key(&mut self, key: &Key) -> PlanAction {
        if self.edit.is_some() {
            return self.handle_edit_key(key);
        }
        // `Ctrl+S` commits the staged edits from anywhere in the view; `Esc` drops them
        if key.mods.ctrl && matches!(key.code, Code::Char('s')) && !self.staged.is_empty() {
            return PlanAction::Save;
        }
        if matches!(key.code, Code::Esc) && !self.staged.is_empty() {
            self.staged.clear();
            self.message = Some("staged edits dropped".to_string());
            return PlanAction::Cancel;
        }
        if self.chain_open.is_some() {
            match key.code {
                Code::Esc | Code::Char('d') | Code::Enter => {
                    self.chain_open = None;
                    return PlanAction::Message("chain closed".to_string());
                }
                _ => return PlanAction::None,
            }
        }
        match self.focus {
            PlanFocus::Sidebar => match key.code {
                Code::Down | Code::Char('j') => {
                    if !self.rows.is_empty() {
                        self.selected = (self.selected + 1) % self.rows.len();
                    }
                    PlanAction::None
                }
                Code::Up | Code::Char('k') => {
                    if !self.rows.is_empty() {
                        self.selected = (self.selected + self.rows.len() - 1) % self.rows.len();
                    }
                    PlanAction::None
                }
                Code::Tab | Code::Right => {
                    self.focus = PlanFocus::Vars;
                    self.cursor = 0;
                    PlanAction::None
                }
                Code::Enter | Code::Char(' ') => {
                    if let Some(row) = self.selected_row().cloned() {
                        if row.kind == RowKind::Bin {
                            self.chain_open = Some(format!("bin:{}", row.id));
                            PlanAction::Message(format!("card bin.{}", row.id))
                        } else {
                            self.focus = PlanFocus::Vars;
                            self.cursor = 0;
                            PlanAction::None
                        }
                    } else {
                        PlanAction::None
                    }
                }
                _ => PlanAction::None,
            },
            PlanFocus::Vars => match key.code {
                Code::Up | Code::Char('k') => {
                    let items = self.tree_items();
                    let mut index = self.cursor;
                    while index > 0 {
                        index -= 1;
                        if matches!(items.get(index), Some(TreeItem::Var(_))) {
                            self.cursor = index;
                            break;
                        }
                    }
                    PlanAction::None
                }
                Code::Down | Code::Char('j') => {
                    let items = self.tree_items();
                    let mut index = self.cursor;
                    while index + 1 < items.len() {
                        index += 1;
                        if matches!(items.get(index), Some(TreeItem::Var(_))) {
                            self.cursor = index;
                            break;
                        }
                    }
                    PlanAction::None
                }
                Code::Tab | Code::Left => {
                    self.focus = PlanFocus::Sidebar;
                    PlanAction::None
                }
                Code::Char(' ') => {
                    // Space folds the group of the row under the cursor (or of a group header)
                    let group = match self.tree_items().get(self.cursor) {
                        Some(TreeItem::Var(row)) => Some(row.group),
                        Some(TreeItem::Group { name, .. }) => Some(*name),
                        None => None,
                    };
                    if let Some(group) = group {
                        if let Some(position) = self.folded.iter().position(|name| *name == group) {
                            self.folded.remove(position);
                        } else {
                            self.folded.push(group.to_string());
                        }
                        // keep the cursor on something visible: the group header when it just
                        // folded, the first row of the group when it just unfolded
                        if let Some(index) = self.tree_items().iter().position(
                            |item| matches!(item, TreeItem::Group { name, .. } if *name == group),
                        ) {
                            self.cursor = index;
                        }
                    }
                    PlanAction::None
                }
                Code::Enter => self.open_edit(),
                Code::Char('d') => {
                    if let Some(row) = self.cursor_var() {
                        let name = row.name.clone();
                        self.chain_open = Some(name.clone());
                        PlanAction::Message(format!("env.{name}@chain"))
                    } else {
                        PlanAction::None
                    }
                }
                Code::Esc => {
                    self.focus = PlanFocus::Sidebar;
                    PlanAction::None
                }
                _ => PlanAction::None,
            },
        }
    }

    fn handle_edit_key(&mut self, key: &Key) -> PlanAction {
        let ctrl = key.mods.ctrl;
        let Some(edit) = self.edit.as_mut() else {
            return PlanAction::None;
        };
        match key.code {
            Code::Esc => {
                self.edit = None;
                PlanAction::Cancel
            }
            Code::Char('u') if ctrl => {
                edit.after = "(unset)".to_string();
                PlanAction::Message(format!(
                    "unset staged for env.{}@{} — Enter stages the remove, Ctrl+S saves",
                    edit.var, edit.plane
                ))
            }
            Code::Enter => {
                let edit = self.edit.take().expect("edit modal is open");
                // the gate cell is the file's own vocabulary: a fish file addresses variables as
                // `root.NAME`; the other planes keep the `root.env.NAME` cell (T182)
                let cell = if edit.file.extension().is_some_and(|ext| ext == "fish") {
                    format!("root.{}", edit.var)
                } else {
                    format!("root.env.{}", edit.var)
                };
                let staged = StagedPlaneEdit {
                    var: edit.var.clone(),
                    plane: edit.plane.clone(),
                    file: edit.file.clone(),
                    cell,
                    value: edit.after.clone(),
                    before: Some(edit.before.clone()),
                };
                self.staged.push(staged.clone());
                self.message = Some(format!(
                    "staged env.{}@{} = {} · {} edit(s) pending · Ctrl+S saves, Esc cancels",
                    edit.var,
                    edit.plane,
                    if edit.secret {
                        MASK.to_string()
                    } else {
                        edit.after.clone()
                    },
                    self.staged.len()
                ));
                PlanAction::Stage(staged)
            }
            Code::Char('s') if ctrl => PlanAction::Save,
            Code::Char('y') if ctrl => {
                edit.consent = true;
                if let Some(edit) = self.edit.clone() {
                    return PlanAction::Message(format!(
                        "consent recorded for an outside-root write to {} — Ctrl+S saves",
                        edit.file.display()
                    ));
                }
                PlanAction::None
            }
            Code::Backspace => {
                edit.after.pop();
                PlanAction::None
            }
            Code::Char(c) if !ctrl => {
                if edit.after == "(unset)" || edit.after == MASK {
                    edit.after.clear();
                }
                edit.after.push(c);
                PlanAction::None
            }
            _ => PlanAction::None,
        }
    }
}

/// Commit the staged plane edits through the write gate (§10.6; M1 gate only): `plan_write` then
/// `commit_request`. `root` is the allowed tree; `allow_outside` is the consent for a target
/// outside it (the refusal `E_UNSAFE_PATH` is what asks for it).
pub fn save_staged(
    root: &Path,
    staged: &[StagedPlaneEdit],
    allow_outside: bool,
    who: &str,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for edit in staged {
        let cell = codex_proto::parse_path(&edit.cell).map_err(|error| format!("{error:?}"))?;
        let target = codex_write::WriteTarget::new(edit.file.clone(), cell);
        let options = codex_write::PlanOptions::new(root).with_allow_outside_state(allow_outside);
        // `(unset)` stages the gate's remove op (T179 `Op::SetRemove`), not an empty string
        let unset = edit.value == "(unset)";
        let (op, value, verb) = if unset {
            // the gate's remove op takes one string word: the shell adapters remove that word
            // (the variable's current value), so the unset carries the `before` value
            (
                codex_write::Op::SetRemove,
                DataValue::Str(edit.before.clone().unwrap_or_default()),
                "unset",
            )
        } else {
            (
                codex_write::Op::Set,
                DataValue::Str(edit.value.clone()),
                "set",
            )
        };
        let plan = codex_write::plan_write(&target, op, &value, &options)
            .map_err(|error| describe(&error))?;
        let request = codex_write::CommitRequest::from_plan(&plan, verb);
        let state =
            codex_write::StateDir::at(root.join(".codex-state")).map_err(|e| describe(&e))?;
        let commit_options = codex_write::CommitOptions::new(state, who, 0);
        codex_write::commit_request(&request, &commit_options).map_err(|error| describe(&error))?;
        written.push(edit.file.clone());
    }
    Ok(written)
}

/// A one-line description of a gate error: its code and message.
fn describe(error: &codex_proto::CodexError) -> String {
    let payload = error.to_payload();
    format!("{:?}: {}", payload.code, payload.message)
}

/// Whether a key is a plain key the plane view may take (not an Alt chord and not a Ctrl chord
/// other than the two the edit modal uses: `Ctrl+S` save, `Ctrl+Y` consent).
pub fn is_plan_key(key: &Key) -> bool {
    !key.mods.alt && (!key.mods.ctrl || matches!(key.code, Code::Char('s') | Code::Char('y')))
}

/// Unused-looking guard so the mods type is referenced in docs and future chord checks.
pub fn has_ctrl(mods: Mods) -> bool {
    mods.ctrl
}
