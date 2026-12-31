//! Write addresses (§7.5, §24.1): `config."<file>"<.path>` and the `shell.fish.*` views.
//!
//! Two forms are accepted:
//!
//! * **`config."<file>"<.path>`** — the primary form. The file is double-quoted (a path, `~` and
//!   `$HOME` expanded against `$HOME`), the rest of the address is the path inside the document
//!   (`config."~/.config/fish/config.fish".PATH`, `config."~/app.toml".daemon.workers`). The
//!   adapter comes from the file's extension.
//! * **shell views** — aliases over the fish config directory (`$XDG_CONFIG_HOME/fish`, else
//!   `~/.config/fish`):
//!   * `shell.fish.config.<path>` → `config.fish`; the first segment `paths` is accepted as the
//!     alias of `PATH` (§24.1's `shell.fish.config.paths` example);
//!   * `shell.fish.confd.<name>.<path>` → `conf.d/<name>.fish`;
//!   * `shell.fish.functions.<name>` → `functions/<name>.fish`, cell = the function block named
//!     `<name>` (`root.<name>`).
//!
//! The gate's `root` for containment is the fish config directory for a shell view, and the
//! canonical parent directory of the file for `config."<file>"`. An address in neither form is
//! `E_PARSE` with a hint showing both forms.

use std::path::{Path, PathBuf};

use codex_proto::{CellPath, CodexError, ErrorCode, ErrorPayload, SegmentKind, parse_path};

/// The environment the address resolver reads: `$HOME` (for `~`) and `$XDG_CONFIG_HOME`.
#[derive(Debug, Clone, Default)]
pub(crate) struct AddressEnv {
    /// `$HOME`.
    pub(crate) home: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME`, when set and non-empty.
    pub(crate) xdg_config_home: Option<PathBuf>,
}

impl AddressEnv {
    /// Read the environment (`HOME`, `XDG_CONFIG_HOME`).
    pub(crate) fn from_env() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let xdg = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        Self {
            home,
            xdg_config_home: xdg,
        }
    }

    /// The fish config directory: `$XDG_CONFIG_HOME/fish`, else `~/.config/fish`.
    pub(crate) fn fish_dir(&self) -> Option<PathBuf> {
        if let Some(xdg) = &self.xdg_config_home {
            return Some(xdg.join("fish"));
        }
        self.home.as_ref().map(|home| home.join(".config/fish"))
    }
}

/// A resolved write address: the file, the in-file cell (`root.*`) and the gate's `root`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Address {
    /// The file path (absolute; `~`/`$HOME` expanded; not yet canonicalized).
    pub(crate) file: PathBuf,
    /// The in-file cell: `root.<path>` for the adapter.
    pub(crate) cell: CellPath,
    /// The gate's containment root: the fish config dir, or the file's parent directory.
    pub(crate) root: PathBuf,
}

/// The hint shown for any address that is not one of the accepted forms.
pub(crate) const FORMS_HINT: &str = "addresses: `config.\"<file>\".<path>` (e.g. \
config.\"~/.config/fish/config.fish\".PATH) or a shell view: `shell.fish.config.<path>`, \
`shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`";

fn parse_error(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Parse, message).with_hint(FORMS_HINT))
}

/// Resolve an address string into its file, in-file cell and gate root.
pub(crate) fn resolve(addr: &str, env: &AddressEnv) -> Result<Address, CodexError> {
    let trimmed = addr.trim();
    if trimmed.is_empty() {
        return Err(parse_error("an address is required"));
    }
    let path = parse_path(trimmed).map_err(|err| {
        parse_error(format!(
            "`{trimmed}` is not a write address: {}",
            err.message
        ))
    })?;
    match path.root.as_str() {
        "config" => resolve_config(trimmed, &path, env),
        "shell" => resolve_shell(trimmed, &path, env),
        other => Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Parse,
                format!(
                    "`{trimmed}` is not a write address: the root `{other}` is not writable in M1"
                ),
            )
            .with_hint(FORMS_HINT),
        )),
    }
}

fn key_of(segment: &codex_proto::Segment) -> Option<String> {
    match &segment.kind {
        SegmentKind::Key(name) => Some(name.clone()),
        _ => None,
    }
}

/// `config."<file>"<.path>`.
fn resolve_config(trimmed: &str, path: &CellPath, env: &AddressEnv) -> Result<Address, CodexError> {
    let Some(first) = path.segments.first().and_then(key_of) else {
        return Err(parse_error(format!(
            "`{trimmed}`: `config` needs a quoted file (`config.\"<file>\".<path>`)"
        )));
    };
    let file = expand_file(&first, env, trimmed)?;
    let rest = &path.segments[1..];
    if rest.is_empty() {
        return Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Parse,
                format!("`{trimmed}`: a config address needs a path inside the file"),
            )
            .with_hint(FORMS_HINT),
        ));
    }
    let cell = CellPath {
        root: "root".to_string(),
        segments: rest.to_vec(),
    };
    let root = file
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| parse_error(format!("`{trimmed}`: the file has no parent directory")))?;
    Ok(Address { file, cell, root })
}

/// Expand `~` and `$HOME` in the file part of a config address; require an absolute path.
fn expand_file(raw: &str, env: &AddressEnv, trimmed: &str) -> Result<PathBuf, CodexError> {
    if raw == "~" || raw == "$HOME" {
        return Err(parse_error(format!(
            "`{trimmed}`: `{raw}` is a directory, not a file path"
        )));
    }
    let rest = raw
        .strip_prefix("~/")
        .or_else(|| raw.strip_prefix("$HOME/"));
    if let Some(rest) = rest {
        let home = env.home.as_ref().ok_or_else(|| {
            parse_error(format!(
                "`{trimmed}`: cannot expand `~`/`$HOME` (HOME is not set)"
            ))
        })?;
        let expanded = home.join(rest);
        if !expanded.is_absolute() {
            return Err(parse_error(format!(
                "`{trimmed}`: HOME is not an absolute path"
            )));
        }
        return Ok(expanded);
    }
    if raw.starts_with('~') || raw.starts_with('$') {
        return Err(parse_error(format!(
            "`{trimmed}`: only `~/…` and `$HOME/…` are expanded"
        )));
    }
    let file = PathBuf::from(raw);
    if !file.is_absolute() {
        return Err(CodexError::Coded(
            ErrorPayload::new(
                ErrorCode::Parse,
                format!("`{trimmed}`: the file path `{raw}` is not absolute"),
            )
            .with_hint(FORMS_HINT),
        ));
    }
    Ok(file)
}

/// `shell.fish.config.<path>`, `shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`.
fn resolve_shell(trimmed: &str, path: &CellPath, env: &AddressEnv) -> Result<Address, CodexError> {
    let fish_dir = env.fish_dir().ok_or_else(|| {
        parse_error(format!(
            "`{trimmed}`: cannot locate the fish config directory (HOME and XDG_CONFIG_HOME are \
             unset)"
        ))
    })?;
    let names: Vec<Option<String>> = path.segments.iter().map(key_of).collect();
    let Some(Some(first)) = names.first() else {
        return Err(parse_error(format!("`{trimmed}`: expected `shell.fish.…`")));
    };
    // zsh / bash rc views (T170): `shell.zsh.config.<path>`, `shell.bash.config.<path>`, and the
    // `shell.config.zsh.<path>` spelling the order uses — one cell, one adapter (zsh / bash)
    let (program, view_offset) = if first == "config" {
        match names.get(1).cloned().flatten() {
            Some(shell) if shell == "zsh" || shell == "bash" => (shell, 1usize),
            _ => {
                return Err(parse_error(format!(
                    "`{trimmed}`: expected `shell.config.zsh.<path>` or `shell.config.bash.<path>`"
                )));
            }
        }
    } else {
        (first.clone(), 0usize)
    };
    if program == "zsh" || program == "bash" {
        let home = env.home.clone().ok_or_else(|| {
            parse_error(format!(
                "`{trimmed}`: cannot locate the home directory (HOME is unset)"
            ))
        })?;
        let view_at = 1 + view_offset;
        let Some(Some(view)) = names.get(view_at) else {
            return Err(parse_error(format!(
                "`{trimmed}`: missing shell view (`config`)"
            )));
        };
        if view != "config" {
            return Err(parse_error(format!(
                "`{trimmed}`: the `{program}` view has only `config` (its rc file)"
            )));
        }
        let rest_start = view_at + 1;
        let rest = &path.segments[rest_start..];
        if rest.is_empty() {
            return Err(parse_error(format!(
                "`{trimmed}`: `shell.{program}.config.<path>` needs a cell path"
            )));
        }
        let file = if program == "zsh" {
            home.join(".zshrc")
        } else {
            home.join(".bashrc")
        };
        return Ok(Address {
            file,
            cell: CellPath {
                root: "root".to_string(),
                segments: rest.to_vec(),
            },
            root: home,
        });
    }
    if program != "fish" {
        return Err(parse_error(format!(
            "`{trimmed}`: unknown shell `{program}` (expected `fish`, `zsh` or `bash`)"
        )));
    }
    let Some(Some(view)) = names.get(1) else {
        return Err(parse_error(format!(
            "`{trimmed}`: missing shell view (`config`, `confd`, `functions`)"
        )));
    };
    match view.as_str() {
        "config" => {
            let rest = &path.segments[2..];
            if rest.is_empty() {
                return Err(parse_error(format!(
                    "`{trimmed}`: `shell.fish.config.<path>` needs a cell path"
                )));
            }
            let mut cell_segments = rest.to_vec();
            if let Some(kind) = cell_segments.first_mut().map(|s| &mut s.kind)
                && let SegmentKind::Key(name) = kind
                && name == "paths"
            {
                *name = "PATH".to_string();
            }
            Ok(Address {
                file: fish_dir.join("config.fish"),
                cell: CellPath {
                    root: "root".to_string(),
                    segments: cell_segments,
                },
                root: fish_dir,
            })
        }
        "confd" => {
            let rest = &path.segments[2..];
            if rest.len() < 2 {
                return Err(parse_error(format!(
                    "`{trimmed}`: expected `shell.fish.confd.<name>.<path>`"
                )));
            }
            let Some(name) = names.get(2).cloned().flatten() else {
                return Err(parse_error(format!(
                    "`{trimmed}`: expected a conf.d file name"
                )));
            };
            check_name(&name, trimmed)?;
            let rest = &rest[1..];
            Ok(Address {
                file: fish_dir.join("conf.d").join(format!("{name}.fish")),
                cell: CellPath {
                    root: "root".to_string(),
                    segments: rest.to_vec(),
                },
                root: fish_dir,
            })
        }
        "functions" => {
            let rest = &path.segments[2..];
            if rest.len() != 1 {
                return Err(parse_error(format!(
                    "`{trimmed}`: expected `shell.fish.functions.<name>`"
                )));
            }
            let Some(name) = names.get(2).cloned().flatten() else {
                return Err(parse_error(format!(
                    "`{trimmed}`: expected a function name"
                )));
            };
            check_name(&name, trimmed)?;
            Ok(Address {
                file: fish_dir.join("functions").join(format!("{name}.fish")),
                cell: CellPath {
                    root: "root".to_string(),
                    segments: vec![path.segments[2].clone()],
                },
                root: fish_dir,
            })
        }
        other => Err(parse_error(format!(
            "`{trimmed}`: unknown shell view `{other}` (expected `config`, `confd` or `functions`)"
        ))),
    }
}

fn check_name(name: &str, trimmed: &str) -> Result<(), CodexError> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return Err(parse_error(format!(
            "`{trimmed}`: `{name}` is not a valid file name"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(home: &str) -> AddressEnv {
        AddressEnv {
            home: Some(PathBuf::from(home)),
            xdg_config_home: None,
        }
    }

    #[test]
    fn config_address_expands_and_splits() {
        let resolved = resolve(
            "config.\"~/.config/fish/config.fish\".PATH",
            &env("/Users/t"),
        )
        .unwrap();
        assert_eq!(
            resolved.file,
            PathBuf::from("/Users/t/.config/fish/config.fish")
        );
        assert_eq!(resolved.cell.to_string(), "root.PATH");
        assert_eq!(resolved.root, PathBuf::from("/Users/t/.config/fish"));

        let resolved =
            resolve("config.\"/abs/app.toml\".daemon.workers", &env("/Users/t")).unwrap();
        assert_eq!(resolved.file, PathBuf::from("/abs/app.toml"));
        assert_eq!(resolved.cell.to_string(), "root.daemon.workers");
        assert_eq!(resolved.root, PathBuf::from("/abs"));

        let resolved = resolve("config.\"$HOME/x/app.json\".a.b", &env("/Users/t")).unwrap();
        assert_eq!(resolved.file, PathBuf::from("/Users/t/x/app.json"));
        assert_eq!(resolved.cell.to_string(), "root.a.b");
    }

    #[test]
    fn config_address_rejects_bad_forms() {
        let e = env("/Users/t");
        for bad in [
            "config.\"~/x.toml\"",
            "config.\"relative/x.toml\".a",
            "config.\"~/x.toml\".",
            "env.PATH",
            "not an address",
            "",
            "config.\"~other/x.toml\".a",
        ] {
            let err = resolve(bad, &e).expect_err(bad);
            assert_eq!(err.code(), ErrorCode::Parse, "{bad}");
            let h = err.to_payload().hint.unwrap_or_default();
            assert!(h.contains("config.\"<file>\".<path>"), "{bad}: {h}");
        }
    }

    #[test]
    fn shell_views_resolve_against_xdg_or_home() {
        let e = env("/Users/t");
        let resolved = resolve("shell.fish.config.paths", &e).unwrap();
        assert_eq!(
            resolved.file,
            PathBuf::from("/Users/t/.config/fish/config.fish")
        );
        assert_eq!(resolved.cell.to_string(), "root.PATH");
        assert_eq!(resolved.root, PathBuf::from("/Users/t/.config/fish"));

        let resolved = resolve("shell.fish.config.EDITOR", &e).unwrap();
        assert_eq!(resolved.cell.to_string(), "root.EDITOR");

        let xdg = AddressEnv {
            home: Some(PathBuf::from("/Users/t")),
            xdg_config_home: Some(PathBuf::from("/xdg")),
        };
        let resolved = resolve("shell.fish.confd.env.PATH", &xdg).unwrap();
        assert_eq!(resolved.file, PathBuf::from("/xdg/fish/conf.d/env.fish"));
        assert_eq!(resolved.cell.to_string(), "root.PATH");
        assert_eq!(resolved.root, PathBuf::from("/xdg/fish"));

        let resolved = resolve("shell.fish.functions.codex-refresh", &xdg).unwrap();
        assert_eq!(
            resolved.file,
            PathBuf::from("/xdg/fish/functions/codex-refresh.fish")
        );
        assert_eq!(resolved.cell.to_string(), "root.codex-refresh");
    }

    #[test]
    fn shell_view_rejects_bad_forms() {
        let e = env("/Users/t");
        for bad in [
            "shell.fish",
            "shell.fish.config",
            "shell.fish.confd.name",
            "shell.fish.functions",
            "shell.fish.functions.a.b",
            "shell.fish.other.x",
            // T170: `shell.zsh.config.x` / `shell.bash.config.x` are valid now; other zsh views
            // and shells are not
            "shell.zsh.confd.x",
            "shell.zsh",
            "shell.bash.other.x",
            "shell.config.fish.x",
        ] {
            let err = resolve(bad, &e).expect_err(bad);
            assert_eq!(err.code(), ErrorCode::Parse, "{bad}");
        }
    }

    #[test]
    fn equivalent_forms_give_the_same_file_and_cell() {
        let e = env("/Users/t");
        let direct = resolve("config.\"~/.config/fish/config.fish\".PATH", &e).unwrap();
        let view = resolve("shell.fish.config.paths", &e).unwrap();
        assert_eq!(direct.file, view.file);
        assert_eq!(direct.cell.to_string(), view.cell.to_string());
        assert_eq!(direct.root, view.root);
    }
}
