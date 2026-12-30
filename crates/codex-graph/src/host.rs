//! The [`Host`] seam: the machine facts the shell and PATH resolvers read (§7.8; M2.5-DoR D1).
//!
//! [`Host::process`] snapshots the real host (process environment, `/etc/shells`, `/etc/paths`,
//! `/etc/paths.d/*`, provider directories, the account shell lookup deferred to the shell resolver).
//! [`Host::new`] plus the `with_*` builders is the hermetic injection point used by the layer
//! tests: nothing in a [`Host`] is read from the process or the filesystem unless it was put there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The host platform family the layer sources distinguish (macOS vs Linux in M2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS (Darwin): `/bin/zsh`, `/etc/paths`, `/etc/paths.d/*`, `dscl` account shell.
    MacOs,
    /// Linux: `/bin/bash`, the standard default PATH, `getent passwd` account shell.
    Linux,
}

impl Platform {
    /// The platform this binary was built for (`macos` → `MacOs`, everything else → `Linux`).
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Linux
        }
    }

    /// A short stable name (`macos`, `linux`).
    pub const fn name(self) -> &'static str {
        match self {
            Platform::MacOs => "macos",
            Platform::Linux => "linux",
        }
    }
}

/// How the `user` layer's account shell is obtained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountShell {
    /// A known value and its source string (hermetic injection).
    Known {
        /// The account shell path.
        value: String,
        /// The source recorded in `@layers`, e.g. `dscl . -read /Users/x UserShell`.
        source: String,
    },
    /// No account shell is available (hermetic injection).
    Absent,
    /// Ask the host: `dscl` on macOS, `getent passwd` on Linux, lazily on the first
    /// `shell.default` resolution so an `env.PATH` read does not spawn a process.
    QueryHost,
}

/// One PATH source: a source string and its directory entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSource {
    /// The source file or provider label (e.g. `/etc/paths`, `/etc/paths.d/homebrew`).
    pub source: String,
    /// The directories contributed by this source.
    pub entries: Vec<String>,
}

impl PathSource {
    /// Build a path source.
    pub fn new(source: impl Into<String>, entries: Vec<String>) -> Self {
        Self {
            source: source.into(),
            entries,
        }
    }
}

/// The machine facts the `shell` and `env` resolvers ask for.
#[derive(Debug, Clone)]
pub struct Host {
    /// The platform family.
    pub platform: Platform,
    /// The user's home directory (`~`).
    pub home: PathBuf,
    /// The host environment snapshot (`env` map; used for `SHELL`, `PATH`, XDG variables).
    pub env: BTreeMap<String, String>,
    /// The `/etc/shells` lines (trimmed, comments and blanks skipped).
    pub login_shells: Vec<String>,
    /// The source string for [`Host::login_shells`] (default `/etc/shells`).
    pub shells_source: String,
    /// The OS default shell (`/bin/zsh` on macOS, `/bin/bash` on Linux).
    pub os_default_shell: String,
    /// The account shell source for the `user` layer.
    pub account_shell: AccountShell,
    /// The OS default PATH source (`/etc/paths` on macOS; the standard list on Linux).
    pub os_default_path: PathSource,
    /// The admin PATH sources (`/etc/paths.d/*` on macOS; empty on Linux).
    pub admin_paths: Vec<PathSource>,
    /// The package-provider PATH sources (provider directories that exist on the host).
    pub package_paths: Vec<PathSource>,
    /// The user fish config path (`$XDG_CONFIG_HOME/fish/config.fish` or
    /// `$HOME/.config/fish/config.fish`); the resolver checks whether it exists.
    pub fish_config: Option<PathBuf>,
    /// The package prefix recipes expand `{prefix}` against: the Homebrew/Nix prefix on this
    /// host when present (`/opt/homebrew`, `/usr/local` with a brew Cellar,
    /// `/home/linuxbrew/.linuxbrew`, `/nix/var/nix/profiles/default`), else `None` (the comp
    /// builder skips `{prefix}` entries with a recorded reason).
    pub prefix: Option<PathBuf>,
    /// The effective user id (`@by` on `ctx` entries, §7.10): `id -u` on the process host.
    pub uid: String,
}

impl Host {
    /// A hermetic host shell with empty sources; fill it with the `with_*` builders or fields.
    pub fn new(platform: Platform, home: impl Into<PathBuf>) -> Self {
        let os_default_shell = match platform {
            Platform::MacOs => "/bin/zsh",
            Platform::Linux => "/bin/bash",
        };
        Self {
            platform,
            home: home.into(),
            env: BTreeMap::new(),
            login_shells: Vec::new(),
            shells_source: "/etc/shells".to_string(),
            os_default_shell: os_default_shell.to_string(),
            account_shell: AccountShell::Absent,
            os_default_path: PathSource::new("OS default PATH", Vec::new()),
            admin_paths: Vec::new(),
            package_paths: Vec::new(),
            fish_config: None,
            prefix: None,
            uid: process_uid().to_string(),
        }
    }

    /// Snapshot the real host. The account-shell subprocess (`dscl`/`getent`) is deferred to the
    /// shell resolver through [`AccountShell::QueryHost`]; everything else is read here.
    pub fn process() -> Self {
        let platform = Platform::current();
        let env: BTreeMap<String, String> = std::env::vars_os()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
            .filter(|(key, _)| !codex_proto::is_runtime_env_key(key))
            .collect();
        let home = env
            .get("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let login_shells = read_line_file(Path::new("/etc/shells"));
        let os_default_shell = match platform {
            Platform::MacOs => "/bin/zsh",
            Platform::Linux => "/bin/bash",
        };
        let os_default_path = match platform {
            Platform::MacOs => {
                PathSource::new("/etc/paths", read_line_file(Path::new("/etc/paths")))
            }
            Platform::Linux => PathSource::new(
                "Linux default PATH",
                [
                    "/usr/local/sbin",
                    "/usr/local/bin",
                    "/usr/sbin",
                    "/usr/bin",
                    "/sbin",
                    "/bin",
                ]
                .iter()
                .map(|entry| (*entry).to_string())
                .collect(),
            ),
        };
        let admin_paths = match platform {
            Platform::MacOs => read_paths_d(Path::new("/etc/paths.d")),
            Platform::Linux => Vec::new(),
        };
        let package_paths = detect_package_paths();
        let fish_config = Some(fish_config_path(&home, &env));
        let prefix = detect_prefix();
        Self {
            platform,
            home,
            env,
            login_shells,
            shells_source: "/etc/shells".to_string(),
            os_default_shell: os_default_shell.to_string(),
            account_shell: AccountShell::QueryHost,
            os_default_path,
            admin_paths,
            package_paths,
            fish_config,
            prefix,
            uid: process_uid().to_string(),
        }
    }

    /// Set the environment snapshot.
    pub fn with_env(mut self, env: BTreeMap<String, String>) -> Self {
        self.env = env;
        self
    }

    /// Set one environment variable in the snapshot.
    pub fn with_var(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(name.into(), value.into());
        self
    }

    /// Set the `/etc/shells` entries and their source string.
    pub fn with_login_shells(mut self, source: impl Into<String>, shells: Vec<String>) -> Self {
        self.shells_source = source.into();
        self.login_shells = shells;
        self
    }

    /// Set the OS default shell.
    pub fn with_os_default_shell(mut self, shell: impl Into<String>) -> Self {
        self.os_default_shell = shell.into();
        self
    }

    /// Inject a known account shell and its source (the `user` layer).
    pub fn with_account_shell(
        mut self,
        shell: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        self.account_shell = AccountShell::Known {
            value: shell.into(),
            source: source.into(),
        };
        self
    }

    /// Make the account shell absent (hermetic).
    pub fn without_account_shell(mut self) -> Self {
        self.account_shell = AccountShell::Absent;
        self
    }

    /// Set the OS default PATH source.
    pub fn with_os_default_path(mut self, path: PathSource) -> Self {
        self.os_default_path = path;
        self
    }

    /// Set the admin PATH sources.
    pub fn with_admin_paths(mut self, paths: Vec<PathSource>) -> Self {
        self.admin_paths = paths;
        self
    }

    /// Set the package PATH sources.
    pub fn with_package_paths(mut self, paths: Vec<PathSource>) -> Self {
        self.package_paths = paths;
        self
    }

    /// Set the fish config path used for the user PATH layer.
    pub fn with_fish_config(mut self, path: impl Into<PathBuf>) -> Self {
        self.fish_config = Some(path.into());
        self
    }

    /// Set the package prefix used for `{prefix}` in component recipes.
    pub fn with_prefix(mut self, prefix: impl Into<PathBuf>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Set the effective uid used for `@by` on `ctx` entries.
    pub fn with_uid(mut self, uid: impl Into<String>) -> Self {
        self.uid = uid.into();
        self
    }

    /// The value of one environment variable in the snapshot.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }
}

/// The process's effective uid (`id -u`), cached once; `"0"` when the probe fails.
fn process_uid() -> &'static str {
    static UID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    UID.get_or_init(|| {
        if let Ok(output) = std::process::Command::new("/usr/bin/id").arg("-u").output()
            && output.status.success()
        {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
        std::env::var("UID").unwrap_or_else(|_| "0".to_string())
    })
}

/// Detect the Homebrew/Nix prefix on the host; `None` when no brew/nix prefix is present.
fn detect_prefix() -> Option<PathBuf> {
    for candidate in ["/opt/homebrew", "/home/linuxbrew/.linuxbrew"] {
        if Path::new(candidate).is_dir() {
            return Some(PathBuf::from(candidate));
        }
    }
    if Path::new("/usr/local/Cellar").is_dir() || Path::new("/usr/local/Homebrew").is_dir() {
        return Some(PathBuf::from("/usr/local"));
    }
    if Path::new("/nix/var/nix/profiles/default").is_dir() {
        return Some(PathBuf::from("/nix/var/nix/profiles/default"));
    }
    None
}

/// The fish config path for `home`/`env`, honouring an absolute `XDG_CONFIG_HOME`.
fn fish_config_path(home: &Path, env: &BTreeMap<String, String>) -> PathBuf {
    let base = env
        .get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    base.join("fish").join("config.fish")
}

fn read_line_file(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn read_paths_d(dir: &Path) -> Vec<PathSource> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read_dir
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let entries = read_line_file(&path);
            if entries.is_empty() {
                None
            } else {
                Some(PathSource::new(path.display().to_string(), entries))
            }
        })
        .collect()
}

/// Provider directories that actually exist on the host; kept honest and minimal.
fn detect_package_paths() -> Vec<PathSource> {
    const PROVIDERS: [(&str, &str); 4] = [
        ("/opt/homebrew/bin", "Homebrew macOS arm64"),
        ("/home/linuxbrew/.linuxbrew/bin", "Homebrew Linux"),
        ("/nix/var/nix/profiles/default/bin", "Nix default profile"),
        ("/opt/local/bin", "MacPorts"),
    ];
    PROVIDERS
        .iter()
        .filter(|(dir, _)| Path::new(dir).is_dir())
        .map(|(dir, label)| {
            PathSource::new(
                format!("package provider {label}: {dir}"),
                vec![(*dir).to_string()],
            )
        })
        .collect()
}

/// Query the account shell: `dscl` on macOS, `getent passwd` on Linux.
pub(crate) fn query_account_shell(
    platform: Platform,
    env: &BTreeMap<String, String>,
) -> AccountShell {
    let user = env
        .get("USER")
        .or_else(|| env.get("LOGNAME"))
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .or_else(current_user_name);
    let Some(user) = user else {
        return AccountShell::Absent;
    };
    match platform {
        Platform::MacOs => {
            let source = format!("dscl . -read /Users/{user} UserShell");
            let output = command_output(
                "/usr/bin/dscl",
                &[".", "-read", &format!("/Users/{user}"), "UserShell"],
            )
            .or_else(|| {
                command_output(
                    "dscl",
                    &[".", "-read", &format!("/Users/{user}"), "UserShell"],
                )
            });
            let shell = output.and_then(|text| {
                text.lines().find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    (key.trim() == "UserShell" && !value.trim().is_empty())
                        .then(|| value.trim().to_string())
                })
            });
            match shell {
                Some(value) => AccountShell::Known { value, source },
                None => AccountShell::Absent,
            }
        }
        Platform::Linux => {
            let source = format!("getent passwd {user}");
            let output = command_output("/usr/bin/getent", &["passwd", &user])
                .or_else(|| command_output("getent", &["passwd", &user]));
            let shell = output.and_then(|text| {
                let line = text.lines().find(|line| !line.trim().is_empty())?;
                let shell = line.split(':').nth(6)?.trim();
                (!shell.is_empty()).then(|| shell.to_string())
            });
            match shell {
                Some(value) => AccountShell::Known { value, source },
                None => AccountShell::Absent,
            }
        }
    }
}

fn current_user_name() -> Option<String> {
    command_output("/usr/bin/id", &["-un"])
        .or_else(|| command_output("id", &["-un"]))
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}
