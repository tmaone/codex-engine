//! T192 (ORD-188) — the network parsers fuzzed: DRISL decode, invite and ticket parse, share
//! manifest parse, dispatch script parse. Each target runs a seeded corpus (valid shapes mutated)
//! plus random and syntax-byte payloads, within a bounded budget; a panic fails the test and the
//! fix belongs in the parser.
//!
//! The CI budget is `Budget::ci` (1500 cases, 5 s per target). `CODEX_FUZZ_ITERATIONS` /
//! `CODEX_FUZZ_SECONDS` raise it for the run recorded in `tests/HARDENING-EXIT.md`; each target
//! prints the case count with `--nocapture`.

use std::time::Instant;

use codex_fuzz::{Budget, Rng};

/// The valid samples each target mutates, plus pure random/syntax payloads. One case in four
/// hands a shape through verbatim, so the deep path (a successful parse) is reached too.
fn corpus(shapes: &[&[u8]], rng: &mut Rng, budget: &Budget, mut check: impl FnMut(&[u8])) -> usize {
    let started = Instant::now();
    let mut cases = 0usize;
    while !budget.spent(cases, started) {
        let payload = match rng.below(4) {
            0 => rng.bytes(64),
            1 => rng.syntax(96),
            2 => {
                let pick = rng.below(shapes.len());
                rng.mutate(shapes[pick])
            }
            _ => shapes[rng.below(shapes.len())].to_vec(),
        };
        check(&payload);
        cases += 1;
    }
    cases
}

/// DRISL decode: arbitrary bytes; anything accepted must be canonical — re-encoding the decoded
/// value reproduces the input byte for byte (the decoder refuses non-shortest arguments, floats
/// and map orders).
#[test]
fn fuzz_drisl_decode_is_total_and_accepted_bytes_are_canonical() {
    let shapes: &[&[u8]] = &[
        b"\xa1\x63key\x63val",                                   // {"key": "val"}
        b"\xa1\x61a\xf9\x3c\x00",                                // {"a": 1.0}
        b"\x82\xf9\x3c\x00\xfb\x3f\xb9\x99\x99\x99\x99\x99\x9a", // [1.0, 0.1]
        b"\x83\x01\x61a\x61b",
        b"\x81\x81\x01",
        b"\xa2\x61a\x01\x61b\x82\xf5\xf6",
        b"\xf9\x3e\x00",
        b"\xfa\x47\xc3\x50\x00",
    ];
    let mut rng = Rng::new(0xD125_1921);
    let budget = Budget::from_env(0xD125_1921);
    let mut rejected = 0usize;
    let mut accepted = 0usize;
    let cases = corpus(
        shapes,
        &mut rng,
        &budget,
        |payload| match codex_netnode::drisl::decode(payload) {
            Ok(value) => {
                accepted += 1;
                assert_eq!(
                    codex_netnode::drisl::encode(&value),
                    payload,
                    "an accepted DRISL payload must re-encode to the same bytes: {payload:02x?}"
                );
            }
            Err(_) => rejected += 1,
        },
    );
    eprintln!(
        "fuzz drisl_decode: {cases} cases ({accepted} accepted, {rejected} rejected), no panic"
    );
    assert!(cases > 0);
}

/// Invite and ticket parse: arbitrary text → the libp2p ticket parser and the ticket predicates;
/// arbitrary JSON → `SignedInvite::from_json`; arbitrary DRISL → `SignedInvite::from_value` /
/// `Invite::from_value`.
#[test]
fn fuzz_invite_and_ticket_parse_never_panics() {
    use codex_netnode::drisl;
    use codex_netnode::identity::NodeKey;
    use codex_netnode::invite::{Invite, SignedInvite};
    use codex_netnode::iroh_transport;
    use codex_netnode::libp2p_transport;
    use codex_netnode::transport;

    let key = NodeKey::from_seed(&[7u8; 32]);
    let invite = SignedInvite::create(
        &key,
        "demo",
        vec!["member".to_string()],
        1,
        3600,
        1_700_000_000,
    )
    .expect("create invite");
    let invite_json = serde_json::to_vec(&invite.to_json()).expect("invite json");
    let invite_drisl = drisl::encode(&invite.to_value());
    let shapes: Vec<Vec<u8>> = vec![
        invite_json,
        invite_drisl,
        b"libp2p:/ip4/127.0.0.1/tcp/4001".to_vec(),
        b"/ip4/127.0.0.1/udp/4001/quic-v1".to_vec(),
        b"libp2p:/ip4/10.0.0.2/tcp/4001/p2p/12D3KooWQYV9dGMFoRzNStwpXztXaBUjtPqi6aU76ZgUriHhKust"
            .to_vec(),
        b"iroh:{\"node\":\"x\"}".to_vec(),
    ];
    let shape_refs: Vec<&[u8]> = shapes.iter().map(Vec::as_slice).collect();
    let mut rng = Rng::new(0x1A71_1922);
    let budget = Budget::from_env(0x1A71_1922);
    let mut parsed = 0usize;
    let cases = corpus(&shape_refs, &mut rng, &budget, |payload| {
        if let Ok(text) = std::str::from_utf8(payload) {
            let _ = libp2p_transport::parse_ticket(text);
            let _ = libp2p_transport::is_ticket(text);
            let _ = transport::is_iroh_ticket(text);
            let _ = iroh_transport::is_ticket(text);
        }
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(payload) {
            if let Ok(signed) = SignedInvite::from_json(&json) {
                parsed += 1;
                let _ = signed.to_json();
            }
            let _ = Invite::from_value(&drisl::Value::from_json(&json));
        }
        if let Ok(value) = drisl::decode(payload)
            && let Ok(signed) = SignedInvite::from_value(&value)
        {
            parsed += 1;
            let _ = signed.to_value();
        }
    });
    eprintln!("fuzz invite_ticket_parse: {cases} cases ({parsed} verified invites), no panic");
    assert!(cases > 0);
}

/// Share manifest parse: arbitrary JSON → `Share` (serde), `manifest_entries`, `validate_workspace`
/// and `manifest_json`; arbitrary DRISL → its JSON shape → `manifest_entries`.
#[test]
fn fuzz_share_manifest_parse_never_panics() {
    use codex_netnode::drisl;
    use codex_netnode::share::{self, Share};

    let shell: Share = serde_json::from_str(
        r#"{"name":"demo","kind":"files","mode":"sync","visibility":"private","path":"/tmp/demo","key":""}"#,
    )
    .expect("a minimal share");
    let manifest = share::manifest_json(&shell, true);
    let manifest_bytes = serde_json::to_vec(&manifest).expect("manifest json");
    let stored_share = serde_json::to_vec(&shell).expect("stored share json");
    let encrypted: Share = serde_json::from_str(
        r#"{"name":"priv","kind":"files","mode":"sync","visibility":"private","path":"/tmp/priv","key":"k","files":{"a.txt":{"path":"a.txt","hash":"h","size":3,"mtime":1,"kind":"file","blocks":["b"]}}}"#,
    )
    .expect("a share with files");
    let encrypted_bytes =
        serde_json::to_vec(&share::manifest_json(&encrypted, true)).expect("manifest");
    let workspace: Share = serde_json::from_str(
        r#"{"name":"ws","kind":"workspace","paths":["a"],"require_replicas":1,"mode":"sync","visibility":"private","path":"/tmp/ws","key":""}"#,
    )
    .expect("a workspace set");
    let workspace_stored = serde_json::to_vec(&workspace).expect("workspace json");
    let shapes: Vec<Vec<u8>> = vec![
        manifest_bytes,
        encrypted_bytes,
        stored_share,
        workspace_stored,
        drisl::encode(&drisl::Value::from_json(&manifest)),
    ];
    let shape_refs: Vec<&[u8]> = shapes.iter().map(Vec::as_slice).collect();
    let mut rng = Rng::new(0x5A4E_1923);
    let budget = Budget::from_env(0x5A4E_1923);
    let mut shares = 0usize;
    let mut entries = 0usize;
    let cases = corpus(&shape_refs, &mut rng, &budget, |payload| {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(payload) {
            entries += share::manifest_entries(&json).len();
            if let Ok(parsed) = serde_json::from_value::<Share>(json.clone()) {
                shares += 1;
                let _ = share::validate_workspace(&parsed);
                let _ = share::manifest_json(&parsed, true);
                entries += share::manifest_entries(&share::manifest_json(&parsed, false)).len();
            }
        }
        if let Ok(value) = drisl::decode(payload) {
            entries += share::manifest_entries(&value.to_json()).len();
        }
    });
    eprintln!(
        "fuzz share_manifest_parse: {cases} cases ({shares} shares parsed, {entries} manifest entries read), no panic"
    );
    assert!(cases > 0 && shares > 0 && entries > 0);
}

/// Dispatch script parse: arbitrary UTF-8 → `script::parse`, `parse_value`, `overlay_from`.
#[test]
fn fuzz_dispatch_script_parse_never_panics() {
    let shapes: &[&[u8]] = &[
        b"get fs.cwd\nset fs.x 1\nappend list \"a\"\nrun echo hi\nbundle b1 entry\n# comment\n",
        b"set env.NAME \"value\"\nrun sh -c 'echo hi'\n",
        b"get tree\n\nget fs.home\n",
        b"parse json {\"a\": 1.5}\n",
    ];
    let mut rng = Rng::new(0x5C21_1924);
    let budget = Budget::from_env(0x5C21_1924);
    let mut parsed = 0usize;
    let cases = corpus(shapes, &mut rng, &budget, |payload| {
        if let Ok(text) = std::str::from_utf8(payload) {
            if codex_netnode::script::parse(text).is_ok() {
                parsed += 1;
            }
            let _ = codex_netnode::script::parse_value(text);
            let _ = codex_netnode::script::overlay_from(&[(text.to_string(), text.to_string())]);
        }
    });
    eprintln!("fuzz dispatch_script_parse: {cases} cases ({parsed} scripts parsed), no panic");
    assert!(cases > 0);
}
