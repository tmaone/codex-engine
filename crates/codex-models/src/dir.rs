//! Model-dir resolution and file verification (spec §30.3, §30.4; the order's item 5).
//!
//! ONE root: the models root resolved by [`crate::root::resolve_root`] — `CODEX_MODELS_DIR` >
//! `CODEX_MODEL_DIR` (this module's historical name) > `[models] dir` in `config.toml` > the
//! default (`$CODEX_HOME/models`, else `<state root>/models`; T206 / ORD-202). Inside the root the
//! embedder is expected at `<root>/bge-small-en-v1.5/{model.onnx,tokenizer.json}`; a root that
//! itself holds `model.onnx` is accepted too (a user may point the env at the model folder).
//! Resolution never fails: a missing model is a recorded reason, not an error.

use std::path::{Path, PathBuf};

/// The subdirectory (and model id) under a models root.
pub const MODEL_SUBDIR: &str = "bge-small-en-v1.5";
/// The ONNX file name inside the model directory.
pub const MODEL_FILE: &str = "model.onnx";
/// The tokenizer file name inside the model directory.
pub const TOKENIZER_FILE: &str = "tokenizer.json";

/// Where the model was looked for and whether it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDir {
    /// The directory that holds (or would hold) `model.onnx` and `tokenizer.json`.
    pub dir: PathBuf,
    /// The model file path (`<dir>/model.onnx`).
    pub model_path: PathBuf,
    /// The tokenizer path (`<dir>/tokenizer.json`).
    pub tokenizer_path: PathBuf,
    /// Whether `model.onnx` exists.
    pub found: bool,
    /// Every candidate root that was tried, in order (for the degrade reason).
    pub candidates: Vec<PathBuf>,
}

impl ModelDir {
    /// The degrade reason when the model is not found: names every candidate root.
    pub fn missing_reason(&self) -> String {
        let tried: Vec<String> = self
            .candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        format!(
            "model file {MODEL_FILE} not found (looked in {})",
            tried.join(", ")
        )
    }

    /// Whether the tokenizer file exists beside the model.
    pub fn tokenizer_found(&self) -> bool {
        self.tokenizer_path.is_file()
    }
}

/// The candidate roots, from a name → value lookup (so the resolution is testable without
/// touching the process environment): the one resolved models root (T206).
pub fn candidate_roots(lookup: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    vec![crate::root::resolve_root(lookup).root]
}

/// Resolve the model directory from a name → value lookup.
pub fn resolve(lookup: &dyn Fn(&str) -> Option<String>) -> ModelDir {
    let roots = candidate_roots(lookup);
    for root in &roots {
        // `<root>/bge-small-en-v1.5/model.onnx`
        let subdir = root.join(MODEL_SUBDIR);
        if subdir.join(MODEL_FILE).is_file() {
            return model_dir(subdir, true, roots);
        }
        // `<root>/model.onnx` directly
        if root.join(MODEL_FILE).is_file() {
            return model_dir(root.clone(), true, roots);
        }
    }
    let default_dir = roots
        .last()
        .map(|root| root.join(MODEL_SUBDIR))
        .unwrap_or_else(|| PathBuf::from(MODEL_SUBDIR));
    model_dir(default_dir, false, roots)
}

/// Resolve the model directory from the process environment.
pub fn resolve_env() -> ModelDir {
    resolve(&|name| std::env::var(name).ok())
}

fn model_dir(dir: PathBuf, found: bool, candidates: Vec<PathBuf>) -> ModelDir {
    let model_path = dir.join(MODEL_FILE);
    let tokenizer_path = dir.join(TOKENIZER_FILE);
    ModelDir {
        dir,
        model_path,
        tokenizer_path,
        found,
        candidates,
    }
}

/// The sha256 of a file, lowercase hex (streamed in 64 KiB chunks).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Verify a file's sha256 against the expected digest (case-insensitive). `Ok(())` on a match;
/// `Err(reason)` on a mismatch or an unreadable file.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(format!(
            "sha256 mismatch for {}: expected {expected}, got {actual}",
            path.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'static {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        move |name| {
            owned
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn candidate_roots_is_the_one_resolved_models_root() {
        // T206: one resolver — env > config > default (the precedence is tested in `root::tests`)
        let env = env_of(&[
            ("HOME", "/home/u"),
            ("CODEX_CONFIG_HOME", "/home/u/cfg"),
            ("CODEX_MODEL_DIR", "/models"),
        ]);
        assert_eq!(candidate_roots(&env), vec![PathBuf::from("/models")]);
        let env = env_of(&[("HOME", "/home/u"), ("CODEX_STATE_DIR", "/home/u/state")]);
        assert_eq!(
            candidate_roots(&env),
            vec![PathBuf::from("/home/u/.codex/models")]
        );
    }

    #[test]
    fn resolve_finds_a_model_under_any_candidate_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().join("models");
        let subdir = root.join(MODEL_SUBDIR);
        std::fs::create_dir_all(&subdir).expect("mkdir");
        std::fs::write(subdir.join(MODEL_FILE), b"not really onnx").expect("write");
        let root_text = root.to_string_lossy().to_string();
        let subdir_text = subdir.to_string_lossy().to_string();
        let env = env_of(&[
            ("HOME", "/nonexistent-home"),
            ("CODEX_MODEL_DIR", &root_text),
        ]);
        let resolved = resolve(&env);
        assert!(resolved.found);
        assert_eq!(resolved.dir, subdir);
        assert!(resolved.model_path.ends_with("model.onnx"));
        // a root pointing directly at the model folder is accepted
        let env = env_of(&[
            ("HOME", "/nonexistent-home"),
            ("CODEX_MODEL_DIR", &subdir_text),
        ]);
        let resolved = resolve(&env);
        assert!(resolved.found);
        assert_eq!(resolved.dir, subdir);
    }

    #[test]
    fn missing_model_reports_the_candidates_and_never_fails() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let home = tmp.path().to_string_lossy().to_string();
        let nope = tmp.path().join("nope").to_string_lossy().to_string();
        let env = env_of(&[("HOME", &home), ("CODEX_MODEL_DIR", &nope)]);
        let resolved = resolve(&env);
        assert!(!resolved.found);
        let reason = resolved.missing_reason();
        assert!(reason.contains("model.onnx not found"), "{reason}");
        assert!(reason.contains("nope"), "{reason}");
    }

    #[test]
    fn sha256_verifies_and_reports_mismatch() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let file = tmp.path().join("f");
        std::fs::write(&file, b"abc").expect("write");
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_file(&file).expect("hash"), expected);
        assert!(verify_sha256(&file, expected).is_ok());
        let error = verify_sha256(&file, &"0".repeat(64)).expect_err("mismatch");
        assert!(error.contains("sha256 mismatch"), "{error}");
    }
}
