//! M9.0-A acceptance 4 and 5 at the library level: DRISL round-trip and CID determinism, identity,
//! the roster CRDT conflict rules, invites, grants (default deny), the audit chain and the catalog.

use codex_netnode::catalog::Catalog;
use codex_netnode::drisl::{self, Value, base32_encode, cid};
use codex_netnode::grants::{AuditLog, Decision, Grant, PeerGrants, evaluate};
use codex_netnode::identity::{NodeKey, network_id, short_id_of, verify_signature};
use codex_netnode::invite::{SignedInvite, by_code};
use codex_netnode::roster::{Event, Log, Op, RosterState, SignedEvent};

fn key(seed: u8) -> NodeKey {
    NodeKey::from_seed(&[seed; 32])
}

fn add(
    key: &NodeKey,
    epoch: u64,
    seq: u64,
    node: &str,
    invite: &str,
    roles: &[&str],
) -> SignedEvent {
    let event = Event {
        network: "net:test".to_string(),
        epoch,
        author: key.node_id(),
        seq,
        op: Op::Add {
            node: node.to_string(),
            invite: invite.to_string(),
            roles: roles.iter().map(|r| (*r).to_string()).collect(),
        },
    };
    SignedEvent::sign(key, event).expect("sign")
}

fn remove(key: &NodeKey, epoch: u64, seq: u64, node: &str) -> SignedEvent {
    let event = Event {
        network: "net:test".to_string(),
        epoch,
        author: key.node_id(),
        seq,
        op: Op::Remove {
            node: node.to_string(),
        },
    };
    SignedEvent::sign(key, event).expect("sign")
}

fn set_roles(key: &NodeKey, epoch: u64, seq: u64, node: &str, roles: &[&str]) -> SignedEvent {
    let event = Event {
        network: "net:test".to_string(),
        epoch,
        author: key.node_id(),
        seq,
        op: Op::SetRoles {
            node: node.to_string(),
            roles: roles.iter().map(|r| (*r).to_string()).collect(),
        },
    };
    SignedEvent::sign(key, event).expect("sign")
}

#[test]
fn drisl_round_trips_and_the_cid_is_deterministic() {
    let value = Value::map(vec![
        ("z", Value::Int(-9000)),
        ("a", Value::Bytes(vec![0, 255, 7])),
        (
            "list",
            Value::Array(vec![Value::text("x"), Value::Uint(1_000_000), Value::Null]),
        ),
        ("flag", Value::Bool(true)),
    ]);
    let bytes = drisl::encode(&value);
    // the decoded map is canonically ordered: round-trip the bytes
    assert_eq!(
        drisl::encode(&drisl::decode(&bytes).expect("decode")),
        bytes
    );
    let first = cid(&value);
    let second = cid(&value);
    assert_eq!(first, second);
    assert!(first.starts_with("codex:"));
    // decoding then re-encoding yields identical bytes and the identical CID
    let again = cid(&drisl::decode(&bytes).expect("decode"));
    assert_eq!(first, again);
    // base32 is lowercase and stable
    assert_eq!(base32_encode(b"abc"), base32_encode(b"abc"));
}

#[test]
fn identity_signs_verifies_and_persists_with_mode_0600() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("net/node.key");
    let generated = NodeKey::load_or_create(&path).expect("create");
    verify_signature(
        &generated.node_id(),
        b"message",
        &generated.sign(b"message"),
    )
    .expect("verify");
    assert!(verify_signature(&generated.node_id(), b"other", &generated.sign(b"message")).is_err());
    // the key reloads from the file
    let loaded = NodeKey::load_or_create(&path).expect("load");
    assert_eq!(loaded.node_id(), generated.node_id());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let short = short_id_of(&generated.node_id());
    assert_eq!(short.len(), 8);
    assert!(generated.node_id().starts_with(&short));
    let net = network_id("mynet", &generated.public());
    assert!(net.starts_with("mynet:"));
    assert!(net.ends_with(&short));
}

#[test]
fn remove_beats_a_concurrent_add_and_a_readd_needs_a_fresh_invite_and_key() {
    let founder = key(1);
    let bob = key(2);
    let bob_new = key(3);
    let founder_id = founder.node_id();
    let bob_id = bob.node_id();
    let mut log = Log::new();
    log.insert(add(
        &founder,
        1,
        1,
        &founder_id,
        "genesis",
        &["coordinator"],
    ))
    .expect("genesis");
    log.insert(add(&founder, 2, 2, &bob_id, "invite-1", &["member"]))
        .expect("add bob");
    assert_eq!(log.state().members.len(), 2);

    // remove at epoch 3 and a concurrent add of the same node at the same epoch: remove wins
    log.insert(remove(&founder, 3, 3, &bob_id)).expect("remove");
    log.insert(add(&founder, 3, 4, &bob_id, "invite-2", &["member"]))
        .expect("concurrent add");
    let state = log.state();
    assert!(
        !state.is_member(&bob_id),
        "remove must win a concurrent add"
    );
    assert!(state.removed.contains_key(&bob_id));

    // an add at an earlier epoch than the removal is also beaten
    log.insert(add(&founder, 2, 5, &bob_id, "invite-3", &["member"]))
        .expect("stale add");
    assert!(!log.state().is_member(&bob_id));

    // re-add with the same key at a later epoch: refused (fresh key required)
    log.insert(add(&founder, 4, 6, &bob_id, "invite-4", &["member"]))
        .expect("same-key readd");
    assert!(
        !log.state().is_member(&bob_id),
        "a removed node must re-join with a fresh key"
    );

    // re-add with a fresh key and a fresh invite at a later epoch: accepted
    let fresh = bob_new.node_id();
    log.insert(add(&founder, 5, 7, &fresh, "invite-5", &["member"]))
        .expect("fresh readd");
    let state = log.state();
    assert!(state.is_member(&fresh));
    assert_eq!(state.members.len(), 2);
    assert_eq!(state.epoch, 5);

    // a reused invite is ignored
    let mut reuse = Log::new();
    reuse
        .insert(add(
            &founder,
            1,
            1,
            &founder_id,
            "genesis",
            &["coordinator"],
        ))
        .expect("genesis");
    let carol = key(4).node_id();
    reuse
        .insert(add(&founder, 2, 2, &carol, "invite-shared", &["member"]))
        .expect("carol");
    let dave = key(5).node_id();
    reuse
        .insert(add(&founder, 3, 3, &dave, "invite-shared", &["member"]))
        .expect("dave");
    assert!(reuse.state().is_member(&carol));
    assert!(
        !reuse.state().is_member(&dave),
        "an invite admits one node only"
    );
}

#[test]
fn the_log_is_a_crdt_merge_is_order_independent_and_anti_entropy_delivers_the_delta() {
    let founder = key(1);
    let bob = key(2);
    let founder_id = founder.node_id();
    let bob_id = bob.node_id();

    let e1 = add(&founder, 1, 1, &founder_id, "genesis", &["coordinator"]);
    let e2 = add(&founder, 2, 2, &bob_id, "invite-1", &["member"]);
    let e3 = set_roles(&bob, 3, 1, &bob_id, &["member", "relay"]);

    let mut left = Log::new();
    left.insert(e1.clone()).expect("e1");
    left.insert(e2.clone()).expect("e2");
    let mut right = Log::new();
    right.insert(e3.clone()).expect("e3");
    // right only has e3, which a fold without membership ignores; merge both ways
    let mut lr = left.clone();
    let added = lr.merge(&right).expect("merge");
    assert_eq!(added, 1);
    let mut rl = right.clone();
    rl.merge(&left).expect("merge");
    assert_eq!(lr.state(), rl.state());
    assert_eq!(lr.len(), 3);
    // merging again is idempotent
    assert_eq!(lr.merge(&left).expect("merge again"), 0);

    // anti-entropy: what left lacks is exactly e3; what right lacks is e1 and e2
    let delta = right.missing_from(&left);
    assert_eq!(delta.len(), 1);
    assert_eq!(delta[0].cid, e3.cid);
    assert_eq!(left.missing_from(&right).len(), 2);

    // a tampered event fails verification and is not inserted
    let mut tampered = e2.clone();
    tampered.event.epoch = 99;
    assert!(tampered.verify().is_err());
    assert!(left.insert(tampered).is_err());

    // roles: last writer by epoch; ties by signing key
    let mut roles = Log::new();
    roles.insert(e1).expect("e1");
    roles.insert(e2).expect("e2");
    roles
        .insert(set_roles(&founder, 3, 3, &bob_id, &["member"]))
        .expect("role a");
    roles
        .insert(set_roles(&bob, 3, 2, &bob_id, &["member", "relay"]))
        .expect("role b");
    let state: RosterState = roles.state();
    let roles_now: Vec<String> = state
        .members
        .get(&bob_id)
        .map(|m| m.roles.clone())
        .unwrap_or_default();
    // the founder's node id sorts before bob's (both at epoch 3, same fold position rule)
    assert_eq!(roles_now, vec!["member".to_string()]);
}

#[test]
fn invites_are_signed_single_use_and_the_code_selects_them() {
    let founder = key(1);
    let signed = SignedInvite::create(
        &founder,
        "net:test",
        vec!["member".to_string()],
        2,
        3600,
        1_000,
    )
    .expect("invite");
    signed.verify().expect("verify");
    let code = signed.invite.code();
    assert_eq!(code.len(), 14, "xxxx-xxxx-xxxx: {code}");
    assert_eq!(code.matches('-').count(), 2);
    assert!(signed.invite.is_live(1_500));
    assert!(!signed.invite.is_live(99_999_999));
    assert!(by_code(std::slice::from_ref(&signed), &code).is_some());
    assert!(by_code(std::slice::from_ref(&signed), "aaaa-bbbb-cccc").is_none());
    // a tampered invite fails verification
    let mut tampered = signed.clone();
    tampered.invite.expires_at = 99_999_999;
    assert!(tampered.verify().is_err());
    // the JSON round trip keeps the signature valid
    let json = signed.to_json();
    let back = SignedInvite::from_json(&json).expect("from json");
    assert_eq!(back, signed);
}

#[test]
fn grants_default_deny_and_evaluate_capability_roots_user_and_expiry() {
    let empty = PeerGrants::default();
    assert!(matches!(
        evaluate(&empty, "config.read", "greeting", "agent", 100),
        Decision::Deny(_)
    ));

    let grants = PeerGrants {
        grants: vec![
            Grant {
                capability: "config.read".to_string(),
                roots: vec!["/srv/app".to_string()],
                user: "agent".to_string(),
                confirm: Some("outside_roots".to_string()),
                expires: Some(2_000),
                ..Grant::default()
            },
            Grant {
                capability: "config.*".to_string(),
                roots: Vec::new(),
                user: "agent".to_string(),
                confirm: None,
                expires: None,
                ..Grant::default()
            },
        ],
    };
    assert_eq!(
        evaluate(&grants, "config.read", "/srv/app/x", "agent", 100),
        Decision::Allow
    );
    // the wildcard grant covers everything for the agent
    assert_eq!(
        evaluate(&grants, "config.write", "anything", "agent", 100),
        Decision::Allow
    );
    // another local user is not covered
    assert!(matches!(
        evaluate(&grants, "config.read", "/srv/app/x", "root", 100),
        Decision::Deny(_)
    ));

    // with only the rooted grant: outside the roots asks for confirmation; expired denies
    let rooted = PeerGrants {
        grants: vec![grants.grants[0].clone()],
    };
    assert_eq!(
        evaluate(&rooted, "config.read", "/srv/app/x", "agent", 100),
        Decision::Allow
    );
    assert!(matches!(
        evaluate(&rooted, "config.read", "/etc/passwd", "agent", 100),
        Decision::NeedsConfirm(_)
    ));
    assert!(matches!(
        evaluate(&rooted, "config.read", "/srv/app/x", "agent", 5_000),
        Decision::Deny(_)
    ));
    assert!(matches!(
        evaluate(&rooted, "config.write", "/srv/app/x", "agent", 100),
        Decision::Deny(_)
    ));
}

#[test]
fn the_audit_log_is_a_verified_hash_chain_carrying_the_roster_epoch() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("net/audit.jsonl");
    let mut audit = AuditLog::open(&path).expect("open");
    audit
        .append(
            "in",
            2,
            "peer-b",
            "config.read",
            "GET",
            "greeting",
            &Decision::Allow,
            100,
        )
        .expect("r1");
    audit
        .append(
            "in",
            2,
            "peer-b",
            "config.write",
            "SET",
            "greeting",
            &Decision::Deny("no grant".into()),
            101,
        )
        .expect("r2");
    audit
        .append(
            "out",
            3,
            "peer-a",
            "config.read",
            "GET",
            "x",
            &Decision::NeedsConfirm("outside".into()),
            102,
        )
        .expect("r3");
    assert!(audit.verify());
    let records = audit.records();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].epoch, 2);
    assert_eq!(records[1].decision, "deny");
    assert_eq!(records[2].epoch, 3);
    assert_eq!(records[2].decision, "needs_confirm");
    assert_eq!(records[1].prev, records[0].hash);
    // reopening the file keeps the chain valid
    let reopened = AuditLog::open(&path).expect("reopen");
    assert!(reopened.verify());
    assert_eq!(reopened.records().len(), 3);
}

#[test]
fn the_catalog_is_signed_and_covers_host_codex_and_network_kinds() {
    let founder = key(1);
    let catalog = Catalog::build(&founder, "net:test");
    catalog.verify().expect("verify");
    let kinds: Vec<&str> = catalog
        .descriptors
        .iter()
        .map(|d| d.kind.as_str())
        .collect();
    for kind in ["host", "codex", "network"] {
        assert!(kinds.contains(&kind), "missing kind {kind}");
    }
    for id in [
        "config.read",
        "config.write",
        "host.exec",
        "codex.jobs",
        "network.relay",
    ] {
        assert!(
            catalog.descriptors.iter().any(|d| d.id == id),
            "missing descriptor {id}"
        );
    }
    assert!(catalog.digest.starts_with("codex:"));
    // the catalog survives DRISL and keeps its digest
    let value = catalog.to_value();
    let round = Catalog::from_value(&value).expect("round");
    assert_eq!(round.digest, catalog.digest);
    // tampering breaks the signature
    let mut tampered = catalog.clone();
    tampered.descriptors[0].state = "available".to_string();
    assert!(tampered.verify().is_err());
}
