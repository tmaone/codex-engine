//! The micro-pane engine (§21.6; D34; R48): rules are data (`when`/`show`/`title`/`dock`/`size`/
//! `ttl`/`refresh`/`priority`/`cooldown`/`suppress_when`), events arrive as facts, and the engine
//! applies the lifecycle rules (one pane per `(rule, subject)`, at most three docked, the oldest
//! un-pinned one yields, `ttl` on subject exit, pin / dismiss / suppress).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// The lifetime of a micro-pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ttl {
    /// Leaves when the subject ends (`on_subject_exit`).
    OnSubjectExit,
    /// A fixed lifetime.
    Seconds(u64),
    /// Manual: pinned until dismissed.
    Manual,
}

/// A micro-pane rule (the §21.6 `[[trigger]]` shape).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trigger {
    /// The rule id.
    pub id: &'static str,
    /// The predicate over the event facts (`when`); supports `fact`, `!fact`, `a && b`, `x in ['a','b']`.
    pub when: &'static str,
    /// The value template (`show`): `{fact}` substitutes a fact.
    pub show: &'static str,
    /// The title template.
    pub title: &'static str,
    /// The dock slot (`bottom-right`, …).
    pub dock: &'static str,
    /// The size (`40% x 8`).
    pub size: &'static str,
    /// The lifetime.
    pub ttl: Ttl,
    /// Refresh interval in seconds.
    pub refresh_secs: f32,
    /// Priority (higher survives the dock budget).
    pub priority: u8,
    /// Cooldown in seconds per `(rule, subject)`.
    pub cooldown_secs: u32,
    /// The suppression predicate (`name in ['codex','codexd']`).
    pub suppress_when: &'static str,
    /// The data source (cost class in the comment).
    pub source: &'static str,
}

/// The five built-in rules implemented in this order (rows of §21.6's table).
pub const BUILTINS: [Trigger; 5] = [
    Trigger {
        id: "ports.new_listener",
        when: "listener && has_listen_socket",
        show: "tcp :{port} pid {pid}",
        title: "ports · {name} ({pid})",
        dock: "bottom-right",
        size: "40% x 8",
        ttl: Ttl::OnSubjectExit,
        refresh_secs: 1.0,
        priority: 60,
        cooldown_secs: 30,
        suppress_when: "name in ['codex', 'codexd']",
        source: "lsof -nP -i -a -p PID (both) or /proc/PID/fd (p)",
    },
    Trigger {
        id: "proc.exit",
        when: "exited",
        show: "exit {status} · {duration}s · {stderr}",
        title: "exit · {job}",
        dock: "bottom-right",
        size: "40% x 8",
        ttl: Ttl::Seconds(60),
        refresh_secs: 0.0,
        priority: 70,
        cooldown_secs: 0,
        suppress_when: "",
        source: "our job table (µ)",
    },
    Trigger {
        id: "search.progress",
        when: "searching",
        show: "{tool}: {files} files · {matches} matches · {elapsed}s",
        title: "search · {tool}",
        dock: "bottom-right",
        size: "40% x 4",
        ttl: Ttl::OnSubjectExit,
        refresh_secs: 0.25,
        priority: 50,
        cooldown_secs: 0,
        suppress_when: "",
        source: "child statistics or our parser (p)",
    },
    Trigger {
        id: "git.state",
        when: "dirty",
        show: "{branch} +{staged} ~{unstaged} ?{untracked}",
        title: "git · {repo}",
        dock: "bottom-right",
        size: "40% x 6",
        ttl: Ttl::OnSubjectExit,
        refresh_secs: 5.0,
        priority: 55,
        cooldown_secs: 0,
        suppress_when: "",
        source: "git status --porcelain=v2 --branch (p)",
    },
    Trigger {
        id: "diff.pending",
        when: "staged && changes",
        show: "{changes} change(s) pending in {file}",
        title: "diff · {file}",
        dock: "bottom-right",
        size: "40% x 8",
        ttl: Ttl::Manual,
        refresh_secs: 0.0,
        priority: 80,
        cooldown_secs: 0,
        suppress_when: "",
        source: "the write gate plan (µ)",
    },
];

/// The other rules of §21.6's table, carried as data (no provider in this order).
pub const CARRIED_RULES: [&str; 7] = [
    "ports.conflict",
    "mount.io",
    "fs.busy",
    "proc.net",
    "disk.fill",
    "index.lag",
    "watch.changed",
];

/// The maximum docked micro-panes (§21.6 `max_docked`).
pub const MAX_DOCKED: usize = 3;

/// One event: a bag of facts the rules' `when`/`show`/`title` read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The facts.
    pub map: BTreeMap<String, String>,
}

impl Facts {
    /// Empty facts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a fact.
    pub fn set(mut self, key: &str, value: impl Into<String>) -> Self {
        self.map.insert(key.to_string(), value.into());
        self
    }

    /// A fact as a string.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }

    /// Whether the fact is present and not `"false"`/`""`.
    pub fn truthy(&self, key: &str) -> bool {
        !matches!(self.get(key), None | Some("") | Some("false"))
    }
}

/// A docked micro-pane instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicroPane {
    /// The rule that spawned it.
    pub rule: &'static str,
    /// The subject key (one pane per `(rule, subject)`).
    pub subject: String,
    /// The rendered title.
    pub title: String,
    /// The rendered body lines.
    pub body: String,
    /// The rule's ttl.
    pub ttl: Ttl,
    /// Pinned (`p`) converts it to a normal pane: it stays until dismissed.
    pub pinned: bool,
    /// Priority.
    pub priority: u8,
    /// Born and last-updated instants.
    pub born: Instant,
    pub updated: Instant,
    /// Whether the pane's data is partial (permission honesty: header says `partial`).
    pub partial: bool,
}

/// The engine: the rules, the dock and the suppression state.
#[derive(Debug, Clone)]
pub struct Engine {
    pub rules: Vec<Trigger>,
    /// The docked panes, oldest first.
    pub panes: Vec<MicroPane>,
    /// Rules suppressed for the session (`D`).
    pub suppressed_rules: BTreeSet<String>,
    /// `(rule, subject)` dismissed for the session (`d`).
    pub dismissed: BTreeSet<(String, String)>,
    /// Last spawn per `(rule, subject)` for the cooldown.
    last_spawn: HashMap<(String, String), Instant>,
    /// The dock budget.
    pub max_docked: usize,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// The engine with the five built-in rules.
    pub fn new() -> Self {
        Self {
            rules: BUILTINS.to_vec(),
            panes: Vec::new(),
            suppressed_rules: BTreeSet::new(),
            dismissed: BTreeSet::new(),
            last_spawn: HashMap::new(),
            max_docked: MAX_DOCKED,
        }
    }

    /// The engine with explicit rules (fixtures).
    pub fn with_rules(rules: Vec<Trigger>) -> Self {
        Self {
            rules,
            ..Self::new()
        }
    }

    /// Apply an event's facts at `now`. Returns the index of the pane that fired or updated.
    ///
    /// The subject key comes from the facts: `subject` when set, else the first of `pid`,
    /// `job`, `repo`, `file`, `tool`.
    pub fn on_event(&mut self, facts: &Facts, now: Instant) -> Option<usize> {
        let subject = facts
            .get("subject")
            .map(str::to_string)
            .or_else(|| {
                ["pid", "job", "repo", "file", "tool"]
                    .iter()
                    .find_map(|key| facts.get(key).map(str::to_string))
            })
            .unwrap_or_default();
        let mut fired: Option<usize> = None;
        for rule in self.rules.clone() {
            if self.suppressed_rules.contains(rule.id) {
                continue;
            }
            if self
                .dismissed
                .contains(&(rule.id.to_string(), subject.clone()))
            {
                continue;
            }
            if !eval(rule.when, facts) || eval(rule.suppress_when, facts) {
                continue;
            }
            let key = (rule.id.to_string(), subject.clone());
            if let Some(last) = self.last_spawn.get(&key)
                && rule.cooldown_secs > 0
                && now.duration_since(*last) < Duration::from_secs(u64::from(rule.cooldown_secs))
                && !self
                    .panes
                    .iter()
                    .any(|pane| pane.rule == rule.id && pane.subject == subject)
            {
                continue;
            }
            let title = template(rule.title, facts);
            let body = template(rule.show, facts);
            let partial = facts.get("partial") == Some("true");
            if let Some(index) = self
                .panes
                .iter()
                .position(|pane| pane.rule == rule.id && pane.subject == subject)
            {
                let pane = &mut self.panes[index];
                pane.title = title;
                pane.body = body;
                pane.updated = now;
                pane.partial = partial;
                fired = Some(index);
                continue;
            }
            // dock budget: the oldest un-pinned pane yields when a new higher-priority one lands
            if self.panes.len() >= self.max_docked {
                let victim = self
                    .panes
                    .iter()
                    .enumerate()
                    .filter(|(_, pane)| !pane.pinned)
                    .min_by_key(|(index, pane)| (pane.priority, *index))
                    .map(|(index, _)| index);
                match victim {
                    Some(index) if self.panes[index].priority <= rule.priority => {
                        self.panes.remove(index);
                    }
                    _ => continue,
                }
            }
            self.last_spawn.insert(key, now);
            self.panes.push(MicroPane {
                rule: rule.id,
                subject: subject.clone(),
                title,
                body,
                ttl: rule.ttl,
                pinned: rule.ttl == Ttl::Manual,
                priority: rule.priority,
                born: now,
                updated: now,
                partial,
            });
            fired = Some(self.panes.len() - 1);
        }
        fired
    }

    /// Pin the pane at `index` (converts it to a normal pane: ttl no longer expires it).
    pub fn pin(&mut self, index: usize) {
        if let Some(pane) = self.panes.get_mut(index) {
            pane.pinned = true;
        }
    }

    /// Dismiss the pane at `index` and suppress its rule for that subject for the session.
    pub fn dismiss(&mut self, index: usize) {
        if index < self.panes.len() {
            let pane = self.panes.remove(index);
            self.dismissed.insert((pane.rule.to_string(), pane.subject));
        }
    }

    /// Suppress a rule entirely for the session (`D`).
    pub fn suppress_rule(&mut self, rule_id: &str) {
        self.suppressed_rules.insert(rule_id.to_string());
        self.panes.retain(|pane| pane.rule != rule_id);
    }

    /// The subject ended (process exited, search finished): drop panes with `on_subject_exit`.
    pub fn on_subject_exit(&mut self, subject: &str) {
        self.panes.retain(|pane| {
            pane.subject != subject || pane.pinned || pane.ttl != Ttl::OnSubjectExit
        });
    }

    /// Expire time-limited panes at `now` (un-pinned only).
    pub fn tick(&mut self, now: Instant) {
        self.panes.retain(|pane| {
            if pane.pinned {
                return true;
            }
            match pane.ttl {
                Ttl::Seconds(seconds) => {
                    now.duration_since(pane.born) < Duration::from_secs(seconds)
                }
                Ttl::OnSubjectExit | Ttl::Manual => true,
            }
        });
    }
}

/// Evaluate a `when`/`suppress_when` clause over facts: atoms (`fact`), `!fact`, `a && b`, and
/// `x in ['a', 'b']`. An empty clause is false.
pub fn eval(clause: &str, facts: &Facts) -> bool {
    let clause = clause.trim();
    if clause.is_empty() {
        return false;
    }
    for part in clause.split("&&") {
        let part = part.trim();
        if !eval_atom(part, facts) {
            return false;
        }
    }
    true
}

fn eval_atom(atom: &str, facts: &Facts) -> bool {
    let atom = atom.trim();
    if let Some(rest) = atom.strip_prefix('!') {
        return !eval_atom(rest, facts);
    }
    if let Some((left, right)) = atom.split_once(" in ") {
        let key = left.trim();
        let list = right.trim();
        let list = list
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .unwrap_or(list);
        let value = facts.get(key).unwrap_or("");
        return list
            .split(',')
            .map(|item| item.trim().trim_matches('\'').trim_matches('"'))
            .any(|item| item == value);
    }
    facts.truthy(atom)
}

/// Substitute `{fact}` placeholders in a template; an absent fact becomes `?`.
pub fn template(text: &str, facts: &Facts) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' {
            let mut key = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '}' {
                    closed = true;
                    break;
                }
                key.push(next);
            }
            if closed {
                out.push_str(facts.get(key.trim()).unwrap_or("?"));
            } else {
                out.push('{');
                out.push_str(&key);
            }
        } else {
            out.push(ch);
        }
    }
    out
}
