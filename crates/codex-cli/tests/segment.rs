//! T138 daemon-segment snapshots via `codex daemon segment --json`: all seven §21.7.2
//! priorities, width 100/99/70/69, motion full/minimal/reduced, and no counts for others.

use std::process::Command;

use codex_proto::motion::{
    EASINGS, Easing, MOTION_TOKENS, MotionMode, effective_tokens, percent_cadence_ms,
    spinner_cadence_ms, token, virtual_time_ms, wait_cadence_ms,
};
use serde_json::{Value, json};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

fn segment(state: &Value, extra: &[&str]) -> Value {
    let state_text = serde_json::to_string(state).expect("state json");
    let mut args = vec!["daemon", "segment", "--json"];
    args.extend_from_slice(extra);
    args.push("--state");
    args.push(&state_text);
    let output = Command::new(bin())
        .args(&args)
        .env_clear()
        .env("PATH", "/bin:/usr/bin")
        .output()
        .expect("run segment");
    assert!(
        output.status.success(),
        "segment failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("segment JSON")
}

fn foreground() -> Value {
    json!({"own": {"foreground": {"label": "build", "channel": 3, "pct": 38, "elapsed": "12s"}}})
}

fn background() -> Value {
    json!({"own": {"background": {"label": "index", "pct": 42, "jobs": 2}}})
}

fn acquiring() -> Value {
    json!({"own": {"acquiring": {"label": "install mlr", "step": 2, "total": 3}}})
}

fn queued(others_only: bool) -> Value {
    json!({"own": {"queued": {"position": 2, "eta_s": 6, "others_only": others_only}}})
}

#[test]
fn seven_priorities_render_the_exact_glyphs_and_texts() {
    let cases = [
        (
            json!({"own": "awaiting_confirm"}),
            1,
            "◇",
            "awaiting confirm",
            false,
        ),
        (foreground(), 2, "◆", "build ▸ ch 3 · 38% · 12s", true),
        (background(), 3, "◐", "index 42% · 2 jobs", true),
        (acquiring(), 4, "↓", "install mlr 2/3", true),
        (queued(false), 5, "⧗", "queued 2 · ~6s", true),
        (
            json!({"own": "serving_others"}),
            6,
            "◦",
            "busy (shared queue)",
            false,
        ),
        (json!({"own": "idle"}), 7, "●", "", false),
    ];
    for (state, priority, glyph, text, motion) in cases {
        let output = segment(&state, &["--cols", "120", "--motion", "full"]);
        assert_eq!(output["priority"], priority, "{state}");
        assert_eq!(output["glyph"], glyph, "{state}");
        assert_eq!(output["text"], text, "{state}");
        assert_eq!(output["motion_active"], motion, "{state}");
        let keys: Vec<&String> = output.as_object().expect("object").keys().collect();
        assert_eq!(keys.len(), 4, "only the four segment keys: {keys:?}");
    }
}

#[test]
fn width_100_99_70_69_collapses_and_drops() {
    let full = segment(&foreground(), &["--cols", "100"]);
    assert_eq!(full["text"], "build ▸ ch 3 · 38% · 12s");
    assert_eq!(full["glyph"], "◆");
    assert_eq!(full["motion_active"], true);

    let collapsed = segment(&foreground(), &["--cols", "99"]);
    assert_eq!(collapsed["text"], "38%");
    assert_eq!(collapsed["glyph"], "◆");
    assert_eq!(collapsed["motion_active"], true);

    let edge = segment(&foreground(), &["--cols", "70"]);
    assert_eq!(edge["text"], "38%");
    assert_eq!(edge["glyph"], "◆");

    let dropped = segment(&foreground(), &["--cols", "69"]);
    assert_eq!(dropped["text"], "");
    assert_eq!(dropped["glyph"], "◆");
    assert_eq!(dropped["motion_active"], false);

    let back = segment(&background(), &["--cols", "99"]);
    assert_eq!(back["text"], "42%");
    assert_eq!(back["glyph"], "◐");

    let acquire = segment(&acquiring(), &["--cols", "99"]);
    assert_eq!(acquire["text"], "", "no percentage -> glyph only");
    assert_eq!(acquire["glyph"], "↓");

    let idle = segment(&json!({"own": "idle"}), &["--cols", "69"]);
    assert_eq!(idle["text"], "");
    assert_eq!(idle["glyph"], "●");
}

#[test]
fn motion_full_minimal_and_reduced_snapshots() {
    // full: progress states (2/3/4) and the queued spinner (5) animate.
    for state in [foreground(), background(), acquiring(), queued(false)] {
        assert_eq!(
            segment(&state, &["--motion", "full"])["motion_active"],
            true
        );
    }
    // minimal keeps only spinner-grade motion: the queued glyph spinner.
    for state in [foreground(), background(), acquiring()] {
        assert_eq!(
            segment(&state, &["--motion", "minimal"])["motion_active"],
            false
        );
    }
    assert_eq!(
        segment(&queued(false), &["--motion", "minimal"])["motion_active"],
        true
    );
    // reduced: every state has static motion=false and unchanged glyph/text.
    let states = [
        json!({"own": "awaiting_confirm"}),
        foreground(),
        background(),
        acquiring(),
        queued(false),
        json!({"own": "serving_others"}),
        json!({"own": "idle"}),
    ];
    for state in states {
        let full = segment(&state, &["--motion", "full"]);
        let reduced = segment(&state, &["--motion", "reduced"]);
        assert_eq!(reduced["motion_active"], false, "{state}");
        assert_eq!(reduced["glyph"], full["glyph"], "{state}");
        assert_eq!(reduced["text"], full["text"], "{state}");
        assert_eq!(reduced["priority"], full["priority"], "{state}");
    }
    // Motion from the state input is honoured, and the flag overrides it.
    let mut state = foreground();
    state["motion"] = json!("reduced");
    assert_eq!(segment(&state, &[])["motion_active"], false);
    assert_eq!(
        segment(&state, &["--motion", "full"])["motion_active"],
        true
    );
}

#[test]
fn others_never_show_counts_except_the_queue_position_rule() {
    let serving = segment(&json!({"own": "serving_others"}), &["--cols", "120"]);
    assert_eq!(serving["text"], "busy (shared queue)");
    assert!(
        !serving["text"]
            .as_str()
            .expect("text")
            .chars()
            .any(|ch| ch.is_ascii_digit())
    );

    let ours = segment(&queued(false), &["--cols", "120"]);
    assert_eq!(ours["priority"], 5);
    assert_eq!(ours["text"], "queued 2 · ~6s");

    let behind_others = segment(&queued(true), &["--cols", "120"]);
    assert_eq!(behind_others["priority"], 5);
    assert_eq!(behind_others["text"], "queued (2 other) · ~6s");
    assert_eq!(behind_others["glyph"], "⧗");
}

#[test]
fn plain_text_output_is_glyph_and_text() {
    let state = serde_json::to_string(&foreground()).expect("state");
    let output = Command::new(bin())
        .args(["daemon", "segment", "--state", &state])
        .env_clear()
        .env("PATH", "/bin:/usr/bin")
        .output()
        .expect("run");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "◆ build ▸ ch 3 · 38% · 12s"
    );
}

#[test]
fn motion_token_table_snapshots_full_minimal_reduced() {
    assert_eq!(
        EASINGS
            .iter()
            .map(|easing| easing.name())
            .collect::<Vec<_>>(),
        vec!["ease-out"]
    );
    assert_eq!(Easing::EaseOut.name(), "ease-out");

    let raw: Vec<(&str, u64, Option<u32>, Easing)> = MOTION_TOKENS
        .iter()
        .map(|token| (token.name, token.ms, token.hz, token.easing))
        .collect();
    assert_eq!(
        raw,
        vec![
            ("instant", 0, None, Easing::EaseOut),
            ("fast", 80, None, Easing::EaseOut),
            ("quick", 120, None, Easing::EaseOut),
            ("base", 200, None, Easing::EaseOut),
            ("slow", 300, None, Easing::EaseOut),
            ("hold", 600, None, Easing::EaseOut),
            ("tick", 100, Some(10), Easing::EaseOut),
        ]
    );
    assert_eq!(token("quick").map(|token| token.ms), Some(120));
    assert!(token("rate.progress").is_none());
    assert_eq!(percent_cadence_ms(), 250);
    assert_eq!(wait_cadence_ms(), 1000);

    let full = effective_tokens(MotionMode::Full);
    let full_view: Vec<(&str, u64, Option<u32>, bool)> = full
        .iter()
        .map(|token| (token.name, token.ms, token.hz, token.active))
        .collect();
    assert_eq!(
        full_view,
        vec![
            ("instant", 0, None, true),
            ("fast", 80, None, true),
            ("quick", 120, None, true),
            ("base", 200, None, true),
            ("slow", 300, None, true),
            ("hold", 600, None, true),
            ("tick", 100, Some(10), true),
        ]
    );

    let minimal = effective_tokens(MotionMode::Minimal);
    let active_minimal: Vec<&str> = minimal
        .iter()
        .filter(|token| token.active)
        .map(|token| token.name)
        .collect();
    assert_eq!(active_minimal, vec!["tick"]);
    assert!(
        minimal
            .iter()
            .filter(|token| !token.active)
            .all(|token| token.ms == 0 && token.hz.is_none())
    );
    assert_eq!(spinner_cadence_ms(MotionMode::Minimal), 100);

    let reduced = effective_tokens(MotionMode::Reduced);
    assert!(
        reduced
            .iter()
            .all(|token| !token.active && token.ms == 0 && token.hz.is_none())
    );
    assert_eq!(spinner_cadence_ms(MotionMode::Reduced), 0);
    assert_eq!(spinner_cadence_ms(MotionMode::Full), 100);
    assert_eq!(MotionMode::parse("reduced"), Some(MotionMode::Reduced));
    assert_eq!(
        MotionMode::parse("minimal").map(MotionMode::name),
        Some("minimal")
    );
    assert_eq!(virtual_time_ms(3, MotionMode::Full), 300);
    assert_eq!(virtual_time_ms(3, MotionMode::Minimal), 300);
    assert_eq!(virtual_time_ms(3, MotionMode::Reduced), 0);
}

#[test]
fn reduced_segment_snapshot_is_stable_and_static() {
    let expected = json!({
        "priority": 5,
        "glyph": "⧗",
        "text": "queued 2 · ~6s",
        "motion_active": false,
    });
    let first = segment(&queued(false), &["--motion", "reduced", "--cols", "120"]);
    let second = segment(&queued(false), &["--motion", "reduced", "--cols", "120"]);
    assert_eq!(first, expected);
    assert_eq!(second, expected);
    for state in [foreground(), background(), acquiring(), queued(true)] {
        let rendered = segment(&state, &["--motion", "reduced"]);
        let repeated = segment(&state, &["--motion", "reduced"]);
        assert_eq!(rendered, repeated, "reduced snapshot stable for {state}");
        assert_eq!(rendered["motion_active"], false, "{state}");
        assert_eq!(
            rendered.as_object().expect("object").len(),
            4,
            "only the four segment keys"
        );
    }
}
