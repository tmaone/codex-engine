//! The `shell` domain resolver — the §7.8 worked example: `shell.default`, `shell.os_default`
//! and the `shell.valid` declaration set.
//!
//! Layers for `shell.default`: `os_default` (`/bin/zsh` on macOS, `/bin/bash` on Linux), the
//! `declaration` entry `/etc/shells` (which constrains, never supplies), the `user` account shell
//! (`dscl . -read /Users/<user> UserShell` on macOS, `getent passwd <user>` on Linux) and `env`
//! (`$SHELL` when set). The winning layer follows §7.8 precedence, so `$SHELL` wins when set and
//! the account shell wins when it is unset. All sources come from the [`Host`] seam.

use std::path::PathBuf;
use std::sync::OnceLock;

use codex_proto::{
    Cell, CellKind, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, SegmentKind,
};

use crate::host::{AccountShell, Host, query_account_shell};
use crate::layers::{Layer, LayerEntry, apply_layers};
use crate::resolver::{Resolver, child_path, nearby, not_computed_in_m0, optional_null};

/// The default shell set (SR-12 §1): fish, zsh, bash and POSIX sh; `dash` is POSIX sh.
pub(crate) fn default_shell_names() -> Vec<String> {
    ["fish", "zsh", "bash", "sh", "dash"]
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

const CHILDREN: [&str; 6] = [
    "config",
    "default",
    "endpoints",
    "installed",
    "os_default",
    "valid",
];

/// The `shell` domain resolver over a [`Host`].
#[derive(Debug)]
pub struct ShellResolver {
    host: Host,
    account_shell: OnceLock<AccountShell>,
}

impl ShellResolver {
    /// Mount the resolver over an injected or process [`Host`].
    pub fn new(host: Host) -> Self {
        Self {
            host,
            account_shell: OnceLock::new(),
        }
    }

    /// The account shell, querying `dscl`/`getent` once if the host asked for a live lookup.
    fn account_shell(&self) -> AccountShell {
        match &self.host.account_shell {
            AccountShell::QueryHost => self
                .account_shell
                .get_or_init(|| query_account_shell(self.host.platform, &self.host.env))
                .clone(),
            other => other.clone(),
        }
    }

    fn allowed_list(&self) -> DataValue {
        DataValue::List(
            self.host
                .login_shells
                .iter()
                .map(|shell| DataValue::Path(PathBuf::from(shell)))
                .collect(),
        )
    }

    fn shell_default_entries(&self) -> Vec<LayerEntry> {
        let mut entries = vec![LayerEntry::new(
            Layer::OsDefault,
            "OS default setting",
            DataValue::Path(PathBuf::from(&self.host.os_default_shell)),
        )];
        entries.push(LayerEntry::new(
            Layer::Declaration,
            self.host.shells_source.clone(),
            self.allowed_list(),
        ));
        if let AccountShell::Known { value, source } = self.account_shell() {
            entries.push(LayerEntry::new(
                Layer::User,
                source,
                DataValue::Path(PathBuf::from(value)),
            ));
        }
        if let Some(shell) = self.host.var("SHELL").filter(|value| !value.is_empty()) {
            entries.push(LayerEntry::new(
                Layer::Env,
                "$SHELL",
                DataValue::Path(PathBuf::from(shell)),
            ));
        }
        entries
    }

    fn root_cell(&self, path: &CellPath) -> Cell {
        let mut cell = Cell::new(path.clone(), CellKind::Directory, DataValue::Null);
        cell.set_facet(Facet::Value, DataValue::Null);
        cell.set_facet(Facet::Kind, CellKind::Directory.to_value());
        cell.set_facet(
            Facet::Desc,
            DataValue::Str("shells and shell configuration (host)".to_string()),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Source, DataValue::Str("host".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn os_default_cell(&self, path: &CellPath) -> Cell {
        let value = DataValue::Path(PathBuf::from(&self.host.os_default_shell));
        let entries = vec![LayerEntry::new(
            Layer::OsDefault,
            "OS default setting",
            value.clone(),
        )];
        self.layered_shell_cell(
            path,
            value,
            format!("the {} default login shell", self.host.platform.name()),
            entries,
        )
    }

    fn default_cell(&self, path: &CellPath) -> Cell {
        let entries = self.shell_default_entries();
        let ordered = crate::layers::layers_of(entries);
        let winner = crate::layers::winning_entry(&ordered)
            .map(|entry| entry.value.clone())
            .unwrap_or(DataValue::Null);
        let source = crate::layers::winning_entry(&ordered)
            .map(|entry| entry.source.clone())
            .unwrap_or_else(|| "OS default setting".to_string());
        let mut cell = self.layered_shell_cell(
            path,
            winner,
            "the account's default login shell".to_string(),
            ordered,
        );
        cell.set_facet(Facet::Source, DataValue::Str(source));
        cell.set_facet(Facet::Allowed, self.allowed_list());
        cell
    }

    fn valid_cell(&self, path: &CellPath) -> Cell {
        let allowed = self.allowed_list();
        let entries = vec![LayerEntry::new(
            Layer::Declaration,
            self.host.shells_source.clone(),
            allowed.clone(),
        )];
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, allowed.clone());
        cell.set_facet(Facet::Value, allowed.clone());
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("List[Path]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("the shells allowed by {}", self.host.shells_source)),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(
            Facet::Source,
            DataValue::Str(self.host.shells_source.clone()),
        );
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_facet(Facet::Allowed, allowed);
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("a declaration set has no file bytes"),
        );
        apply_layers(&mut cell, entries);
        cell
    }

    fn layered_shell_cell(
        &self,
        path: &CellPath,
        value: DataValue,
        desc: String,
        entries: Vec<LayerEntry>,
    ) -> Cell {
        let type_label = match &value {
            DataValue::List(_) => "List[Path]",
            _ => "Path",
        };
        let mut cell = Cell::new(path.clone(), CellKind::Shell, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Shell.to_value());
        cell.set_facet(Facet::Type, DataValue::Str(type_label.to_string()));
        cell.set_facet(Facet::Desc, DataValue::Str(desc));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("a composed shell value has no single file"),
        );
        apply_layers(&mut cell, entries);
        cell
    }

    /// The default shell value without building a cell: `$SHELL`, else the account shell, else the
    /// OS default.
    fn resolved_default_shell(&self) -> String {
        if let Some(shell) = self.host.var("SHELL")
            && !shell.is_empty()
        {
            return shell.to_string();
        }
        if let AccountShell::Known { value, .. } = self.account_shell() {
            return value;
        }
        self.host.os_default_shell.clone()
    }

    /// `shell.installed`: the default shell set (fish, zsh, bash, sh, dash) with whether each is
    /// declared in `/etc/shells` and on PATH.
    fn installed_cell(&self, path: &CellPath) -> Cell {
        let path_var = self.host.var("PATH").unwrap_or_default();
        let mut names: Vec<String> = crate::shell::default_shell_names();
        for shell in &self.host.login_shells {
            let name = std::path::Path::new(shell)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_string();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let mut items: Vec<serde_json::Value> = Vec::new();
        for name in names {
            let declared = self.host.login_shells.iter().any(|shell| {
                std::path::Path::new(shell)
                    .file_name()
                    .and_then(|f| f.to_str())
                    == Some(name.as_str())
            });
            let on_path = path_var
                .split(':')
                .filter(|dir| !dir.is_empty())
                .any(|dir| std::path::Path::new(dir).join(&name).is_file());
            let posix = matches!(name.as_str(), "zsh" | "bash" | "sh" | "dash");
            items.push(serde_json::json!({
                "name": name,
                "posix": posix,
                "adapter": if name == "fish" { "fish" } else if name == "zsh" { "zsh" } else if posix { "bash" } else { "none" },
                "declared": declared,
                "on_path": on_path,
                "present": declared || on_path,
            }));
        }
        let json = serde_json::json!({"shells": items, "source": "/etc/shells + $PATH"});
        let value = DataValue::from_json(json).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("List[shell]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str("the installed shells: the default set (fish, zsh, bash, sh, dash) and what /etc/shells declares".to_string()),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    /// The candidate shell names of `shell.installed`: the default set plus every shell
    /// `/etc/shells` declares.
    fn installed_names(&self) -> Vec<String> {
        let mut names: Vec<String> = crate::shell::default_shell_names();
        for shell in &self.host.login_shells {
            let name = std::path::Path::new(shell)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_string();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// One `shell.installed` item: its declared/on_path flags and the adapter that writes it
    /// (`dash` and the other POSIX shells share the `bash` adapter — the M5 carried seam).
    fn shell_item(&self, name: &str) -> serde_json::Value {
        let path_var = self.host.var("PATH").unwrap_or_default();
        let declared = self.host.login_shells.iter().any(|shell| {
            std::path::Path::new(shell)
                .file_name()
                .and_then(|f| f.to_str())
                == Some(name)
        });
        let on_path = path_var
            .split(':')
            .filter(|dir| !dir.is_empty())
            .any(|dir| std::path::Path::new(dir).join(name).is_file());
        let adapter = match name {
            "fish" => "fish",
            "zsh" => "zsh",
            "bash" | "sh" | "dash" | "ksh" | "mksh" | "ash" => "bash",
            _ => "none",
        };
        serde_json::json!({
            "name": name,
            "posix": !matches!(name, "fish" | "csh" | "tcsh"),
            "adapter": adapter,
            "declared": declared,
            "on_path": on_path,
            "present": declared || on_path,
        })
    }

    /// `shell.installed.<name>` (for example `shell.installed.dash`): the one shell's item, with
    /// its adapter (`dash` resolves through the `bash` adapter's semantics: POSIX sh).
    fn installed_named_cell(&self, path: &CellPath, name: &str) -> Result<Cell, CodexError> {
        let names = self.installed_names();
        if !names.iter().any(|candidate| candidate == name) {
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: names,
            });
        }
        let item = self.shell_item(name);
        let adapter = item["adapter"].as_str().unwrap_or("none").to_string();
        let value = DataValue::from_json(item).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Adapter, DataValue::Str(adapter.clone()));
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("shell".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!(
                "installed shell `{name}` — written through the {adapter} adapter"
            )),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        Ok(cell)
    }

    /// `shell.endpoints`: the entry points the shell domain exposes for a tool call.
    fn endpoints_cell(&self, path: &CellPath) -> Cell {
        let shell = self.resolved_default_shell();
        let json = serde_json::json!({
            "default": shell,
            "endpoints": [
                {"name": "login", "how": "the account login shell", "shell": shell, "source": "shell.default"},
                {"name": "interactive", "how": "interactive shell inheriting SHELL and PATH", "argv": [shell.clone(), "-i"]},
                {"name": "command", "how": "one-shot login command", "argv": [shell.clone(), "-lc", "<cmd>"]},
                {"name": "env", "how": "environment inheritance", "inherits": ["SHELL", "PATH", "TERM", "LANG"], "surfaces": codex_formats::env_config_surfaces(self.host.home.to_str().unwrap_or(""))},
            ],
        });
        let value = DataValue::from_json(json).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("List[endpoint]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str("the shell entry points: login, interactive, command, env".to_string()),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    /// `shell.config`: the load order per dialect (`zsh`, `bash`) plus the ENV surfaces.
    fn config_json(&self) -> serde_json::Value {
        let home = self.host.home.to_str().unwrap_or("").to_string();
        let files = |list: Vec<codex_formats::LoadFile>| -> Vec<serde_json::Value> {
            list.into_iter()
                .map(|file| {
                    serde_json::json!({
                        "path": file.path,
                        "user": file.user,
                        "login": file.login,
                        "role": file.role,
                    })
                })
                .collect()
        };
        serde_json::json!({
            "zsh": files(codex_formats::zsh_load_order(&home)),
            "bash": files(codex_formats::bash_load_order(&home)),
            "env": codex_formats::env_config_surfaces(&home),
        })
    }

    fn config_cell(&self, path: &CellPath) -> Cell {
        let json = self.config_json();
        let value = DataValue::from_json(json).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, value.clone());
        cell.set_facet(Facet::Value, value);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("Map[zsh,bash,env]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(
                "the shell config load order: zsh and bash rc files and the ENV surfaces"
                    .to_string(),
            ),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn config_part_cell(&self, path: &CellPath, part: &str) -> Cell {
        let json = self.config_json();
        let Some(value) = json.get(part).cloned() else {
            return Cell::new_absent(path.clone());
        };
        let data = DataValue::from_json(value).unwrap_or(DataValue::Null);
        let mut cell = Cell::new(path.clone(), CellKind::Configuration, data.clone());
        cell.set_facet(Facet::Value, data);
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        cell.set_facet(Facet::Type, DataValue::Str("List[LoadFile]".to_string()));
        cell.set_facet(
            Facet::Desc,
            DataValue::Str(format!("the shell.{part} load order")),
        );
        cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        cell.set_facet(Facet::Tier, DataValue::Int(2));
        cell
    }

    fn child_name<'a>(&self, path: &'a CellPath) -> Result<&'a str, CodexError> {
        match path.segments.first() {
            Some(segment) => match &segment.kind {
                SegmentKind::Key(name) => Ok(name.as_str()),
                _ => Err(CodexError::NotFound {
                    path: path.to_string(),
                    candidates: Vec::new(),
                }),
            },
            None => Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            }),
        }
    }
}

impl Resolver for ShellResolver {
    fn domain(&self) -> &'static str {
        "shell"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        if path.is_root() {
            return Ok(self.root_cell(path));
        }
        let name = self.child_name(path)?;
        if path.segments.len() > 1 {
            if name == "config" && path.segments.len() == 2 {
                let part = match &path.segments[1].kind {
                    SegmentKind::Key(part) => part.clone(),
                    _ => String::new(),
                };
                return Ok(self.config_part_cell(path, &part));
            }
            if name == "installed" && path.segments.len() == 2 {
                let shell = match &path.segments[1].kind {
                    SegmentKind::Key(shell) => shell.clone(),
                    _ => String::new(),
                };
                return self.installed_named_cell(path, &shell);
            }
            if path.segments.iter().any(|segment| segment.optional) {
                return Ok(optional_null(path, &format!("`{name}` has no children")));
            }
            return Err(CodexError::NotFound {
                path: path.to_string(),
                candidates: Vec::new(),
            });
        }
        match name {
            "default" => Ok(self.default_cell(path)),
            "os_default" => Ok(self.os_default_cell(path)),
            "valid" => Ok(self.valid_cell(path)),
            "installed" => Ok(self.installed_cell(path)),
            "endpoints" => Ok(self.endpoints_cell(path)),
            "config" => Ok(self.config_cell(path)),
            _ => {
                if path.segments.last().is_some_and(|segment| segment.optional) {
                    Ok(optional_null(path, &format!("no shell cell `{name}`")))
                } else {
                    Err(CodexError::NotFound {
                        path: path.to_string(),
                        candidates: nearby(name, CHILDREN.into_iter()),
                    })
                }
            }
        }
    }

    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        if !path.is_root() {
            return self.resolve(path).map(|_| Vec::new());
        }
        let mut cells: Vec<Cell> = CHILDREN
            .iter()
            .map(|name| {
                let child = child_path(path, name);
                self.resolve(&child)
            })
            .collect::<Result<Vec<_>, _>>()?;
        cells.sort_by_key(|cell| cell.path.to_string());
        Ok(cells)
    }

    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        let mut cell = self.resolve(path)?;
        for &facet in wanted {
            if cell.facet_value(facet).is_some() || cell.facets.is_null(facet) {
                continue;
            }
            let reason = match facet {
                Facet::Size | Facet::Mtime | Facet::Ext => {
                    NullReason::not_applicable_to_facet(facet, CellKind::Shell)
                }
                other => not_computed_in_m0(other, "shell"),
            };
            cell.set_null_facet(facet, reason);
        }
        Ok(cell.facets)
    }
}
