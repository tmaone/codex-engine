//! Catalogue refresh job, host manager readers and the job lock entry (§13.1, §13.5;
//! M8.0-DoR D5/D9; ORD-143).
//!
//! Refresh is the only place manager data is read from the host; queries never spawn a
//! process or touch the network. A [`RefreshRunner`] seam injects fixture data in tests.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};

use crate::ingest;
use crate::nix::{SweepRunner, update_last_run};
use crate::record::{CatalogueRecord, Manager};
use crate::store::{ManagerStore, SCHEMA_VERSION, Store};

/// The refresh job name used for the lock entry (`<cache>/jobs/pkg-refresh.lock`).
pub const REFRESH_JOB: &str = "pkg-refresh";
/// Timeout for one Homebrew command in the live refresh (formula index ~12 s on the host).
pub const BREW_TIMEOUT: Duration = Duration::from_secs(120);
/// Recorded manager index paths (for absent-manager reasons and the source table).
pub const DEBIAN_LISTS: &str = "/var/lib/apt/lists";
/// Arch sync database directory.
pub const ARCH_SYNC_DIR: &str = "/var/lib/pacman/sync";
/// Alpine installed-index candidates, in order.
pub const ALPINE_INDEX_PATHS: [&str; 2] = ["/lib/apk/db/installed", "/var/lib/apk/db/installed"];

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// What a runner found for one manager.
#[derive(Debug, Clone, PartialEq)]
pub enum ManagerFetch {
    /// The manager's own index was read; parsed records plus a source label.
    Records {
        /// Source label recorded on the store (`brew info --json=v2`, a host path, …).
        source: String,
        /// Parsed catalogue records.
        records: Vec<CatalogueRecord>,
    },
    /// The manager (or its index) is not present; the reason is recorded, not an error.
    Absent {
        /// Human-readable reason (for the refresh report and store diagnostics).
        reason: String,
    },
}

/// The seam that supplies manager data to the refresh job (live host or test stub).
pub trait RefreshRunner: fmt::Debug + Send + Sync {
    /// Fetch one manager's index.
    fn fetch(&self, manager: Manager) -> Result<ManagerFetch, String>;
}

/// One manager's refresh outcome in the `codex pkg refresh --json` report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagerRefresh {
    /// Manager name.
    pub manager: String,
    /// `refreshed`, `absent`, or `error`.
    pub status: String,
    /// Number of records written (0 for absent/error).
    pub count: usize,
    /// Source label when refreshed.
    #[serde(default)]
    pub source: Option<String>,
    /// Refresh timestamp when refreshed.
    #[serde(default)]
    pub refreshed_at: Option<String>,
    /// Store path when refreshed.
    #[serde(default)]
    pub store: Option<String>,
    /// Absent/error reason.
    #[serde(default)]
    pub reason: Option<String>,
    /// Wall-clock duration of this manager's refresh step.
    pub elapsed_ms: u64,
}

/// The whole refresh report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Timestamp shared by the stores written by this refresh run.
    pub refreshed_at: String,
    /// Cache root the stores were written under.
    pub cache_root: String,
    /// Per-manager outcomes in request order.
    pub managers: Vec<ManagerRefresh>,
}

/// A held job lock (`<cache>/jobs/<job>.lock`, create_new 0600); removed on drop.
///
/// The Nix sweep job (T150) can reuse [`JobLock::acquire`] with its own job name.
#[derive(Debug)]
pub struct JobLock {
    path: PathBuf,
}

impl JobLock {
    /// Acquire `job` under the cache root; `E_BUSY` if another holder exists.
    pub fn acquire(cache_root: &Path, job: &str) -> Result<Self, CodexError> {
        let dir = cache_root.join("jobs");
        fs::create_dir_all(&dir).map_err(|error| {
            validation(format!(
                "cannot create job dir `{}`: {error}",
                dir.display()
            ))
        })?;
        let path = dir.join(format!("{job}.lock"));
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Busy,
                    format!("job `{job}` is already running (lock `{}`)", path.display()),
                )));
            }
            Err(error) => {
                return Err(validation(format!(
                    "cannot create job lock `{}`: {error}",
                    path.display()
                )));
            }
        };
        let entry = format!(
            "{{\"job\":\"{job}\",\"pid\":{},\"started_at\":\"{}\"}}\n",
            std::process::id(),
            utc_now_iso8601()
        );
        file.write_all(entry.as_bytes()).map_err(|error| {
            let _ = fs::remove_file(&path);
            validation(format!(
                "cannot write job lock `{}`: {error}",
                path.display()
            ))
        })?;
        drop(file);
        Ok(Self { path })
    }

    /// The lock file path (visible while held).
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for JobLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// The live host runner: reads Homebrew via its command (only here), Nix from the sweep meta
/// cache, Debian/Arch/Alpine from their host index paths; absent managers return a reason.
#[derive(Debug, Clone)]
pub struct HostRunner {
    cache_root: PathBuf,
}

impl HostRunner {
    /// Host runner sharing the cache root (for the Nix meta cache path).
    pub fn new(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            cache_root: cache_root.into(),
        }
    }

    fn fetch_brew(&self) -> Result<ManagerFetch, String> {
        match run_command(
            "brew",
            &["info", "--json=v2", "--formula"],
            &[("HOMEBREW_NO_AUTO_UPDATE", "1")],
            BREW_TIMEOUT,
        ) {
            CommandOutcome::Missing => Ok(ManagerFetch::Absent {
                reason: "manager not present (brew command not found)".to_string(),
            }),
            CommandOutcome::Failed(reason) => Err(format!("brew formula refresh failed: {reason}")),
            CommandOutcome::Ok(text) => {
                let formula_records = ingest::brew::parse(&text)
                    .map_err(|error| format!("brew formula parse: {error}"))?;
                let mut source = "brew info --json=v2 --formula".to_string();
                let mut records = formula_records;
                match run_command(
                    "brew",
                    &["info", "--json=v2", "--cask"],
                    &[("HOMEBREW_NO_AUTO_UPDATE", "1")],
                    BREW_TIMEOUT,
                ) {
                    CommandOutcome::Ok(cask_text) => match ingest::brew::parse(&cask_text) {
                        Ok(cask_records) => {
                            records.extend(cask_records);
                            source.push_str(" + --cask");
                        }
                        Err(error) => {
                            source.push_str(&format!(" (cask parse skipped: {error})"));
                        }
                    },
                    CommandOutcome::Missing => {
                        source.push_str(" (cask command unavailable)");
                    }
                    CommandOutcome::Failed(error) => {
                        source.push_str(&format!(" (cask unavailable: {error})"));
                    }
                }
                Ok(ManagerFetch::Records { source, records })
            }
        }
    }

    fn fetch_nix(&self) -> Result<ManagerFetch, String> {
        let path = self.cache_root.join("nix").join("meta.json");
        // If the meta cache doesn't exist, run the sweep first.
        if !path.is_file() {
            let runner = SweepRunner::new(&self.cache_root);
            let report = runner
                .run()
                .map_err(|error| format!("nix meta sweep: {error}"))?;
            if !report.ok {
                // If nix is not available, treat as absent with reason.
                let reason = report
                    .error
                    .unwrap_or_else(|| "nix sweep failed".to_string());
                return Ok(ManagerFetch::Absent { reason });
            }
            // Update the @last_run cell.
            let store = Store::at(&self.cache_root);
            if let Err(error) = update_last_run(&store, &report) {
                // Log but don't fail the refresh.
                eprintln!("warning: failed to update @last_run: {error}");
            }
        }
        // Now read the (possibly newly created) meta cache.
        match fs::read_to_string(&path) {
            Ok(text) => {
                let records = ingest::nix::parse(&text).map_err(|error| {
                    format!("nix meta cache parse `{}`: {error}", path.display())
                })?;
                Ok(ManagerFetch::Records {
                    source: format!("nix meta cache {path}", path = path.display()),
                    records,
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(ManagerFetch::Absent {
                    reason: format!(
                        "no nix meta cache at `{path}`; run the Nix sweep and then run `codex pkg refresh` after the sweep",
                        path = path.display()
                    ),
                })
            }
            Err(error) => Err(format!(
                "nix meta cache read `{path}`: {error}",
                path = path.display()
            )),
        }
    }

    fn fetch_debian(&self) -> Result<ManagerFetch, String> {
        let dir = Path::new(DEBIAN_LISTS);
        if !dir.is_dir() {
            return Ok(ManagerFetch::Absent {
                reason: format!("manager not present ({DEBIAN_LISTS} missing)"),
            });
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|error| format!("read {DEBIAN_LISTS}: {error}"))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.contains("Packages"))
            })
            .collect();
        entries.sort();
        let mut records = Vec::new();
        let mut used = Vec::new();
        let mut skipped = Vec::new();
        for path in entries {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("Packages")
                .to_string();
            let text = if name.ends_with(".gz") {
                let mut decoder = GzDecoder::new(
                    File::open(&path)
                        .map_err(|error| format!("open `{}`: {error}", path.display()))?,
                );
                let mut text = String::new();
                decoder
                    .read_to_string(&mut text)
                    .map_err(|error| format!("gunzip `{}`: {error}", path.display()))?;
                Some(text)
            } else if name.ends_with(".lz4") || name.ends_with(".xz") {
                skipped.push(name.clone());
                None
            } else {
                Some(
                    fs::read_to_string(&path)
                        .map_err(|error| format!("read `{}`: {error}", path.display()))?,
                )
            };
            if let Some(text) = text {
                let parsed = ingest::debian::parse(&text)
                    .map_err(|error| format!("debian parse `{}`: {error}", path.display()))?;
                if !parsed.is_empty() {
                    used.push(name);
                    records.extend(parsed);
                }
            }
        }
        if records.is_empty() {
            let reason = if skipped.is_empty() {
                format!("manager not present (no readable Packages files in {DEBIAN_LISTS})")
            } else {
                format!(
                    "manager not present (only unsupported compressed lists in {DEBIAN_LISTS}: {})",
                    skipped.join(", ")
                )
            };
            return Ok(ManagerFetch::Absent { reason });
        }
        Ok(ManagerFetch::Records {
            source: format!("{DEBIAN_LISTS}/{}", used.join(",")),
            records,
        })
    }

    fn fetch_arch(&self) -> Result<ManagerFetch, String> {
        let dir = Path::new(ARCH_SYNC_DIR);
        if !dir.is_dir() {
            return Ok(ManagerFetch::Absent {
                reason: format!("manager not present ({ARCH_SYNC_DIR} missing)"),
            });
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|error| format!("read {ARCH_SYNC_DIR}: {error}"))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "db"))
            .collect();
        entries.sort();
        if entries.is_empty() {
            return Ok(ManagerFetch::Absent {
                reason: format!("manager not present (no *.db in {ARCH_SYNC_DIR})"),
            });
        }
        let mut records = Vec::new();
        let mut used = Vec::new();
        for path in entries {
            let bytes =
                fs::read(&path).map_err(|error| format!("read `{}`: {error}", path.display()))?;
            let parsed = ingest::arch::parse_sync_db(&bytes)
                .map_err(|error| format!("arch sync db `{}`: {error}", path.display()))?;
            if !parsed.is_empty() {
                used.push(path.display().to_string());
                records.extend(parsed);
            }
        }
        if records.is_empty() {
            return Ok(ManagerFetch::Absent {
                reason: format!("manager not present (no readable *.db in {ARCH_SYNC_DIR})"),
            });
        }
        Ok(ManagerFetch::Records {
            source: used.join(","),
            records,
        })
    }

    fn fetch_alpine(&self) -> Result<ManagerFetch, String> {
        for candidate in ALPINE_INDEX_PATHS {
            let path = Path::new(candidate);
            if !path.is_file() {
                continue;
            }
            let text = fs::read_to_string(path)
                .map_err(|error| format!("read `{}`: {error}", path.display()))?;
            let records = ingest::alpine::parse(&text)
                .map_err(|error| format!("alpine parse `{}`: {error}", path.display()))?;
            if !records.is_empty() {
                return Ok(ManagerFetch::Records {
                    source: candidate.to_string(),
                    records,
                });
            }
        }
        Ok(ManagerFetch::Absent {
            reason: format!(
                "manager not present ({} missing)",
                ALPINE_INDEX_PATHS.join(" and ")
            ),
        })
    }
}

impl RefreshRunner for HostRunner {
    fn fetch(&self, manager: Manager) -> Result<ManagerFetch, String> {
        match manager {
            Manager::Brew => self.fetch_brew(),
            Manager::Nix => self.fetch_nix(),
            Manager::Debian => self.fetch_debian(),
            Manager::Arch => self.fetch_arch(),
            Manager::Alpine => self.fetch_alpine(),
        }
    }
}

/// Run the refresh job for one manager or all five.
///
/// Writes `<cache>/pkg/<manager>.json` for each present manager, records `@refreshed` from the
/// store timestamp, and holds the `pkg-refresh` lock entry for the duration.
pub fn refresh(
    store: &Store,
    runner: &dyn RefreshRunner,
    manager: Option<Manager>,
) -> Result<RefreshReport, CodexError> {
    let _lock = JobLock::acquire(store.cache_root(), REFRESH_JOB)?;
    let refreshed_at = utc_now_iso8601();
    let managers = match manager {
        Some(manager) => vec![manager],
        None => Manager::ALL.to_vec(),
    };
    let mut results = Vec::with_capacity(managers.len());
    for item in managers {
        let started = Instant::now();
        let outcome = runner.fetch(item);
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let result = match outcome {
            Ok(ManagerFetch::Records { source, records }) => {
                let pending = ManagerStore::new(item, Some(refreshed_at.clone()), source, records);
                let written = store.write_manager(&pending)?;
                ManagerRefresh {
                    manager: item.as_str().to_string(),
                    status: "refreshed".to_string(),
                    count: written.count,
                    source: Some(written.source),
                    refreshed_at: written.refreshed_at,
                    store: Some(store.manager_path(item).display().to_string()),
                    reason: None,
                    elapsed_ms,
                }
            }
            Ok(ManagerFetch::Absent { reason }) => ManagerRefresh {
                manager: item.as_str().to_string(),
                status: "absent".to_string(),
                count: 0,
                source: None,
                refreshed_at: None,
                store: None,
                reason: Some(reason),
                elapsed_ms,
            },
            Err(reason) => ManagerRefresh {
                manager: item.as_str().to_string(),
                status: "error".to_string(),
                count: 0,
                source: None,
                refreshed_at: None,
                store: None,
                reason: Some(reason),
                elapsed_ms,
            },
        };
        results.push(result);
    }
    Ok(RefreshReport {
        schema_version: SCHEMA_VERSION,
        refreshed_at,
        cache_root: store.cache_root().display().to_string(),
        managers: results,
    })
}

/// Current UTC time as ISO-8601 `YYYY-MM-DDTHH:MM:SSZ` (no external crate).
pub fn utc_now_iso8601() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let day_seconds = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3600;
    let minute = (day_seconds % 3600) / 60;
    let second = day_seconds % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

enum CommandOutcome {
    Ok(String),
    Missing,
    Failed(String),
}

fn run_command(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
    timeout: Duration,
) -> CommandOutcome {
    let workdir = std::env::temp_dir().join(format!("codex-pkg-{}-{program}", std::process::id()));
    if let Err(error) = fs::create_dir_all(&workdir) {
        return CommandOutcome::Failed(format!("cannot create temp cwd: {error}"));
    }
    let stdout_path = workdir.join("stdout");
    let stderr_path = workdir.join("stderr");
    let stdout = match File::create(&stdout_path) {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_dir_all(&workdir);
            return CommandOutcome::Failed(format!("cannot create stdout file: {error}"));
        }
    };
    let stderr = match File::create(&stderr_path) {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_dir_all(&workdir);
            return CommandOutcome::Failed(format!("cannot create stderr file: {error}"));
        }
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(&workdir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = fs::remove_dir_all(&workdir);
            return CommandOutcome::Missing;
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&workdir);
            return CommandOutcome::Failed(format!("cannot spawn {program}: {error}"));
        }
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = fs::remove_dir_all(&workdir);
                    return CommandOutcome::Failed(format!(
                        "{program} timed out after {}s",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_dir_all(&workdir);
                return CommandOutcome::Failed(format!("waiting for {program}: {error}"));
            }
        }
    };
    let stdout = fs::read_to_string(&stdout_path).unwrap_or_default();
    let stderr = fs::read_to_string(&stderr_path).unwrap_or_default();
    let _ = fs::remove_dir_all(&workdir);
    if status.success() {
        CommandOutcome::Ok(stdout)
    } else {
        CommandOutcome::Failed(format!(
            "{program} exited with {}: {}",
            status.code().unwrap_or(-1),
            stderr.trim()
        ))
    }
}
