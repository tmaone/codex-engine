//! Mode enforcement: the vault directory is 0700 and the file 0600; a looser file is refused.

use std::path::Path;

use crate::error::{Result, SecretsError};

#[cfg(unix)]
fn mode_of(path: &Path) -> Result<u32> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path)
        .map_err(|error| SecretsError::Io(format!("{}: {error}", path.display())))?;
    Ok(meta.permissions().mode() & 0o777)
}

/// Create the parent directory (0700) of `path` when missing and tighten it.
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path)
        .map_err(|error| SecretsError::Io(format!("{}: {error}", path.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| SecretsError::Io(format!("chmod {}: {error}", path.display())))?;
    }
    Ok(())
}

/// Set the file mode to 0600.
pub fn tighten_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|error| SecretsError::Io(format!("chmod {}: {error}", path.display())))?;
    }
    Ok(())
}

/// Refuse a vault file that group or others can read or write.
pub fn check_private_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        let mode = mode_of(path)?;
        if mode & 0o077 != 0 {
            return Err(SecretsError::Perms(format!(
                "`{}` is mode {:o}; refusing a group/world-accessible vault (chmod 600 it)",
                path.display(),
                mode
            )));
        }
    }
    Ok(())
}

/// Write `bytes` atomically (temp file 0600 in the same directory, then rename) and leave the
/// target at 0600; the directory is created 0700.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| SecretsError::Io(format!("{} has no parent directory", path.display())))?;
    ensure_private_dir(parent)?;
    let temp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("vault"),
        std::process::id()
    ));
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|error| SecretsError::Io(format!("{}: {error}", temp.display())))?;
        file.write_all(bytes)
            .map_err(|error| SecretsError::Io(format!("{}: {error}", temp.display())))?;
        file.sync_all()
            .map_err(|error| SecretsError::Io(format!("{}: {error}", temp.display())))?;
    }
    #[cfg(not(unix))]
    std::fs::write(&temp, bytes)
        .map_err(|error| SecretsError::Io(format!("{}: {error}", temp.display())))?;
    std::fs::rename(&temp, path)
        .map_err(|error| SecretsError::Io(format!("{}: {error}", path.display())))?;
    tighten_file(path)
}
