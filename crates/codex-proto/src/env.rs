//! Process-environment hygiene for the `env` domain (§7.5, §9.6).
//!
//! Some operating systems inject runtime-internal variables into a process's own environment
//! when a framework initialises (on macOS CoreFoundation adds `__CF_USER_TEXT_ENCODING` the
//! moment any CF call runs — e.g. `chrono`'s timezone lookup). Those variables are not user
//! environment: they depend on which libraries a process happened to load, differ between the
//! CLI and the daemon, and would make `env.*` non-deterministic across hosts. The `env` domain
//! excludes them at the snapshot boundary so the cells stay a function of what the user set.

/// True when `name` is an OS/framework runtime-internal variable that must not appear in the
/// `env` domain (macOS `__CF_*`, and the `__CFBundleIdentifier`-style CF keys).
///
/// The predicate is intentionally narrow: only the double-underscore `__CF` namespace CoreFoundation
/// writes into the process environment; no user variable uses it.
pub fn is_runtime_env_key(name: &str) -> bool {
    name.starts_with("__CF")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_runtime_keys_are_excluded_and_user_keys_kept() {
        assert!(is_runtime_env_key("__CF_USER_TEXT_ENCODING"));
        assert!(is_runtime_env_key("__CFBundleIdentifier"));
        assert!(!is_runtime_env_key("PATH"));
        assert!(!is_runtime_env_key("HOME"));
        assert!(!is_runtime_env_key("CODEX_TEST_VALUE"));
        assert!(!is_runtime_env_key("_CF_X"));
    }
}
