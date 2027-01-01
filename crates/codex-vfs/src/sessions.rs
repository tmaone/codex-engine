//! The `sessions` source — the session journals as files (ORD-192 / T196).
//!
//! One file per session in the session root (`<id>.session`): the journal itself, its first line
//! the card (§22.4). The store is the journal root that `codex session` uses (a `.session` file per
//! session under the root), listed through `codex_journal::catalog`; the files are read-only.

use std::path::{Path, PathBuf};

use crate::ro::{RoTree, ro_volume};

/// The `sessions` source: the session root's journals, one file per session.
#[derive(Debug, Clone)]
pub struct SessionsSource {
    tree: RoTree,
}

impl SessionsSource {
    /// Open the sessions of `root` (`$CODEX_SESSION_DIR` or `<state>/sessions`).
    pub fn open(root: &Path) -> Result<Self, String> {
        if !root.is_dir() {
            return Err(format!(
                "the session root `{}` is not a directory",
                root.display()
            ));
        }
        let mut tree = RoTree::new("sessions");
        for card in codex_journal::catalog::list(root) {
            let path = PathBuf::from(&card.path);
            let path = if path.is_absolute() {
                path
            } else {
                root.join(path)
            };
            if !path.is_file() {
                continue;
            }
            let name = if card.id.is_empty() {
                path.file_stem()
                    .map(|stem| format!("{}.session", stem.to_string_lossy()))
                    .unwrap_or_default()
            } else {
                format!("{}.session", card.id)
            };
            if name.is_empty() || name == ".session" {
                continue;
            }
            tree.backing(&name, path);
        }
        Ok(Self { tree })
    }

    /// The source's name.
    pub fn name(&self) -> &str {
        self.tree.name()
    }

    /// The number of sessions listed.
    pub fn count(&self) -> usize {
        self.tree.file_count()
    }
}

ro_volume!(SessionsSource);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Volume;

    #[test]
    fn the_session_journals_are_listed_one_file_per_session() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("sessions");
        std::fs::create_dir_all(&root).expect("dir");
        let writer = codex_journal::writer::SessionWriter::create(
            &root,
            codex_journal::writer::SessionMeta::at("/tmp"),
        )
        .expect("create a session");
        let id = writer.id().to_string();
        let path = writer.path().to_path_buf();
        drop(writer);
        let journal = std::fs::read_to_string(&path).expect("the journal file");
        let source = SessionsSource::open(&root).expect("open");
        let entries = source.readdir("/").expect("readdir");
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec![format!("{id}.session")], "{entries:?}");
        let bytes = source
            .read(&format!("/{id}.session"), 0, 1 << 20)
            .expect("read the journal");
        assert_eq!(String::from_utf8_lossy(&bytes), journal);
        assert!(journal.starts_with('{'), "the card is the first line");
        assert!(matches!(
            source.create("/new.session", 0o644),
            Err(crate::VfsError::ReadOnly)
        ));
        assert!(SessionsSource::open(&temp.path().join("absent")).is_err());
    }
}
