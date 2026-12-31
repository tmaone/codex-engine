//! Bounded, seeded, time-capped fuzz targets (T173; ORD-169): every payload handed to a parser
//! or decoder must come back as a value or a typed error — a panic fails the test.
//!
//! Targets: DRISL value decode, op-protocol message decode + framed stream read, shell rc parse
//! (POSIX `bash::ShellDocument`, zsh and bash adapter documents, fish), config adapters
//! (json/toml/nix), and the path/value parsers of `codex-proto`.
//!
//! (No plist parser exists in `codex-formats` at this commit and no "NMR" decoder is defined in
//! the workspace — the nearest network record, the DRISL-encoded `Message`, is fuzzed; noted in
//! `tests/RELEASE-HARDENING-EXIT.md`.)

use std::io::Cursor;
use std::time::Instant;

use codex_formats::{
    Adapter, BashAdapter, FishAdapter, JsonAdapter, TomlAdapter, ZshAdapter, bash::ShellDocument,
    nix,
};
use codex_fuzz::{Budget, Rng};

/// The valid samples each target mutates, plus pure random/syntax payloads.
fn corpus(shapes: &[&[u8]], rng: &mut Rng, budget: &Budget, mut check: impl FnMut(&[u8])) -> usize {
    let started = Instant::now();
    let mut cases = 0usize;
    while !budget.spent(cases, started) {
        let payload = match rng.below(3) {
            0 => rng.bytes(64),
            1 => rng.syntax(96),
            _ => {
                let pick = rng.below(shapes.len());
                rng.mutate(shapes[pick])
            }
        };
        check(&payload);
        cases += 1;
    }
    cases
}

#[test]
fn fuzz_drisl_decode_returns_typed_errors_never_panics() {
    let shapes: &[&[u8]] = &[
        b"\xa1\x63key\x63val", // {"key": "val"}
        b"\xa2\x64name\x64test\x64list\x82\x01\x02",
        b"\x83\x01\x61a\x61b",
        b"\x81\x81\x01",
        b"\xc1\x00",
    ];
    let mut rng = Rng::new(0xD125_1001);
    let budget = Budget::ci(0xD125_1001);
    let cases = corpus(shapes, &mut rng, &budget, |payload| {
        // must return, never panic
        let _ = codex_netnode::drisl::decode(payload);
    });
    assert!(cases > 0, "the target ran at least one case");
}

#[test]
fn fuzz_protocol_message_and_frame_decode_never_panics() {
    // a valid op message frame: DRISL map {"op": "ping", ...} wrapped with the frame header
    let message = codex_netnode::protocol::Message::new("ping").with_text("id", "abc");
    let encoded = message.encode();
    let shapes: Vec<Vec<u8>> = vec![encoded.clone()];
    let shape_refs: Vec<&[u8]> = shapes.iter().map(Vec::as_slice).collect();
    let mut rng = Rng::new(0xF4A3_3001);
    let budget = Budget::ci(0xF4A3_3001);
    let cases = corpus(&shape_refs, &mut rng, &budget, |payload| {
        let _ = codex_netnode::protocol::Message::decode(payload);
        // framed: a 4-byte big-endian length prefix followed by the message bytes
        let mut framed = Vec::with_capacity(payload.len() + 4);
        let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
        framed.extend_from_slice(&len.to_be_bytes());
        framed.extend_from_slice(payload);
        let _ = codex_netnode::protocol::read_frame(&mut Cursor::new(framed));
        // and a completely arbitrary stream, including absurd length prefixes
        let mut wild = Vec::with_capacity(payload.len() + 4);
        let wild_len = (payload.len() as u32).wrapping_add(0xFFFF_0000);
        wild.extend_from_slice(&wild_len.to_be_bytes());
        wild.extend_from_slice(payload);
        let _ = codex_netnode::protocol::read_frame(&mut Cursor::new(wild));
    });
    assert!(cases > 0);
}

#[test]
fn fuzz_shell_rc_parse_returns_errors_never_panics() {
    let shapes: &[&[u8]] = &[
        b"# rc\nexport PATH=\"/usr/bin:/bin\"\nexport EDITOR=vi\nalias ll='ls -l'\n",
        b"PATH=/usr/bin\n. ./other.sh\nif [ -f x ]; then\n  export A=\"$(echo hi)\"\nfi\n",
        b"export A='single'\nexport B=\"double $A\"\nset -gx C 1\n",
        b"function f() {\n  local x=$1\n}\n",
    ];
    let mut rng = Rng::new(0x5E11_0001);
    let budget = Budget::ci(0x5E11_0001);
    let zsh = ZshAdapter;
    let bash = BashAdapter;
    let fish = FishAdapter::new();
    let cases = corpus(shapes, &mut rng, &budget, |payload| {
        let _ = ShellDocument::parse(payload);
        let _ = zsh.parse(payload);
        let _ = bash.parse(payload);
        let _ = fish.parse(payload);
    });
    assert!(cases > 0);
}

#[test]
fn fuzz_config_adapters_json_toml_nix_never_panic() {
    let json_shapes: &[&[u8]] = &[
        b"{\"a\": 1, \"b\": [true, null, \"x\"], \"c\": {\"d\": 1.5}}",
        b"[1, 2, 3]",
        b"{\"nested\": {\"deep\": {\"x\": [{\"y\": \"z\"}]}}}",
    ];
    let toml_shapes: &[&[u8]] = &[
        b"[table]\nkey = \"value\"\nnum = 1\nflag = true\n[[items]]\nname = \"a\"\n",
        b"root = \"x\"\n[t]\na.b = 1\ninline = { k = \"v\" }\n",
    ];
    let nix_shapes: &[&[u8]] = &[
        b"{ pkgs, ... }: {\n  programs.git.enable = true;\n  services.foo = { bar = \"baz\"; };\n}\n",
        b"{ options.foo = lib.mkOption { type = lib.types.str; default = \"x\"; }; }\n",
    ];
    let json = JsonAdapter::new();
    let toml_adapter = TomlAdapter::new();
    let mut rng = Rng::new(0xC0F1_6001);
    let budget = Budget::ci(0xC0F1_6001);
    let cases = corpus(json_shapes, &mut rng, &budget, |payload| {
        let _ = json.parse(payload);
    });
    assert!(cases > 0);
    let mut rng = Rng::new(0xC0F1_6002);
    let budget = Budget::ci(0xC0F1_6002);
    let cases = corpus(toml_shapes, &mut rng, &budget, |payload| {
        let _ = toml_adapter.parse(payload);
    });
    assert!(cases > 0);
    let mut rng = Rng::new(0xC0F1_6003);
    let budget = Budget::ci(0xC0F1_6003);
    let cases = corpus(nix_shapes, &mut rng, &budget, |payload| {
        let _ = nix::analyze(payload);
    });
    assert!(cases > 0);
}

#[test]
fn fuzz_codex_proto_path_and_value_parse_never_panics() {
    let shapes: &[&[u8]] = &[
        b"fs.cwd",
        b"pkg.brew.catalog.jq",
        b"intent.\"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b\"@goal",
        b"dev.lang.rust.compiler",
    ];
    let mut rng = Rng::new(0x9A7B_5001);
    let budget = Budget::ci(0x9A7B_5001);
    let cases = corpus(shapes, &mut rng, &budget, |payload| {
        if let Ok(text) = std::str::from_utf8(payload) {
            let _ = codex_proto::parse_path(text);
        }
    });
    assert!(cases > 0);
}
