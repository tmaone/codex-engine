//! T191 (convergence F) — the Linux Secret Service keyring backend, exercised on the CI Linux leg.
//!
//! Compiles everywhere (`#![cfg(target_os = "linux")]` leaves an empty test binary elsewhere). On
//! Linux this asserts the seam's contract: the backend is `secret-service` when a session bus is
//! reachable and `file` otherwise; an absent item is `Ok(None)`; a failure from the native store
//! is a typed error (`SecretsError::Keychain` or `SecretsError::KeychainLocked` — the mapping to
//! `E_KEYRING_LOCKED` lives in `codex_netnode::keystore::store_error`), never a panic. CI runners
//! have no session bus, so the fallback path is the one exercised there; the native path is
//! covered by `cfg(test)` unit tests of the shared lock-message rule on every platform.
#![cfg(target_os = "linux")]

use codex_secrets::keychain;

#[test]
fn linux_keyring_backend_is_secret_service_or_the_file_fallback() {
    let backend = keychain::backend();
    assert!(
        backend == "secret-service" || backend == "file",
        "unexpected backend `{backend}`"
    );
    // a lookup of an item nobody stored: None, or a typed error (a locked collection) — no panic
    match keychain::get("dev.codex.engine.test", "absent") {
        Ok(None) => {}
        Ok(Some(value)) => panic!("an absent item came back as {value:?}"),
        Err(error) => {
            let text = error.to_string();
            assert!(
                text.contains("keychain") || text.contains("secret-service"),
                "unexpected error text: {text}"
            );
        }
    }
}

// The file-seam round trip (CODEX_KEYCHAIN_FILE) is exercised from the CLI tests
// (`crates/codex-cli/tests/m91a.rs`), which can set the variable on a child process without
// `unsafe` (the workspace denies `unsafe_code`, so an integration test here cannot set it).
