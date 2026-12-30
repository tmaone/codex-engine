//! ORD-143/T148: refresh job with a stubbed runner, lock entry, store/seed fallback.

use std::fs;

use codex_pkg::record::CatalogueRecord;
use codex_pkg::{JobLock, Manager, ManagerFetch, RefreshRunner, Store, refresh};
use codex_proto::{CodexError, ErrorCode};

#[derive(Debug)]
struct Stub {
    outcome: Result<ManagerFetch, String>,
}

impl RefreshRunner for Stub {
    fn fetch(&self, _manager: Manager) -> Result<ManagerFetch, String> {
        self.outcome.clone()
    }
}

fn record(name: &str, version: &str) -> CatalogueRecord {
    CatalogueRecord::new(name, version, format!("summary for {name}"))
}

#[test]
fn refresh_with_stub_writes_store_and_report_shape() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let stub = Stub {
        outcome: Ok(ManagerFetch::Records {
            source: "fixture-brew".to_string(),
            records: vec![record("Demo", "1.0"), record("Other", "1.1")],
        }),
    };
    let report = refresh(&store, &stub, Some(Manager::Brew)).expect("refresh");
    assert_eq!(report.schema_version, 1);
    assert!(!report.refreshed_at.is_empty());
    assert_eq!(report.cache_root, dir.path().display().to_string());
    assert_eq!(report.managers.len(), 1);
    let item = &report.managers[0];
    assert_eq!(item.manager, "brew");
    assert_eq!(item.status, "refreshed");
    assert_eq!(item.count, 2);
    assert_eq!(item.source.as_deref(), Some("fixture-brew"));
    assert_eq!(
        item.refreshed_at.as_deref(),
        Some(report.refreshed_at.as_str())
    );
    assert!(item.store.is_some());
    assert!(item.reason.is_none());
    assert!(store.manager_path(Manager::Brew).is_file());
    assert!(
        !dir.path().join("jobs/pkg-refresh.lock").exists(),
        "lock removed"
    );

    let catalogue = store.catalogue(Manager::Brew).expect("catalogue");
    assert!(catalogue.from_store);
    assert_eq!(
        catalogue.refreshed_at.as_deref(),
        Some(report.refreshed_at.as_str())
    );
    assert_eq!(catalogue.find("DEMO").expect("case-folded").name, "Demo");
    let seed = Store::at(dir.path().join("empty"));
    assert!(!seed.catalogue(Manager::Brew).expect("seed").from_store);
}

#[test]
fn absent_manager_records_reason_and_leaves_seed_fallback() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let stub = Stub {
        outcome: Ok(ManagerFetch::Absent {
            reason: "manager not present (fixture)".to_string(),
        }),
    };
    let report = refresh(&store, &stub, Some(Manager::Nix)).expect("refresh");
    let item = &report.managers[0];
    assert_eq!(item.status, "absent");
    assert_eq!(item.count, 0);
    assert!(item.store.is_none());
    assert_eq!(
        item.reason.as_deref(),
        Some("manager not present (fixture)")
    );
    assert!(!store.manager_path(Manager::Nix).exists());
    let catalogue = store.catalogue(Manager::Nix).expect("catalogue");
    assert!(!catalogue.from_store);
    assert_eq!(catalogue.count(), 100);
}

#[test]
fn runner_error_is_reported_without_writing_the_store() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let stub = Stub {
        outcome: Err("boom".to_string()),
    };
    let report = refresh(&store, &stub, Some(Manager::Alpine)).expect("refresh");
    assert_eq!(report.managers[0].status, "error");
    assert_eq!(report.managers[0].reason.as_deref(), Some("boom"));
    assert!(!store.manager_path(Manager::Alpine).exists());
}

#[test]
fn job_lock_is_exclusive_and_removed_on_drop() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lock = JobLock::acquire(dir.path(), "pkg-test").expect("first lock");
    assert!(lock.path().is_file());
    let second = JobLock::acquire(dir.path(), "pkg-test");
    let error = second.expect_err("second lock must be busy");
    assert_eq!(error.code(), ErrorCode::Busy);
    assert!(matches!(error, CodexError::Coded(_)));
    drop(lock);
    assert!(!dir.path().join("jobs/pkg-test.lock").exists());
    let again = JobLock::acquire(dir.path(), "pkg-test").expect("lock after drop");
    let _ = fs::metadata(again.path()).expect("lock visible");
}
