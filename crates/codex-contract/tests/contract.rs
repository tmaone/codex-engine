//! Integration tests for `codex-contract` — envelope, states, executor, result chain, leases.

use codex_contract::{
    Admission, Arbiter, ContractState, Envelope, Executor, LeaseKey, LeaseTable, Mode, Node,
    NodeKind, NodeState, OnFail, Priority, Submission, Wait, plan_hash,
};
use codex_graph::Graph;

fn anchored(nodes: &[Node]) -> ContractState {
    ContractState::Anchored {
        plan_hash: plan_hash(nodes),
        graph_epoch: 1,
    }
}

fn envelope(nodes: Vec<Node>) -> Envelope {
    Envelope {
        id: Some("c-test".to_string()),
        from: "user:tester".to_string(),
        mode: Mode::Apply,
        nodes,
        ..Envelope::default()
    }
}

#[test]
fn nested_condition_iterate_parallel_runs_and_returns_chain() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);

    let mut body_expr = Node::new(
        "double",
        NodeKind::Expr {
            source: "n * 2".to_string(),
        },
    );
    body_expr.label = Some("double".to_string());

    let iterate = Node::new(
        "loop",
        NodeKind::Iterate {
            over: "[1, 2, 3]".to_string(),
            as_name: "n".to_string(),
            parallel: 1,
            body: vec![body_expr],
        },
    );

    let parallel = Node::new(
        "fan".to_string(),
        NodeKind::Parallel {
            branches: vec![
                Node::new(
                    "b1",
                    NodeKind::Expr {
                        source: "1 + 1".to_string(),
                    },
                ),
                Node::new(
                    "b2",
                    NodeKind::Expr {
                        source: "2 + 2".to_string(),
                    },
                ),
            ],
            join: codex_contract::Join::All,
        },
    );

    let condition = Node::new(
        "cond",
        NodeKind::Condition {
            cond: "true".to_string(),
            then: vec![iterate.clone()],
            otherwise: vec![Node::new(
                "never",
                NodeKind::Expr {
                    source: "null".to_string(),
                },
            )],
        },
    );

    let nodes = vec![condition, parallel];
    let env = envelope(nodes.clone());
    let chain = executor.execute(&env, &anchored(&nodes));

    assert_eq!(chain.state, NodeState::Ok, "chain: {chain:#?}");
    assert_eq!(chain.nodes.len(), 2);
    let cond = &chain.nodes[0];
    assert_eq!(cond.state, NodeState::Ok);
    assert_eq!(cond.out.as_ref().unwrap()["branch"], "then");
    // iterate node inside the condition branch
    let iter_result = &cond.children[0];
    assert_eq!(iter_result.kind, "iterate");
    assert_eq!(iter_result.children.len(), 3);
    let outs: Vec<i64> = iter_result
        .children
        .iter()
        .map(|child| child.out.as_ref().unwrap().as_i64().unwrap())
        .collect();
    assert_eq!(outs, vec![2, 4, 6]);
    // parallel node
    let fan = &chain.nodes[1];
    assert_eq!(fan.state, NodeState::Ok);
    assert_eq!(fan.children.len(), 2);
    assert_eq!(chain.summary.ok, 8);
    assert_eq!(chain.summary.failed, 0);
}

#[test]
fn skeleton_and_unanchored_apply_are_refused() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let nodes = vec![Node::new(
        "read",
        NodeKind::Cell {
            path: "env.HOME".to_string(),
        },
    )];
    let env = envelope(nodes.clone());

    let chain = executor.execute(&env, &ContractState::Skeleton);
    assert_eq!(chain.state, NodeState::Failed);
    assert_eq!(chain.nodes[0].error.as_ref().unwrap().kind, "E_CONTRACT");

    let chain = executor.execute(&env, &ContractState::Resolved);
    assert_eq!(chain.state, NodeState::Failed);
    assert!(
        chain.nodes[0]
            .error
            .as_ref()
            .unwrap()
            .message
            .contains("Anchored")
    );

    let chain = executor.execute(&env, &anchored(&nodes));
    assert_eq!(chain.state, NodeState::Ok);
    assert!(chain.nodes[0].out.is_some());
}

#[test]
fn dry_run_defers_tools_and_check_only_validates() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let nodes = vec![Node::new(
        "tool",
        NodeKind::Tool {
            card: "echo".to_string(),
            argv: vec!["hi".to_string()],
        },
    )];

    let mut env = envelope(nodes.clone());
    env.mode = Mode::DryRun;
    let chain = executor.execute(&env, &ContractState::Resolved);
    assert_eq!(chain.state, NodeState::Ok);
    assert_eq!(chain.nodes[0].state, NodeState::Deferred);
    assert_eq!(chain.nodes[0].out.as_ref().unwrap()["spawned"], false);

    let mut env = envelope(nodes.clone());
    env.mode = Mode::Check;
    let chain = executor.execute(&env, &ContractState::Skeleton);
    assert_eq!(chain.state, NodeState::Ok);
    assert_eq!(chain.nodes[0].state, NodeState::Skipped);
}

#[test]
fn postcondition_failure_fails_the_contract() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let nodes = vec![Node::new(
        "read",
        NodeKind::Cell {
            path: "env.HOME".to_string(),
        },
    )];
    let mut env = envelope(nodes.clone());
    env.postconditions = vec!["1 == 2".to_string()];
    let chain = executor.execute(&env, &anchored(&nodes));
    assert_eq!(chain.state, NodeState::Failed);
    assert_eq!(chain.postconditions.len(), 1);
    assert!(!chain.postconditions[0].ok);
}

#[test]
fn stream_records_progress_events_keyed_by_node_id() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let nodes = vec![Node::new(
        "read",
        NodeKind::Cell {
            path: "env.HOME".to_string(),
        },
    )];
    let mut env = envelope(nodes.clone());
    env.wait = Wait::Stream;
    let chain = executor.execute(&env, &anchored(&nodes));
    assert!(
        chain
            .events
            .iter()
            .any(|e| e.node_id == "read" && e.kind == "started")
    );
    assert!(
        chain
            .events
            .iter()
            .any(|e| e.node_id == "read" && e.kind == "finished")
    );
}

#[test]
fn on_fail_next_continues_the_chain() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let mut failing = Node::new(
        "fail",
        NodeKind::Assert {
            check: "false".to_string(),
        },
    );
    failing.on_fail = OnFail::Next;
    let after = Node::new(
        "after",
        NodeKind::Expr {
            source: "1 + 1".to_string(),
        },
    );
    let nodes = vec![failing, after];
    let chain = executor.execute(&envelope(nodes.clone()), &anchored(&nodes));
    assert_eq!(chain.nodes.len(), 2);
    assert_eq!(chain.nodes[0].state, NodeState::Failed);
    assert_eq!(chain.nodes[1].state, NodeState::Ok);
    assert_eq!(chain.state, NodeState::Failed);
}

#[test]
fn ask_is_refused_outside_interactive_priority() {
    let graph = Graph::host();
    let executor = Executor::new(&graph);
    let nodes = vec![Node::new(
        "ask",
        NodeKind::Ask {
            prompt: "continue?".to_string(),
        },
    )];
    let mut env = envelope(nodes.clone());
    env.priority = Priority::Foreground;
    let chain = executor.execute(&env, &anchored(&nodes));
    assert_eq!(chain.nodes[0].state, NodeState::Failed);
    assert_eq!(chain.nodes[0].error.as_ref().unwrap().kind, "E_NOT_ALLOWED");

    let mut env = envelope(nodes.clone());
    env.priority = Priority::Interactive;
    let chain = executor.execute(&env, &anchored(&nodes));
    assert_eq!(chain.nodes[0].state, NodeState::Deferred);
}

// --- leases and arbitration ------------------------------------------------

#[test]
fn lease_acquisition_is_atomic_across_multiple_keys() {
    let mut table = LeaseTable::new();
    let a = LeaseKey::Prefix("/tmp/a".to_string());
    let b = LeaseKey::Prefix("/tmp/b".to_string());
    let lease = table
        .acquire("c1", "first", std::slice::from_ref(&a), 60, 100)
        .expect("acquire");
    assert_eq!(lease.token, 1);

    // c2 asks for [a, b]: the whole acquisition must fail and b must stay free.
    let conflict = table
        .acquire("c2", "second", &[b.clone(), a.clone()], 60, 100)
        .expect_err("conflict");
    assert_eq!(conflict.key, a);
    assert_eq!(conflict.holder, "c1");
    assert_eq!(conflict.lease_remaining, 60);

    let other = table
        .acquire("c3", "third", std::slice::from_ref(&b), 60, 100)
        .expect("b free");
    assert_eq!(other.token, 2);
}

#[test]
fn lease_expires_and_fencing_token_is_monotonic() {
    let mut table = LeaseTable::new();
    let key = LeaseKey::Prefix("/tmp/x".to_string());
    let first = table
        .acquire("c1", "one", std::slice::from_ref(&key), 10, 100)
        .expect("acquire");
    assert!(
        table
            .acquire("c2", "two", std::slice::from_ref(&key), 10, 105)
            .is_err()
    );
    // after expiry the next holder gets a higher fencing token
    let second = table
        .acquire("c2", "two", std::slice::from_ref(&key), 10, 111)
        .expect("acquire after expiry");
    assert!(second.token > first.token);
    assert!(table.renew(second.token, Some(30), 115));
    let renewed = table
        .all_leases()
        .into_iter()
        .find(|l| l.token == second.token)
        .unwrap();
    assert_eq!(renewed.expires_at, 145);
    assert!(table.release(second.token).is_some());
}

#[test]
fn arbiter_queues_a_blocked_contract_with_holder_and_lease() {
    let mut arbiter = Arbiter::new();
    let key = LeaseKey::Prefix("/tmp/write".to_string());
    let first = Submission {
        contract_id: "c-holder".to_string(),
        label: "holder contract".to_string(),
        from: "user:a".to_string(),
        keys: vec![key.clone()],
        ttl_secs: 120,
        submitted_at: 1000,
        ..Submission::default()
    };
    match arbiter.submit(first, 1000) {
        Admission::Running { lease } => assert_eq!(lease.token, 1),
        other => panic!("expected running, got {other:?}"),
    }

    let second = Submission {
        contract_id: "c-blocked".to_string(),
        label: "blocked contract".to_string(),
        from: "user:b".to_string(),
        keys: vec![key.clone()],
        ttl_secs: 60,
        submitted_at: 1001,
        ..Submission::default()
    };
    match arbiter.submit(second, 1001) {
        Admission::Queued(view) => {
            assert_eq!(view.holder, "c-holder");
            assert_eq!(view.holder_label, "holder contract");
            assert_eq!(view.blocked_by, "c-holder");
            assert_eq!(view.lease_remaining, 119);
            assert_eq!(view.queue_position, 1);
        }
        other => panic!("expected queued, got {other:?}"),
    }

    let views = arbiter.status(1010);
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].holder, "c-holder");
    assert_eq!(views[0].lease_remaining, 110);

    // releasing the holder promotes the queued contract
    arbiter.finish("c-holder");
    let promoted = arbiter.promote(1020);
    assert_eq!(promoted.len(), 1);
    assert!(matches!(promoted[0], Admission::Running { .. }));
    assert!(arbiter.queue().is_empty());
}

#[test]
fn arbiter_dedupes_by_idem_key_within_the_window() {
    let mut arbiter = Arbiter::new();
    let make = |id: &str| Submission {
        contract_id: id.to_string(),
        from: "user:a".to_string(),
        idem_key: Some("k1".to_string()),
        keys: vec![LeaseKey::Prefix("/tmp/z".to_string())],
        submitted_at: 100,
        ..Submission::default()
    };
    assert!(matches!(
        arbiter.submit(make("c1"), 100),
        Admission::Running { .. }
    ));
    match arbiter.submit(make("c2"), 110) {
        Admission::Duplicate { existing } => assert_eq!(existing, "c1"),
        other => panic!("expected duplicate, got {other:?}"),
    }
    // after the window a new contract is accepted
    match arbiter.submit(make("c3"), 1000) {
        Admission::Running { .. } | Admission::Queued(_) => {}
        other => panic!("expected admitted, got {other:?}"),
    }
}

#[test]
fn higher_priority_queued_contract_is_ahead() {
    let mut arbiter = Arbiter::new();
    let key = LeaseKey::Prefix("/tmp/q".to_string());
    let holder = Submission {
        contract_id: "c-holder".to_string(),
        keys: vec![key.clone()],
        ttl_secs: 100,
        submitted_at: 100,
        ..Submission::default()
    };
    let _ = arbiter.submit(holder, 100);

    let low = Submission {
        contract_id: "c-low".to_string(),
        priority: Priority::Background,
        keys: vec![key.clone()],
        submitted_at: 101,
        ..Submission::default()
    };
    let high = Submission {
        contract_id: "c-high".to_string(),
        priority: Priority::Interactive,
        keys: vec![key.clone()],
        submitted_at: 102,
        ..Submission::default()
    };
    let _ = arbiter.submit(low, 101);
    let _ = arbiter.submit(high, 102);

    let order = arbiter.queue_order();
    assert_eq!(order, vec!["c-high".to_string(), "c-low".to_string()]);
    let views = arbiter.status(103);
    assert_eq!(views[0].contract_id, "c-high");
    assert_eq!(views[0].queue_position, 1);
    assert_eq!(views[1].queue_position, 2);
}

#[test]
fn stale_marked_when_graph_epoch_moves() {
    let mut arbiter = Arbiter::new();
    let key = LeaseKey::Prefix("/tmp/s".to_string());
    let _ = arbiter.submit(
        Submission {
            contract_id: "c-holder".to_string(),
            keys: vec![key.clone()],
            ttl_secs: 60,
            submitted_at: 10,
            ..Submission::default()
        },
        10,
    );
    let _ = arbiter.submit(
        Submission {
            contract_id: "c-wait".to_string(),
            keys: vec![key],
            submitted_at: 11,
            graph_epoch: Some(3),
            ..Submission::default()
        },
        11,
    );
    let stale = arbiter.mark_stale(4);
    assert_eq!(stale, vec!["c-wait".to_string()]);
    assert!(arbiter.queued("c-wait").unwrap().stale);
}

#[test]
fn envelope_roundtrips_from_json() {
    let text = r#"{
        "id": "0195a3c8-0000-7000-8000-000000000001",
        "idem_key": "k",
        "from": "user:alice",
        "session": "s1",
        "mode": "dry-run",
        "verbosity": "verbose",
        "priority": "background",
        "wait": "stream",
        "nodes": [
            {"id": "a", "kind": "cell", "path": "env.HOME"},
            {"id": "b", "kind": "condition", "cond": "true", "then": [{"id": "c", "kind": "assert", "check": "true"}]}
        ],
        "postconditions": ["true"],
        "rollback": {"policy": "manual", "strategy": "snapshot"},
        "report": "evidence",
        "annotations": {"cause": "test"}
    }"#;
    let env = Envelope::from_json(text).expect("parse envelope");
    assert_eq!(env.mode, Mode::DryRun);
    assert_eq!(env.priority, Priority::Background);
    assert_eq!(env.wait, Wait::Stream);
    assert_eq!(env.nodes.len(), 2);
    assert_eq!(env.nodes[1].kind.kind_name(), "condition");
    assert!(env.sender_form_valid());
    assert!(env.idem_key.as_deref() == Some("k"));
    // roundtrip
    let json = serde_json::to_string(&env).expect("serialize");
    let back = Envelope::from_json(&json).expect("parse back");
    assert_eq!(env, back);
}
