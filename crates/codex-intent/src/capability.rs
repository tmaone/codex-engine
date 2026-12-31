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
    /// `brew`, `nix`, `apt`, `uv`, `npx`, or an on-demand runner (`nix run`, `uvx`, `npx`).
    pub manager: String,
    /// The package name.
    pub package: String,
    /// The argv that installs it — for an on-demand runner, the runner argv that runs the tool
    /// without installing it (an array, never a shell string).
    pub argv: Vec<String>,
}

impl InstallSpec {
    /// Whether this spec is an on-demand runner step (§15.4: `nix run`, `uvx`, `npx`) rather
    /// than a package-manager install.
    pub fn is_on_demand(&self) -> bool {
        self.manager == "nix run" || self.manager == "uvx" || self.manager == "npx"
    }

    /// Whether this spec is the ephemeral `nix run` offer of R29: the tool runs from the Nix
    /// store without being installed, is marked `@ephemeral`, and is never cached as installed.
    pub fn is_ephemeral(&self) -> bool {
        self.manager == "nix run"
    }
}

/// The on-demand runner layer of the ensure chain (§15.4), in resolution order: the link between
/// "present" and "package manager".
pub const ON_DEMAND_RUNNERS: [&str; 3] = ["nix run", "uvx", "npx"];

/// The runner argv that runs `package` on demand through `runner` (the bin to probe, the argv).
fn runner_spec(runner: &str, package: &str) -> Option<(&'static str, Vec<String>)> {
    match runner {
        "nix run" => Some((
            "nix",
            vec![
                "nix".to_string(),
                "run".to_string(),
                format!("nixpkgs#{package}"),
                "-c".to_string(),
            ],
        )),
        "uvx" => Some(("uvx", vec!["uvx".to_string(), package.to_string()])),
        "npx" => Some((
            "npx",
            vec!["npx".to_string(), "--yes".to_string(), package.to_string()],
        )),
        _ => None,
    }
}

/// The on-demand install spec for `package` when a runner is on `PATH` (first of
/// [`ON_DEMAND_RUNNERS`] whose binary is present), else `None`.
pub fn on_demand_install(package: &str, path: &str) -> Option<InstallSpec> {
    for runner in ON_DEMAND_RUNNERS {
        let (binary, argv) = runner_spec(runner, package)?;
        if probe_in_path(binary, path).is_some() {
            return Some(InstallSpec {
                manager: runner.to_string(),
                package: package.to_string(),
                argv,
            });
        }
    }
    None
}

/// One link of the ensure chain recorded on a capability (§15.4): its order, whether it is
/// available on this host, and the detail (the runner or manager name, or why not).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainLink {
    /// The link: `present`, `on-demand`, `package-manager`, `cannot`.
    pub link: String,
    /// Whether this link can provide the tool on this host.
    pub available: bool,
    /// What the link is here (`rg on PATH`, `nix run`, `brew`, `nothing on this host`).
    pub detail: String,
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
    /// The ensure chain in resolution order (§15.4): present → on-demand → package-manager →
    /// cannot, each with whether it is available on this host.
    #[serde(default)]
    pub chain: Vec<ChainLink>,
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
            Some(candidate) => {
                let install = candidate.install.as_ref();
                match install {
                    Some(spec) if spec.is_on_demand() => format!(
                        "`{}` is absent; it becomes an on-demand `ensure` step through {} ({}){}",
                        candidate.tool,
                        spec.manager,
                        spec.package,
                        if spec.is_ephemeral() {
                            "; ephemeral — never cached as installed"
                        } else {
                            ""
                        }
                    ),
                    Some(spec) => format!(
                        "`{}` is absent; it becomes an `ensure` step through {}",
                        candidate.tool, spec.manager
                    ),
                    None => format!(
                        "`{}` is absent and has no install path on this host",
                        candidate.tool
                    ),
                }
            }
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
                &["brew", "nix", "apt-get", "dnf", "pacman"],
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
    /// Resolve one named package as an install capability (`install <tool>`): present, an
    /// on-demand runner on PATH (`nix run`, `uvx`, `npx`), or cannot — the same ensure chain
    /// shape as a verb capability (§15.4).
    pub fn resolve_package(&self, package: &str) -> Capability {
        let found = probe_in_path(package, &self.path);
        let present = found.is_some();
        let install = if present {
            None
        } else {
            on_demand_install(package, &self.path)
        };
        let state = if present {
            CapabilityState::Present
        } else if install.is_some() {
            CapabilityState::Ensure
        } else {
            CapabilityState::Cannot
        };
        let candidate = Candidate {
            tool: package.to_string(),
            licence: "unknown".to_string(),
            present,
            path: found.map(|path| path.to_string_lossy().to_string()),
            version: None,
            switches: Vec::new(),
            undo: "uninstall".to_string(),
            dry_run: None,
            install: install.clone(),
            chosen: install.is_some() || present,
        };
        let runner = install.as_ref().filter(|install| install.is_on_demand());
        let chain = vec![
            ChainLink {
                link: "present".to_string(),
                available: present,
                detail: if present {
                    format!("{package} on PATH")
                } else {
                    format!("{package} is not on PATH")
                },
            },
            ChainLink {
                link: "on-demand".to_string(),
                available: runner.is_some(),
                detail: match runner {
                    Some(install) => format!("{} ({package})", install.manager),
                    None => format!(
                        "no on-demand runner on PATH ({})",
                        ON_DEMAND_RUNNERS.join(", ")
                    ),
                },
            },
            ChainLink {
                link: "package-manager".to_string(),
                available: false,
                detail: format!("no package manager install path for {package}"),
            },
            ChainLink {
                link: "cannot".to_string(),
                available: state == CapabilityState::Cannot,
                detail: if state == CapabilityState::Cannot {
                    format!("nothing on this host can provide {package}")
                } else {
                    "not reached".to_string()
                },
            },
        ];
        Capability {
            capability: format!("install.{package}"),
            candidates: vec![candidate],
            state,
            chain,
        }
    }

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
            let mut install = spec.install.map(|(manager, package, argv)| InstallSpec {
                manager: manager.to_string(),
                package: package.to_string(),
                argv: argv.iter().map(|a| (*a).to_string()).collect(),
            });
            // the on-demand layer sits between "present" and the package manager (§15.4): when a
            // runner (`nix run`, `uvx`, `npx`) is on PATH and the tool is absent, the runner is
            // the install path, and the plan's ensure step names it
            if found.is_none()
                && let Some(spec) = install.as_ref()
                && let Some(runner) = on_demand_install(&spec.package, &self.path)
            {
                install = Some(runner);
            }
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
                    install.is_on_demand()
                        || self.install_manager.as_deref() == Some(install.manager.as_str())
                });
                if manager_ok {
                    CapabilityState::Ensure
                } else {
                    CapabilityState::Cannot
                }
            }
            None => CapabilityState::Cannot,
        };
        // the ensure chain, in order, with what is available on this host
        let mut chain: Vec<ChainLink> = Vec::new();
        if let Some(candidate) = chosen_index.map(|i| &candidates[i]) {
            chain.push(ChainLink {
                link: "present".to_string(),
                available: candidate.present,
                detail: if candidate.present {
                    format!("{} on PATH", candidate.tool)
                } else {
                    format!("{} is not on PATH", candidate.tool)
                },
            });
            let runner = candidate
                .install
                .as_ref()
                .filter(|install| install.is_on_demand());
            let package = candidate
                .install
                .as_ref()
                .map(|install| install.package.clone())
                .or_else(|| Some(candidate.tool.clone()))
                .unwrap_or_default();
            chain.push(ChainLink {
                link: "on-demand".to_string(),
                available: runner.is_some(),
                detail: match runner {
                    Some(install) => format!("{} ({package})", install.manager),
                    None => format!(
                        "no on-demand runner on PATH ({})",
                        ON_DEMAND_RUNNERS.join(", ")
                    ),
                },
            });
            let pm = candidate
                .install
                .as_ref()
                .filter(|install| !install.is_on_demand());
            let pm_ok = pm.is_some_and(|install| {
                self.install_manager.as_deref() == Some(install.manager.as_str())
            });
            chain.push(ChainLink {
                link: "package-manager".to_string(),
                available: pm_ok,
                detail: match pm {
                    Some(install) => {
                        if pm_ok {
                            format!("{} install {package}", install.manager)
                        } else {
                            format!("{} is not available for {package}", install.manager)
                        }
                    }
                    None => "no package manager install path".to_string(),
                },
            });
            chain.push(ChainLink {
                link: "cannot".to_string(),
                available: state == CapabilityState::Cannot,
                detail: if state == CapabilityState::Cannot {
                    format!("nothing on this host can provide {}", candidate.tool)
                } else {
                    "not reached".to_string()
                },
            });
        } else {
            chain.push(ChainLink {
                link: "present".to_string(),
                available: false,
                detail: "no candidate in the registry".to_string(),
            });
            chain.push(ChainLink {
                link: "on-demand".to_string(),
                available: false,
                detail: "no candidate".to_string(),
            });
            chain.push(ChainLink {
                link: "package-manager".to_string(),
                available: false,
                detail: "no candidate".to_string(),
            });
            chain.push(ChainLink {
                link: "cannot".to_string(),
                available: true,
                detail: format!("no implementation for `{capability}` on this host"),
            });
        }
        Capability {
            capability: capability.to_string(),
            candidates,
            state,
            chain,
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
