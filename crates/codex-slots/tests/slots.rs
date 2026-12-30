//! Integration tests for `codex-slots` — deny sets, uniqueness, candidate ranking, planner.

use codex_graph::Graph;
use codex_slots::{
    Candidate, CandidateIndex, DenySet, Effect, Provenance, Resolution, SlotKind, SlotType,
    SlotValue, fill, plan, satisfiable,
};

fn path_slot() -> SlotType {
    SlotType::bare(SlotKind::Path)
}

#[test]
fn deny_set_refuses_usr_bin_and_says_why() {
    let deny = DenySet::default_set();
    let reason = deny.deny_reason("/usr/bin", Effect::Write).expect("denied");
    assert!(reason.contains("slot.deny.write"), "{reason}");
    assert!(reason.contains("/usr/bin"), "{reason}");
    // under the prefix
    assert!(deny.deny_reason("/usr/bin/ls", Effect::Write).is_some());
    assert!(deny.deny_reason("/etc/hosts", Effect::Read).is_some());
    // not denied: a user-installable location
    assert!(
        deny.deny_reason("/usr/local/bin/codex", Effect::Write)
            .is_none()
    );
}

#[test]
fn denied_candidate_is_never_offered_and_reasons_are_kept() {
    let index =
        CandidateIndex::from_entries(vec![Candidate::new("/usr/bin", Provenance::Observed)]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "/usr/bin", Effect::Write, &deny);
    match resolution {
        Resolution::Unresolved {
            excluded, reasons, ..
        } => {
            assert_eq!(excluded.len(), 1);
            assert!(excluded[0].reason.contains("slot.deny.write"));
            assert!(!reasons.is_empty());
        }
        other => panic!("expected unresolved, got {other:?}"),
    }
}

#[test]
fn single_observed_read_candidate_fills_silently() {
    let index = CandidateIndex::from_entries(vec![
        Candidate::new("/tmp/data/report.csv", Provenance::Observed),
        Candidate::new("/tmp/other.txt", Provenance::Observed),
    ]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "report", Effect::Read, &deny);
    match resolution {
        Resolution::Filled { value, provenance } => {
            assert_eq!(value, "/tmp/data/report.csv");
            assert_eq!(provenance, Provenance::Observed);
        }
        other => panic!("expected filled, got {other:?}"),
    }
}

#[test]
fn inferred_single_candidate_is_not_a_silent_fill() {
    let index = CandidateIndex::from_entries(vec![Candidate::new(
        "/tmp/data/report.csv",
        Provenance::Inferred,
    )]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "report", Effect::Read, &deny);
    match resolution {
        Resolution::Ambiguous {
            shown,
            total,
            counter,
            ..
        } => {
            assert_eq!(shown, 1);
            assert_eq!(total, 1);
            assert_eq!(counter, "1/1");
        }
        other => panic!("expected ambiguous, got {other:?}"),
    }
}

#[test]
fn ambiguous_slot_shows_two_of_five_candidates() {
    let index = CandidateIndex::from_entries(vec![
        Candidate::new("data-one", Provenance::Observed).with_context(1.0),
        Candidate::new("data-two", Provenance::Observed).with_context(1.0),
        Candidate::new("data-three", Provenance::Observed).with_context(0.0),
        Candidate::new("data-four", Provenance::Observed).with_context(0.0),
        Candidate::new("data-five", Provenance::Observed).with_context(0.0),
    ]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "data", Effect::Read, &deny);
    match resolution {
        Resolution::Ambiguous {
            candidates,
            shown,
            total,
            counter,
        } => {
            assert_eq!(total, 5);
            assert_eq!(shown, 2);
            assert_eq!(counter, "2/5");
            assert_eq!(candidates.len(), 2);
            // ranked: the two strong candidates first
            assert!(candidates[0].value.starts_with("data-"));
        }
        other => panic!("expected ambiguous, got {other:?}"),
    }
}

#[test]
fn write_effect_never_fills_silently() {
    let index =
        CandidateIndex::from_entries(vec![Candidate::new("/tmp/out.bin", Provenance::Observed)]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "out", Effect::Write, &deny);
    assert!(matches!(resolution, Resolution::Ambiguous { .. }));
}

#[test]
fn zero_candidates_reports_unresolved_with_reasons() {
    let index =
        CandidateIndex::from_entries(vec![Candidate::new("/tmp/alpha", Provenance::Observed)]);
    let deny = DenySet::default_set();
    let resolution = index.resolve(&path_slot(), "zzz", Effect::Read, &deny);
    match resolution {
        Resolution::Unresolved { query, reasons, .. } => {
            assert_eq!(query, "zzz");
            assert!(!reasons.is_empty());
        }
        other => panic!("expected unresolved, got {other:?}"),
    }
}

#[test]
fn inherited_values_come_from_the_env_plane() {
    let graph = Graph::host();
    let inherited = CandidateIndex::inherited(&graph, &["HOME", "NOT_A_REAL_VAR_XYZ"]);
    // HOME exists on any host that runs this suite.
    assert!(
        inherited
            .iter()
            .any(|candidate| candidate.provenance == Provenance::Inherited)
    );
    assert!(!inherited.iter().any(|candidate| candidate.value.is_empty()));
}

#[test]
fn candidate_index_is_a_pure_function_of_the_graph() {
    let graph = Graph::host();
    let index = CandidateIndex::from_graph_dir(&graph, "/tmp");
    // Building twice gives the same entries (pure).
    let again = CandidateIndex::from_graph_dir(&graph, "/tmp");
    assert_eq!(index.entries(), again.entries());
    // Entries are observed from the fs domain.
    assert!(
        index
            .entries()
            .iter()
            .all(|c| c.provenance == Provenance::Observed)
    );
}

#[test]
fn plan_builds_a_skeleton_with_typed_slots() {
    let skeleton = plan("find /tmp/data 3");
    assert_eq!(skeleton.steps.len(), 1);
    assert_eq!(skeleton.steps[0].verb, "find");
    assert_eq!(skeleton.steps[0].node_kind, "tool");
    assert!(!satisfiable(&skeleton));
    let path_slot = skeleton
        .slots
        .iter()
        .find(|slot| slot.slot_type.kind == SlotKind::Path)
        .expect("path slot");
    assert!(matches!(path_slot.value, SlotValue::Unbound { .. }));
    let number_slot = skeleton
        .slots
        .iter()
        .find(|slot| slot.slot_type.kind == SlotKind::Number)
        .expect("number slot");
    assert_eq!(number_slot.slot_type.modifier.as_deref(), Some("int"));
}

#[test]
fn plan_fills_and_becomes_satisfiable() {
    let mut skeleton = plan("find /tmp/data");
    for slot in &mut skeleton.slots {
        if slot.slot_type.kind == SlotKind::Path {
            fill(slot, "/tmp/data", Provenance::Observed);
        }
    }
    assert!(satisfiable(&skeleton));
}

#[test]
fn slot_type_parses_modifiers() {
    let parsed = SlotType::parse("path<dir>").expect("parse");
    assert_eq!(parsed.kind, SlotKind::Path);
    assert_eq!(parsed.modifier.as_deref(), Some("dir"));
    assert_eq!(parsed.name(), "path<dir>");
    let bare = SlotType::parse("number").expect("parse");
    assert_eq!(bare.kind, SlotKind::Number);
    assert_eq!(bare.name(), "number");
    assert!(SlotType::parse("nope").is_none());
}
