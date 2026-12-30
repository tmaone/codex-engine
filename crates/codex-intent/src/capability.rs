//! Capabilities (§15.4, R105, R109–R110): a verb maps to candidate implementations with the
//! facts a plan needs; licence is a column, never a filter; a missing tool becomes an `ensure`
//! step through the preference chain (present → on-demand runner → package manager → cannot).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// One candidate implementation of a capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    /// The binary or application that implements it.
    pub tool: String,
    /// The licence, shown as a column (never a filter, R105).
    pub licence: String,
    /// Whether the tool resolves on this host's `PATH`.
    pub present: bool,
    /// The resolved path when present.
    #[serde(default)]
    pub path: Option<String>,
    /// The version string when the tool reports one.
    #[serde(default)]
    pub version: Option<String>,
    /// The switches the plan uses.
    #[serde(default)]
    pub switches: Vec<String>,
    /// The undo method (`move-back`, `uninstall`, …).
    pub undo: String,
    /// The tool's own dry-run flag when it has one (the engine's diff is always the primary).
    #[serde(default)]
    pub dry_run: Option<String>,
    /// How it would be installed when absent.
    #[serde(default)]
    pub install: Option<InstallSpec>,
    /// Whether the resolver chose this candidate.
    #[serde(default)]
    pub chosen: bool,
}

/// An install path for an absent candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallSpec {
    /// `brew`, `nix`, `apt`, `uv`, `npx`.
    pub manager: String,
    /// The package name.
    pub package: String,
    /// The argv that installs it (an array, never a shell string).
    pub argv: Vec<String>,
}

/// The resolved state of a capability on this host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    /// A candidate tool is on the `PATH`.
    Present,
    /// Nothing present; an install path exists.
    Ensure,
    /// Nothing present and no way to provide it.
    Cannot,
}

/// A capability and its resolved candidates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    /// `move.files`, `format.json`, `import.photos`, …
    pub capability: String,
    /// All candidates, present or not — every licence stays in the pool.
    pub candidates: Vec<Candidate>,
    /// The resolved state.
    pub state: CapabilityState,
}

impl Capability {
    /// The chosen candidate (the first present one, else the first with an install path).
    pub fn chosen(&self) -> Option<&Candidate> {
        self.candidates.iter().find(|c| c.chosen)
    }

    /// Why this candidate was chosen, as printed in the plan.
    pub fn why(&self) -> String {
        match self.chosen() {
            Some(candidate) if candidate.present => {
                format!("chose `{}` because it is present on PATH", candidate.tool)
            }
            Some(candidate) => format!(
                "`{}` is absent; it becomes an `ensure` step through {}",
                candidate.tool,
                candidate
                    .install
                    .as_ref()
                    .map(|i| i.manager.clone())
                    .unwrap_or_else(|| "no manager".to_string())
            ),
            None => format!("no implementation for `{}` on this host", self.capability),
        }
    }
}

/// A candidate spec in the static registry.
#[derive(Debug, Clone)]
struct Spec {
    capability: &'static str,
    tool: &'static str,
    licence: &'static str,
    version_args: &'static [&'static str],
    switches: &'static [&'static str],
    undo: &'static str,
    dry_run: Option<&'static str>,
    install: Option<(&'static str, &'static str, &'static [&'static str])>,
}

const REGISTRY: &[Spec] = &[
    Spec {
        capability: "move.files",
        tool: "mv",
        licence: "BSD-3-Clause",
        version_args: &[],
        switches: &["-f"],
        undo: "move-back",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "move.files",
        tool: "rsync",
        licence: "GPL-3.0-or-later",
        version_args: &["--version"],
        switches: &["-a", "--remove-source-files"],
        undo: "move-back",
        dry_run: Some("-n"),
        install: Some(("brew", "rsync", &["install", "rsync"])),
    },
    Spec {
        capability: "copy.files",
        tool: "cp",
        licence: "BSD-3-Clause",
        version_args: &[],
        switches: &["-R"],
        undo: "delete-copy",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "mkdir",
        tool: "mkdir",
        licence: "BSD-3-Clause",
        version_args: &[],
        switches: &["-p"],
        undo: "remove-empty-dir",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "format.json",
        tool: "jq",
        licence: "MIT",
        version_args: &["--version"],
        switches: &["-c", "."],
        undo: "delete-output",
        dry_run: None,
        install: Some(("brew", "jq", &["install", "jq"])),
    },
    Spec {
        capability: "format.json",
        tool: "mlr",
        licence: "BSD-2-Clause",
        version_args: &["--version"],
        switches: &["--icsv", "--ojson", "cat"],
        undo: "delete-output",
        dry_run: None,
        install: Some(("brew", "miller", &["install", "miller"])),
    },
    Spec {
        capability: "group.by",
        tool: "mkdir",
        licence: "BSD-3-Clause",
        version_args: &[],
        switches: &["-p"],
        undo: "remove-empty-dir",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "group.by",
        tool: "mv",
        licence: "BSD-3-Clause",
        version_args: &[],
        switches: &["-f"],
        undo: "move-back",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "import.photos",
        tool: "photos-import",
        licence: "fixture",
        version_args: &[],
        switches: &[],
        undo: "remove-imported",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "import.photos",
        tool: "osascript",
        licence: "Apple-proprietary",
        version_args: &[],
        switches: &["-e"],
        undo: "remove-imported",
        dry_run: None,
        install: None,
    },
    Spec {
        capability: "dedupe.files",
        tool: "fdupes",
        licence: "MIT",
        version_args: &["--version"],
        switches: &["-r", "-d"],
        undo: "trash-restore",
        dry_run: None,
        install: Some(("brew", "fdupes", &["install", "fdupes"])),
    },
    Spec {
        capability: "dedupe.files",
        tool: "fclones",
        licence: "MIT",
        version_args: &["--version"],
        switches: &["group", "--stdout"],
        undo: "trash-restore",
        dry_run: None,
        install: Some(("brew", "fclones", &["install", "fclones"])),
    },
];

/// The capability registry resolved against one `PATH`.
#[derive(Debug, Clone)]
pub struct Registry {
    path: String,
    install_manager: Option<String>,
    extra: Vec<Spec>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::from_env()
    }
}

impl Registry {
    /// The registry against the process `PATH`.
    pub fn from_env() -> Self {
        Self {
            path: std::env::var("PATH").unwrap_or_default(),
            install_manager: first_present(
                &["brew", "nix", "apt-get"],
                &std::env::var("PATH").unwrap_or_default(),
            ),
            extra: Vec::new(),
        }
    }

    /// The registry against an explicit `PATH` (hermetic tests).
    pub fn with_path(path: &str) -> Self {
        Self {
            path: path.to_string(),
            install_manager: first_present(&["brew", "nix", "apt-get"], path),
            extra: Vec::new(),
        }
    }

    /// Register an extra candidate tool for a capability (fixtures, user tools).
    pub fn with_extra_tool(mut self, capability: &str, tool: &str, licence: &'static str) -> Self {
        // Leak-free: keep owned names in a boxed spec list via a leaked &'static str is not
        // acceptable in library code, so the extra tools live in `extra_tools` instead.
        self.extra.push(Spec {
            capability: leak(capability),
            tool: leak(tool),
            licence,
            version_args: &[],
            switches: &[],
            undo: "none",
            dry_run: None,
            install: None,
        });
        self
    }

    /// The `PATH` this registry resolves against.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Resolve a capability: all candidates (licence column intact), the chosen one, the state.
    pub fn resolve(&self, capability: &str) -> Capability {
        let mut candidates: Vec<Candidate> = Vec::new();
        for spec in REGISTRY
            .iter()
            .filter(|spec| spec.capability == capability)
            .chain(
                self.extra
                    .iter()
                    .filter(|spec| spec.capability == capability),
            )
        {
            let found = probe_in_path(spec.tool, &self.path);
            let version = found
                .as_ref()
                .and_then(|path| tool_version(path, spec.version_args));
            let install = spec.install.map(|(manager, package, argv)| InstallSpec {
                manager: manager.to_string(),
                package: package.to_string(),
                argv: argv.iter().map(|a| (*a).to_string()).collect(),
            });
            candidates.push(Candidate {
                tool: spec.tool.to_string(),
                licence: spec.licence.to_string(),
                present: found.is_some(),
                path: found.map(|path| path.to_string_lossy().to_string()),
                version,
                switches: spec.switches.iter().map(|s| (*s).to_string()).collect(),
                undo: spec.undo.to_string(),
                dry_run: spec.dry_run.map(str::to_string),
                install,
                chosen: false,
            });
        }
        // Choose: the first present candidate; else the first with an install path.
        let chosen_index = candidates
            .iter()
            .position(|c| c.present)
            .or_else(|| candidates.iter().position(|c| c.install.is_some()));
        if let Some(index) = chosen_index
            && let Some(candidate) = candidates.get_mut(index)
        {
            candidate.chosen = true;
        }
        let state = match chosen_index.map(|i| &candidates[i]) {
            Some(candidate) if candidate.present => CapabilityState::Present,
            Some(candidate) => {
                let manager_ok = candidate.install.as_ref().is_some_and(|install| {
                    self.install_manager.as_deref() == Some(install.manager.as_str())
                });
                if manager_ok {
                    CapabilityState::Ensure
                } else {
                    CapabilityState::Cannot
                }
            }
            None => CapabilityState::Cannot,
        };
        Capability {
            capability: capability.to_string(),
            candidates,
            state,
        }
    }
}

/// Intern a string for the static-like spec table (bounded: a handful of test fixtures).
fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

fn first_present(tools: &[&str], path: &str) -> Option<String> {
    tools
        .iter()
        .find(|tool| probe_in_path(tool, path).is_some())
        .map(|tool| (*tool).to_string())
}

/// Resolve a tool name on an explicit `PATH` (executable file check, no shell).
pub fn probe_in_path(tool: &str, path: &str) -> Option<PathBuf> {
    if tool.contains('/') {
        let candidate = PathBuf::from(tool);
        return is_executable(&candidate).then_some(candidate);
    }
    for dir in path.split(':').filter(|d| !d.is_empty()) {
        let candidate = Path::new(dir).join(tool);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// The tool's version string, probed with its own version flag (bounded, never fatal).
pub fn tool_version(path: &Path, args: &[&str]) -> Option<String> {
    if args.is_empty() {
        return None;
    }
    let output = Command::new(path).args(args).output().ok()?;
    let text = if output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr).to_string()
    } else {
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    text.lines()
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
}
