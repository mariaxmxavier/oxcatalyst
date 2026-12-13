#[path = "../src/desktop_notification.rs"]
mod desktop_notification;

use desktop_notification::*;
use serde_json::json;

#[test]
fn formats_claude_notification_and_defaults_title() {
    assert_eq!(
        notification_for_claude(
            &json!({"hook_event_name":"Notification","message":" Need input "})
        ),
        Some(Notification {
            title: "Claude Code".into(),
            body: " Need input ".into()
        })
    );
    assert_eq!(
        notification_for_claude(
            &json!({"hook_event_name":"Notification","title":"Custom","message":"Ready"})
        ),
        Some(Notification {
            title: "Custom".into(),
            body: "Ready".into()
        })
    );
}

#[test]
fn ignores_irrelevant_or_blank_notification_events() {
    assert_eq!(
        notification_for_claude(&json!({"hook_event_name":"Stop","message":"x"})),
        None
    );
    assert_eq!(
        notification_for_claude(&json!({"hook_event_name":"Notification","message":"  "})),
        None
    );
    assert_eq!(
        notification_for_claude(&json!({"hook_event_name":"Notification","message":4})),
        None
    );
}

#[test]
fn stop_hook_never_exposes_assistant_response_text() {
    assert_eq!(
        notification_for_claude_stop(
            &json!({"hook_event_name":"Stop","last_assistant_message":"Secret response"})
        ),
        Some(Notification {
            title: "Claude Code".into(),
            body: "Claude responded.".into()
        })
    );
    assert_eq!(
        notification_for_claude_stop(
            &json!({"hook_event_name":"Stop","last_assistant_message":"  "})
        ),
        None
    );
    assert_eq!(
        notification_for_claude_stop(
            &json!({"hook_event_name":"PreToolUse","last_assistant_message":"text"})
        ),
        None
    );
}

#[test]
fn absent_notification_is_not_dispatched() {
    assert!(!send_notification(None));
}

#[test]
fn notification_backend_does_not_launch_scripts_or_processes() {
    let source = include_str!("../src/desktop_notification.rs");
    assert!(!source.to_ascii_lowercase().contains("powershell"));
    assert!(!source.contains("Command::new"));
    assert!(!source.contains("process::Command"));
}

#[test]
fn pass_messages_match_hook_contract() {
    assert_eq!(DESKTOP_NOTIFY_PASS, "desktop-notify: notification handled");
    assert_eq!(
        DESKTOP_NOTIFY_STOP_PASS,
        "desktop-notify-stop: response notification checked"
    );
}
