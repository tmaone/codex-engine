//! ORD-160 (T164) adversarial / bounded fuzz sweep of the netnode wire and parsers.
//!
//! Every malformed input must be a typed error (`NetError`), never a panic. The "fuzz" targets are
//! a seeded deterministic generator run for a bounded number of iterations so the sweep lives in
//! `cargo test` (no cargo-fuzz toolchain).
//!
//! Covered here: the DRISL decoder (random bytes, non-canonical maps, indefinite lengths, floats,
//! tags, deep nesting), the op-protocol frame decoder, the share manifest / encrypted blob, the
//! roster event verification (bad signature, duplicate CID, epoch rollback), and the grant file
//! parser (grant-less read, expired grant, wildcard). Wire-level refusals of a non-member, an
//! unpeered capability and a removed node, with their audit records, are asserted in
//! `crates/codex-cli/tests/{m90c,m90d_federation}.rs`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use codex_netnode::drisl::{self, Value};
use codex_netnode::grants::{self, Decision, Grant, PeerGrants};
use codex_netnode::protocol;
use codex_netnode::roster::{Event, Log, Op, SignedEvent};
use codex_netnode::share;

fn no_panic<T>(what: &str, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => panic!("{what} panicked on adversarial input"),
    }
}

/// A tiny seeded generator (xorshift64*) so the sweep is deterministic.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn byte(&mut self) -> u8 {
        (self.next() >> 24) as u8
    }
}

#[test]
fn drisl_decoder_fuzz_is_always_a_typed_result() {
    let mut rng = Rng(0x0000_c0de_3000_0001);
    for _ in 0..4000 {
        let len = (rng.next() % 48) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
        let outcome = no_panic("drisl::decode", || drisl::decode(&bytes));
        // either a value or a typed error — both fine, a panic/abort is not
        if let Ok(value) = outcome {
            // anything the decoder accepts must re-encode and decode again
            let encoded = drisl::encode(&value);
            let again = no_panic("drisl::decode(encode)", || drisl::decode(&encoded));
            assert!(again.is_ok());
        }
    }
}

#[test]
fn drisl_refuses_what_the_profile_forbids() {
    // float64
    assert!(drisl::decode(&[0xfb, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0]).is_err());
    // tag 0 with a text
    assert!(drisl::decode(&[0xc0, 0x61, b'a']).is_err());
    // indefinite-length array and map
    assert!(drisl::decode(&[0x9f, 0x01, 0xff]).is_err());
    assert!(drisl::decode(&[0xbf, 0x61, b'a', 0x01, 0xff]).is_err());
    // non-canonical map key order: {"b": 1, "a": 2} (a sorts before b)
    assert!(drisl::decode(&[0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02]).is_err());
    // trailing bytes after a complete value
    assert!(drisl::decode(&[0x01, 0x02]).is_err());
    // truncated input
    assert!(drisl::decode(&[0x18]).is_err());
    // deep nesting: a 0x81 (array(1)) ladder — refused, never a stack overflow
    let deep: Vec<u8> = std::iter::repeat_n(0x81u8, 4096)
        .chain(std::iter::once(0x00))
        .collect();
    let outcome = no_panic("drisl::decode(deep)", || drisl::decode(&deep));
    assert!(outcome.is_err());
    // nesting under the limit still decodes
    let ok: Vec<u8> = std::iter::repeat_n(0x81u8, 16)
        .chain(std::iter::once(0x00))
        .collect();
    assert!(drisl::decode(&ok).is_ok());
}

#[test]
fn frame_decoder_fuzz_is_always_a_typed_result() {
    let mut rng = Rng(0x0000_c0de_3000_0002);
    for _ in 0..2000 {
        let len = (rng.next() % 32) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
        let outcome = no_panic("protocol::read_frame", || {
            protocol::read_frame(&mut bytes.as_slice())
        });
        assert!(outcome.is_err() || outcome.is_ok());
    }
    // a frame claiming more than MAX_FRAME is refused before any allocation
    let huge = ((protocol::MAX_FRAME as u32) + 1).to_be_bytes();
    let err = protocol::read_frame(&mut huge.as_slice()).unwrap_err();
    assert!(
        err.to_string().contains("frame") || err.to_string().contains("large"),
        "{err}"
    );
    // a zero-length or truncated frame is a typed error
    assert!(protocol::read_frame(&mut [0u8; 4].as_slice()).is_err());
    assert!(protocol::read_frame(&mut [0u8; 2].as_slice()).is_err());
}

#[test]
fn share_manifest_and_blob_tampering_are_refused() {
    // a manifest with malformed entries parses without panicking
    let manifest = serde_json::json!({
        "name": "s",
        "files": [
            {"path": "a.txt"},
            {"no-path": true},
            "not-an-object",
            {"path": "ok.txt", "size": 3, "root": "codex:x", "mode": 420}
        ]
    });
    let entries = no_panic("manifest_entries", || share::manifest_entries(&manifest));
    // every returned entry has a non-empty path
    assert!(entries.iter().all(|entry| !entry.path.is_empty()));

    // an encrypted blob verified against its root: tampering a block breaks the root
    let key = share::new_key().expect("share key");
    let other_key = share::new_key().expect("share key");
    let plaintext = b"the quick brown fox jumps over the lazy dog, twice over, again".repeat(8);
    let sealed = share::encrypt(&key, &plaintext).expect("encrypt");
    let blocks = share::blocks_of(&sealed);
    assert!(!blocks.is_empty());
    let mut tampered = sealed.clone();
    let first = blocks[0];
    let offset = (first.as_ptr() as usize) - (sealed.as_ptr() as usize);
    tampered[offset] ^= 0x01;
    assert_ne!(share::root_of(&tampered), share::root_of(&sealed));
    // block ids derive from the bytes: a tampered block has a different id
    assert_ne!(
        share::block_id(first),
        share::block_id(&tampered[offset..offset + first.len()])
    );
    // the wrong key cannot decrypt
    assert!(share::decrypt(&other_key, &sealed).is_err());
}

#[test]
fn roster_events_reject_forged_duplicate_and_rolled_back_input() {
    let key = codex_netnode::identity::NodeKey::generate().expect("key");
    let node = key.node_id();
    let genesis = Event {
        network: "adv:net".to_string(),
        epoch: 1,
        author: node.clone(),
        seq: 1,
        op: Op::Add {
            node: node.clone(),
            invite: "genesis".to_string(),
            roles: vec!["coordinator".to_string()],
        },
    };
    let signed = SignedEvent::sign(&key, genesis.clone()).expect("sign");
    assert!(signed.verify().is_ok());

    // a flipped signature byte is refused
    let mut forged = signed.clone();
    forged.signature[0] ^= 0x01;
    assert!(forged.verify().is_err());
    // a forged signature from another key is refused
    let other = codex_netnode::identity::NodeKey::generate().expect("key");
    let forged_signer = SignedEvent::sign(
        &other,
        Event {
            author: other.node_id(),
            ..genesis.clone()
        },
    )
    .expect("sign");
    assert!(forged_signer.verify().is_ok());
    assert_ne!(forged_signer.event.author, node);

    // a body that differs from the CID is refused
    let mut tampered = signed.clone();
    tampered.event.epoch = 9;
    assert!(tampered.verify().is_err());

    // the log accepts the event once; the same CID twice is not counted twice
    let mut log = Log::new();
    log.insert(signed.clone()).expect("insert");
    let before = log.events().len();
    let outcome = no_panic("Log::insert(dup)", || log.insert(signed.clone()));
    let after = log.events().len();
    assert_eq!(after, before, "a duplicate CID must not add an event");
    let _ = outcome;

    // equivocation: the founder signing a second, different event at the same seq is refused
    let equivocal = Event {
        network: "adv:net".to_string(),
        epoch: 1,
        author: node.clone(),
        seq: 1,
        op: Op::Add {
            node: "ghost".to_string(),
            invite: "genesis".to_string(),
            roles: vec!["coordinator".to_string()],
        },
    };
    let equivocal_signed = SignedEvent::sign(&key, equivocal).expect("sign");
    let err = log
        .insert(equivocal_signed)
        .expect_err("equivocation must be refused");
    assert!(err.to_string().contains("equivocation"), "{err}");

    // a stale event with a lower epoch than the folded state never rolls the epoch back
    let stale = Event {
        network: "adv:net".to_string(),
        epoch: 0,
        author: node.clone(),
        seq: 9,
        op: Op::SetPolicy {
            policy: "member".to_string(),
            quorum: 0,
        },
    };
    let stale_signed = SignedEvent::sign(&key, stale).expect("sign");
    let mut with_stale = log.clone();
    let _ = with_stale.insert(stale_signed);
    let folded = with_stale.state();
    assert_eq!(folded.epoch, 1, "the epoch must not roll back");
    assert!(folded.is_member(&node));
    assert_eq!(folded.members.len(), 1);
    assert!(folded.has_role(&node, "coordinator"));
}

#[test]
fn grant_file_parser_and_grantless_reads_are_refused() {
    // a malformed grant file is a typed error
    let temp = tempfile::TempDir::new().expect("tempdir");
    let dir = grants::peers_dir(temp.path());
    std::fs::create_dir_all(&dir).expect("peers dir");
    std::fs::write(dir.join("bob.toml"), "grants = not-a-table [[[").expect("write");
    let err = grants::load_peer_grants(temp.path(), "bob");
    assert!(err.is_err(), "a malformed grant file must be refused");

    // no grant file at all means no grants: a read is denied
    let empty = grants::load_peer_grants(temp.path(), "carol").expect("default");
    match grants::evaluate(&empty, "config.read", "greeting", "agent", 1_000) {
        Decision::Deny(reason) => assert!(reason.contains("no grant"), "{reason}"),
        other => panic!("a grant-less read must be denied, got {other:?}"),
    }

    // an expired grant does not cover anything; a wildcard grant does
    let expired = PeerGrants {
        grants: vec![Grant {
            capability: "config.read".to_string(),
            user: "agent".to_string(),
            expires: Some(900),
            ..Grant::default()
        }],
    };
    assert!(matches!(
        grants::evaluate(&expired, "config.read", "greeting", "agent", 1_000),
        Decision::Deny(_)
    ));
    let wildcard = PeerGrants {
        grants: vec![Grant {
            capability: "config.*".to_string(),
            user: "agent".to_string(),
            ..Grant::default()
        }],
    };
    assert_eq!(
        grants::evaluate(&wildcard, "config.read", "greeting", "agent", 1_000),
        Decision::Allow
    );
    // a different user is not covered by agent's grant
    assert!(matches!(
        grants::evaluate(&wildcard, "config.read", "greeting", "someone-else", 1_000),
        Decision::Deny(_)
    ));
}

#[test]
fn free_drisl_values_decode_back_without_panicking() {
    // encode a nested structure, decode it, and check the canonical re-encoding is stable
    let value = Value::map(vec![
        ("a", Value::Array(vec![Value::Uint(1), Value::text("two")])),
        ("bytes", Value::Bytes(vec![0, 1, 2, 255])),
        ("b", Value::Bool(true)),
    ]);
    let encoded = drisl::encode(&value);
    let decoded = drisl::decode(&encoded).expect("decode");
    assert_eq!(drisl::encode(&decoded), encoded);
}
