#[path = "../src/codex_notification.rs"]
mod codex_notification;
#[path = "../src/desktop_notification.rs"]
mod desktop_notification;

use codex_notification::*;
use desktop_notification::Notification;
use serde_json::json;

#[test]
fn formats_codex_turn_completion_and_trims_message() {
    assert_eq!(
        notification_for_codex(
            &json!({"type":"agent-turn-complete","last-assistant-message":"  Done  "})
        ),
        Some(Notification {
            title: "Codex".into(),
            body: "Done".into()
        })
    );
}

#[test]
fn uses_fallback_for_missing_non_string_or_blank_message() {
    for event in [
        json!({"type":"agent-turn-complete"}),
        json!({"type":"agent-turn-complete","last-assistant-message":null}),
        json!({"type":"agent-turn-complete","last-assistant-message":"  "}),
    ] {
        assert_eq!(
            notification_for_codex(&event),
            Some(Notification {
                title: "Codex".into(),
                body: "Turn completed".into()
            })
        );
    }
}

#[test]
fn ignores_other_codex_event_types_and_malformed_arguments() {
    assert_eq!(
        notification_for_codex(&json!({"type":"item-completed","last-assistant-message":"x"})),
        None
    );
    notify_codex_argument("not-json");
}

#[test]
fn native_notification_source_has_no_script_dispatch() {
    let source = include_str!("../src/codex_notification.rs");
    assert!(!source.to_ascii_lowercase().contains("powershell"));
    assert!(!source.contains("Command::new"));
    assert!(!source.contains("process::Command"));
}
