//! ORD-152 M6.5 acceptance 4: an agent gets the plan and bounded evidence (<= 20 items) in one
//! call — the model never enumerates anything itself.

use codex_intent::{Engine, IntentStore, Registry};
use codex_mcp::intent_view;

#[test]
fn agent_plan_is_bounded_to_twenty_items_in_one_call() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join("Downloads")).expect("downloads");
    for i in 0..25 {
        std::fs::write(home.join(format!("Downloads/p{i:02}.jpg")), "jpeg").expect("photo");
    }
    let engine = Engine {
        home: home.clone(),
        store: IntentStore::new(dir.path().join("intents")),
        registry: Registry::with_path("/usr/bin:/bin"),
    };
    let record = engine
        .plan(
            "move my recent photos I have downloaded to my photos archive",
            "agent:test",
            7,
        )
        .expect("plan");
    let view = intent_view(&record);
    assert_eq!(view["evidence"]["total"], 25);
    let items = view["evidence"]["items"].as_array().expect("items");
    assert_eq!(items.len(), 20, "evidence is capped at 20 items");
    assert_eq!(view["evidence"]["truncated"], true);
    // The set, its summary and the steps arrive in the same call.
    assert_eq!(view["enumerated"][0]["count"], 25);
    assert_eq!(
        view["enumerated"][0]["selector"],
        "recent(7d)+downloaded+image"
    );
    assert!(!view["steps"].as_array().expect("steps").is_empty());
    // Licence is a column on every candidate.
    let capabilities = view["capabilities"].as_array().expect("capabilities");
    let candidates = capabilities[0]["candidates"]
        .as_array()
        .expect("candidates");
    assert!(!candidates.is_empty());
    assert!(candidates.iter().all(|c| c["licence"].is_string()));
    // The agent's view names the intent so the next call can run it.
    assert!(view["intent_id"].is_string());
    assert_eq!(view["state"], "planned");
}
