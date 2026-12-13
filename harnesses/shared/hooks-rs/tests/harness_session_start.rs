#[path = "../src/harness_session_start.rs"]
mod harness_session_start;

use serde_json::{Value, json};

#[test]
fn adds_the_exact_reminder_for_session_start() {
    let event = json!({"hook_event_name": "SessionStart"});
    let result = harness_session_start::check(&event).expect("SessionStart should add context");

    assert_eq!(
        result,
        json!({
            "context": "Workstation agent configuration is managed by oxcatalyst. Check local AGENTS.md guidance before editing."
        })
    );
    assert_eq!(
        harness_session_start::PASS,
        "workstation guidance: oxcatalyst manage this agent configuration"
    );
}

#[test]
fn ignores_other_or_missing_event_names() {
    for event in [
        json!({"hook_event_name": "PreToolUse"}),
        json!({"hook_event_name": "sessionstart"}),
        json!({"other": "SessionStart"}),
        Value::Null,
    ] {
        assert_eq!(harness_session_start::check(&event), None);
    }
}
