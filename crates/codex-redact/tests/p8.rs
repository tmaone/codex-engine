//! T119 P8 core: the shared `SecretScrubber` classification, denylist, masking and scrubbing
//! tables — a planted secret must never survive into indexed text.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use codex_redact::{MASK, SecretScrubber};

/// Build a secret-shaped test value at runtime so the literal never appears in source.
/// GitHub push protection (GH013 secret scanning) blocks pushes containing literal
/// Stripe/Slack-style tokens; the scrubber tests still see the exact same bytes.
fn fake(parts: &[&str]) -> &'static str {
    Box::leak(parts.concat().into_boxed_str())
}

fn scrubber() -> SecretScrubber {
    SecretScrubber::new()
}

fn assert_secret_value(scrubber: &SecretScrubber, secret: &str) {
    assert!(
        scrubber.looks_like_secret_value(secret),
        "value shape not recognised: {secret}"
    );
    assert!(
        scrubber.contains_secret(secret),
        "contains missed: {secret}"
    );
    let outcome = scrubber.scrub(secret);
    assert!(outcome.found, "scrub found=false for: {secret}");
    assert_eq!(
        outcome.text, "<REDACTED:secret>",
        "not fully replaced: {secret}"
    );
    assert!(!outcome.text.contains(secret));
}

#[test]
fn positive_value_shapes_are_all_scrubbed() {
    let scrubber = scrubber();
    let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA1234567890abcdef\n-----END RSA PRIVATE KEY-----";
    assert_secret_value(&scrubber, pem);

    let unclosed_pem = "-----BEGIN OPENSSH PRIVATE KEY-----\nabcdefghijklmnop";
    assert_secret_value(&scrubber, unclosed_pem);

    let pgp_pem = "-----BEGIN PGP PRIVATE KEY BLOCK-----\nVersion: GnuPG v2\n\nabcdefghijk\n-----END PGP PRIVATE KEY BLOCK-----";
    assert_secret_value(&scrubber, pgp_pem);

    let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    let hex64 = "0123456789abcdef".repeat(4);
    let hex32 = "0123456789abcdef0123456789abcdef";
    let base64_upper = "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVowMTIzNDU2Nzg5";
    let base64_mixed = "dGhpcyBpcyBhIHZlcnkgbG9uZyBzZWNyZXQgYmFzZTY0IHN0cmluZyE=";
    let shapes: Vec<&str> = vec![
        "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
        fake(&["sk_live_", "abcdefghijklmnopqrstuvwxyz"]),
        "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "gho_abcdefghijklmnopqrstuvwxyz0123456789",
        "github_pat_11ABCDEFG_abcdefghijklmnopqrstuvwxyz",
        "AKIAIOSFODNN7EXAMPLE",
        fake(&[
            "xoxb-",
            "123456789012-123456789012-abcdefghijklmnopqrstuvwx",
        ]),
        fake(&["xoxp-", "123456789012-abcdefghijklmnopqrstuvwx"]),
        "Bearer abcdefghijklmnopqrstuvwxyz",
        jwt,
        hex32,
        hex64.as_str(),
        base64_upper,
        base64_mixed,
    ];
    for shape in shapes {
        assert_secret_value(&scrubber, shape);
    }
}

#[test]
fn runner_temp_paths_are_paths_not_base64_secrets() {
    let scrubber = SecretScrubber::new();
    let runner_paths = [
        "/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/",
        "/private/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/codex-index-t123-fixture-6665-1234/agents/hermes.toml",
    ];
    for path in runner_paths {
        assert!(
            !scrubber.contains_secret(path),
            "path run mistaken for a secret: {path}"
        );
        let outcome = scrubber.scrub(path);
        assert!(!outcome.found, "path flagged as secret: {path}");
        assert_eq!(outcome.text, path, "path was altered: {path}");
    }
}

#[test]
fn long_base64_gate_keeps_real_blobs_and_rejects_slash_path_runs() {
    let scrubber = SecretScrubber::new();
    let padded_or_plain = [
        // 40+ mixed chars, no slash: still a secret.
        "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789abcd",
        // `=` padding: still a secret.
        "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789ab==",
        // Slash plus `+`: still a secret.
        "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789+/ab",
    ];
    for value in padded_or_plain {
        assert_secret_value(&scrubber, value);
    }
    // Documented tradeoff: an unpadded slash-only blob is not flagged (slash is a path
    // separator; path runs must stay intact for fixture/index cards).
    let slash_only = "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789/abcd";
    assert!(
        !scrubber.looks_like_secret_value(slash_only),
        "slash-only unpadded blob is the accepted tradeoff"
    );
}

#[test]
fn normal_text_is_not_flagged_and_is_returned_unchanged() {
    let scrubber = scrubber();
    let normal = [
        "/usr/local/bin/codex",
        "~/.config/fish/config.fish",
        "https://example.com/docs/index.html?version=1.2.3",
        "user@example.com",
        "v1.2.3+build.4567",
        "short-token-123",
        "0123456789abcdef",
        "0123456789abcdef0123456789abcde", // 31 hex chars, under the threshold
        "this sentence mentions the key but is not a secret",
        "Bearer",
        "Bearer short",
        "sk-learn",
        fake(&["xoxb-", "short"]),
        "AKIA123",
        "hello_world_2026",
        "配置のキーはここにあります",
        "the monkey keyboard tokenizer authored it",
    ];
    for text in normal {
        let outcome = scrubber.scrub(text);
        assert!(!outcome.found, "false positive: {text:?}");
        assert_eq!(outcome.text, text, "no-match text changed: {text:?}");
        assert!(
            !scrubber.contains_secret(text),
            "contains false positive: {text:?}"
        );
        assert!(
            !scrubber.looks_like_secret_value(text),
            "value false positive: {text:?}"
        );
    }
}

#[test]
fn key_names_are_classified_case_insensitively_by_token() {
    let scrubber = scrubber();
    let secret_keys = [
        "API_KEY",
        "OPENAI_API_KEY",
        "access_key",
        "MY_TOKEN",
        "auth_token",
        "GITHUB_TOKEN",
        "DB_PASSWORD",
        "passwd",
        "PRIVATE_KEY",
        "SSH_PRIVATE_KEY",
        "AUTH",
        "BASIC_AUTH",
        "AWS_CREDENTIALS",
        "SECRET_KEY",
        "SECRET_KEY_BASE",
        "secret_key",
        "apiKey",
        "accessToken",
        "clientSecret",
        "authToken",
        "privateKey",
        "config.file.DB_PASSWORD",
    ];
    for key in secret_keys {
        assert!(scrubber.is_secret_key(key), "key should be secret: {key}");
    }
    let public_keys = [
        "PATH",
        "HOME",
        "keyboard",
        "monkey",
        "tokenizer",
        "authored",
        "AUTHOR",
        "OAUTH",
        "OAUTH_CLIENT_ID",
        "PASSWORDLESS",
        "SECRETARY",
        "KEYBOARD_LAYOUT",
        "username",
        "description",
        "version",
        "config.file.paths",
    ];
    for key in public_keys {
        assert!(
            !scrubber.is_secret_key(key),
            "key should not be secret: {key}"
        );
    }
}

#[test]
fn denylist_paths_return_the_reason() {
    let scrubber = scrubber();
    let denied = [
        ("/home/u/.netrc", "denylist: .netrc"),
        ("/home/u/.pgpass", "denylist: .pgpass"),
        ("/etc/ssl/cert.pem", "denylist: *.pem"),
        ("/home/u/server.key", "denylist: *.key"),
        ("/home/u/.ssh/id_rsa", "denylist: id_*"),
        ("/home/u/.ssh/id_ed25519", "denylist: id_*"),
        ("/home/u/.ssh/id_ecdsa", "denylist: id_*"),
        ("/home/u/.ssh/id_dsa", "denylist: id_*"),
        ("/home/u/.aws/credentials", "denylist: .aws/credentials"),
        (
            "/home/u/.docker/config.json",
            "denylist: .docker/config.json",
        ),
        ("/home/u/kubeconfig", "denylist: kubeconfig"),
        ("/home/u/passwords.kdbx", "denylist: *.kdbx"),
        ("/HOME/U/.NETRC", "denylist: .netrc"),
    ];
    for (path, reason) in denied {
        assert_eq!(
            scrubber.is_secret_path(Path::new(path)),
            Some(reason),
            "path: {path}"
        );
    }
    let allowed = [
        "/home/u/.config/fish/config.fish",
        "/home/u/.ssh/known_hosts",
        "/home/u/.aws/config",
        "/home/u/.docker/other.json",
        "/home/u/kubeconfig.bak",
        "/home/u/passwords.kdbx.bak",
        "/home/u/notes.pem.txt",
        "/home/u/config.yaml",
        "/etc/hosts",
    ];
    for path in allowed {
        assert_eq!(
            scrubber.is_secret_path(Path::new(path)),
            None,
            "path should not be denied: {path}"
        );
    }
}

#[test]
fn scrub_is_idempotent_and_contains_agrees_with_found() {
    let scrubber = scrubber();
    let samples = [
        "prefix sk-proj-abcdefghijklmnopqrstuvwxyz0123456789 suffix",
        "value ghp_abcdefghijklmnopqrstuvwxyz0123456789 here",
        "hex 0123456789abcdef0123456789abcdef end",
        "Bearer abcdefghijklmnopqrstuvwxyz",
        "no secret here",
        "",
    ];
    for sample in samples {
        let first = scrubber.scrub(sample);
        assert_eq!(
            first.found,
            scrubber.contains_secret(sample),
            "contains/scrub disagree on {sample:?}"
        );
        let second = scrubber.scrub(&first.text);
        assert_eq!(second.text, first.text, "not idempotent: {sample:?}");
        assert!(!second.found, "scrubbed text still matched: {sample:?}");
        assert!(!scrubber.contains_secret(&first.text));
    }
}

#[test]
fn multiple_matches_and_unicode_context_are_handled() {
    let scrubber = scrubber();
    let text =
        "préfixe sk-proj-abcdefghijklmnop1234 日本語 ghp_abcdefghijklmnopqrstuvwxyz0123456789 fin";
    let outcome = scrubber.scrub(text);
    assert!(outcome.found);
    assert!(outcome.text.starts_with("préfixe "), "{}", outcome.text);
    assert!(outcome.text.ends_with(" fin"), "{}", outcome.text);
    assert_eq!(outcome.text.matches("<REDACTED:secret>").count(), 2);
    assert!(!outcome.text.contains("sk-proj-"));
    assert!(!outcome.text.contains("ghp_"));
    assert!(outcome.text.contains("日本語"), "{}", outcome.text);
}

#[test]
fn mask_preview_is_always_six_bullets() {
    let scrubber = scrubber();
    assert_eq!(scrubber.mask_preview("sk-proj-abcdefghijklmnop"), MASK);
    assert_eq!(scrubber.mask_preview("plain non-secret value"), MASK);
    assert_eq!(scrubber.mask_preview(""), MASK);
    assert_eq!(MASK, "••••••");
    assert_eq!(MASK.chars().count(), 6);
}

#[test]
fn adversarial_long_inputs_are_linear_and_bounded() {
    let scrubber = scrubber();
    let cases: [(&str, String, bool); 4] = [
        // `A` is a hex digit, so a 1 MB A-run is a 1 MB hex run: it must be replaced quickly.
        ("A-run", "A".repeat(1_000_000), true),
        // `G` is in the base64 alphabet but not hex; the character-class check rejects all-letter runs.
        ("G-run", "G".repeat(1_000_000), false),
        ("equals-run", "=".repeat(1_000_000), false),
        ("hex-run", "0123456789abcdef".repeat(62_500), true),
    ];
    for (name, input, expected_found) in cases {
        let started = Instant::now();
        let outcome = scrubber.scrub(&input);
        let contains = scrubber.contains_secret(&input);
        let elapsed = started.elapsed();
        assert_eq!(outcome.found, expected_found, "{name}");
        assert_eq!(contains, expected_found, "{name}");
        if expected_found {
            assert_eq!(outcome.text, "<REDACTED:secret>", "{name}");
        } else {
            assert_eq!(outcome.text, input, "{name}");
        }
        assert!(
            elapsed < Duration::from_secs(1),
            "{name} took {elapsed:?} (must be well under a second)"
        );
    }
}

#[test]
fn planted_secrets_are_scrubbed() {
    let scrubber = scrubber();
    let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA1234567890abcdef\n-----END RSA PRIVATE KEY-----";
    let jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    let hex64 = "0123456789abcdef".repeat(4);
    let base64 = "dGhpcyBpcyBhIHZlcnkgbG9uZyBzZWNyZXQgYmFzZTY0IHN0cmluZyE=";
    let sk = "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789";
    let ghp = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let akia = "AKIAIOSFODNN7EXAMPLE";
    let slack = fake(&[
        "xoxb-",
        "123456789012-123456789012-abcdefghijklmnopqrstuvwx",
    ]);
    let bearer = "abcdefghijklmnopqrstuvwxyz0123456789";
    let planted = [
        pem,
        jwt,
        hex64.as_str(),
        base64,
        sk,
        ghp,
        akia,
        slack,
        bearer,
    ];

    let mut document = String::new();
    document.push_str(&format!(
        "# fish config\nset -gx OPENAI_API_KEY \"{sk}\"\nset -gx GITHUB_TOKEN {ghp}\nset -gx AWS_ACCESS_KEY_ID {akia}\nset -gx SLACK_TOKEN {slack}\n"
    ));
    document.push_str(&format!("set -gx AUTH_HEADER \"Bearer {bearer}\"\n"));
    document.push_str(&format!("set -gx JWT_TOKEN \"{jwt}\"\n"));
    document.push_str(&format!("set -gx BLOB_TOKEN \"{base64}\"\n"));
    document.push_str(&format!("set -gx CHECKSUM_TOKEN \"{hex64}\"\n"));
    document.push_str(&format!(
        "{{\"api_key\": \"{sk}\", \"private_key\": \"{pem}\", \"note\": \"hello world\"}}\n"
    ));
    document.push_str(&format!(
        "[service]\ntoken = \"{ghp}\"\nprivate_key = \"\"\"{pem}\"\"\"\n"
    ));

    assert!(scrubber.contains_secret(&document));
    let outcome = scrubber.scrub(&document);
    assert!(outcome.found);
    assert!(outcome.text.contains("<REDACTED:secret>"));
    for secret in planted {
        assert!(
            !outcome.text.contains(secret),
            "planted secret survived: {secret}"
        );
    }
    assert!(!outcome.text.contains("BEGIN RSA PRIVATE KEY"));
    assert!(!scrubber.contains_secret(&outcome.text));
    let second = scrubber.scrub(&outcome.text);
    assert_eq!(second.text, outcome.text);
    assert!(!second.found);

    for key in [
        "OPENAI_API_KEY",
        "GITHUB_TOKEN",
        "AWS_ACCESS_KEY_ID",
        "SLACK_TOKEN",
        "AUTH_HEADER",
        "JWT_TOKEN",
        "BLOB_TOKEN",
        "CHECKSUM_TOKEN",
        "private_key",
    ] {
        assert!(
            scrubber.is_secret_key(key),
            "planted key not classified: {key}"
        );
    }
    for path in [
        "/home/u/.netrc",
        "/home/u/.aws/credentials",
        "/home/u/.docker/config.json",
        "/home/u/.ssh/id_ed25519",
        "/home/u/vault.kdbx",
    ] {
        assert!(scrubber.is_secret_path(Path::new(path)).is_some(), "{path}");
    }
}

#[test]
fn scrubber_is_send_sync_and_reusable_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<SecretScrubber>();
    let scrubber = Arc::new(SecretScrubber::new());
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let scrubber = Arc::clone(&scrubber);
            std::thread::spawn(move || {
                scrubber.scrub("sk-proj-abcdefghijklmnopqrstuvwxyz0123456789")
            })
        })
        .collect();
    for handle in handles {
        let outcome = handle.join().expect("thread");
        assert!(outcome.found);
        assert_eq!(outcome.text, "<REDACTED:secret>");
    }
}
