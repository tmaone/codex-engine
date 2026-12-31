//! T191 — the audit append cost behind the remote-op RTT (§37.2, `benches/M9.md`).
//!
//! `AuditLog::open` reads and parses the whole log to find the chain head, then appends; a caller
//! that appends per op pays O(records) per op. `append_detached` reads only the tail line and
//! appends: O(1). `AuditLog::open_buffered` + `group_commit` batches a request's records into one
//! write and at most one fsync per 50 ms.
//!
//! Run (release): cargo test -p codex-netnode --test audit_append_cost --release -- --ignored --nocapture

use std::time::Instant;

use codex_netnode::grants::{AuditLog, Decision, append_detached};

#[test]
#[ignore]
fn audit_append_cost_open_vs_detached() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    for index in 0..500 {
        log.append(
            "out",
            u64::from(index as u32) + 1,
            "principal",
            "read",
            &format!("fs.read.{index}"),
            "/tmp/x",
            &Decision::Allow,
            1_700_000_000 + u64::from(index as u32),
        )
        .expect("seed append");
    }
    drop(log);
    let records = 500;
    let rounds = 100;
    let started = Instant::now();
    for index in 0..rounds {
        let mut log = AuditLog::open(&path).expect("open");
        log.append(
            "out",
            1,
            "principal",
            "read",
            "fs.read",
            "/tmp/x",
            &Decision::Allow,
            1_700_000_000,
        )
        .expect("append");
        let _ = index;
    }
    let open_append = started.elapsed() / rounds;
    let started = Instant::now();
    for _ in 0..rounds {
        append_detached(
            &path,
            "out",
            1,
            "principal",
            "read",
            "fs.read",
            "/tmp/x",
            &Decision::Allow,
            1_700_000_000,
        )
        .expect("detached");
    }
    let detached = started.elapsed() / rounds;
    // the chain still verifies after mixed appends (detached records link to the open-written ones)
    let reopened = AuditLog::open(&path).expect("reopen");
    assert!(reopened.verify());
    eprintln!(
        "AUDIT append @ {records} records: open+append {open_append:?}  detached {detached:?}  (n={rounds})"
    );
}
