//! The fuzz seed corpus must exercise the front end cleanly: a seed parses, or fails with an
//! `E_PARSE`/`E_ENCODING` that carries a span; a successful seed's canonical text re-parses.

use std::fs;

use codex_lang::{parse, write_canonical};
use codex_proto::ErrorCode;

#[test]
fn fuzz_seeds_are_well_formed() {
    let corpus = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/seeds/parse_lang");
    let mut entries: Vec<_> = fs::read_dir(corpus)
        .expect("corpus dir")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no seeds found in {corpus}");
    let mut ok = 0usize;
    for path in entries {
        let bytes = fs::read(&path).expect("read seed");
        match codex_lang::parse_bytes(&bytes) {
            Ok(program) => {
                let written = write_canonical(&program);
                let again = parse(&written)
                    .unwrap_or_else(|e| panic!("seed {path:?} canonical failed to reparse: {e:?}"));
                assert_eq!(
                    write_canonical(&again),
                    written,
                    "seed {path:?} not idempotent"
                );
                ok += 1;
            }
            Err(err) => {
                eprintln!(
                    "SEED {} -> {:?} @ {:?}",
                    path.display(),
                    err.to_payload().message,
                    err.to_payload().span
                );
                assert!(
                    matches!(err.code(), ErrorCode::Parse | ErrorCode::Encoding),
                    "seed {path:?} error code: {:?}",
                    err.code()
                );
                if err.code() == ErrorCode::Parse {
                    assert!(
                        err.to_payload().span.is_some(),
                        "seed {path:?} parse error has no span"
                    );
                }
            }
        }
    }
    assert!(ok >= 6, "expected most seeds to parse, {ok} of them did");
}
