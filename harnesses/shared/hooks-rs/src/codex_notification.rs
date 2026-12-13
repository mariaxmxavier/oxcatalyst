//! Rust port of the standalone Codex notify formatter and fail-open entrypoint.

use crate::desktop_notification::{Notification, send_notification};
use serde_json::Value;

/// Format the Codex agent-turn-complete notification used by the former shared helper.
pub fn notification_for_codex(event: &Value) -> Option<Notification> {
    if event.get("type")?.as_str()? != "agent-turn-complete" {
        return None;
    }
    let body = event
        .get("last-assistant-message")
        .and_then(Value::as_str)
        .unwrap_or("Turn completed")
        .trim();
    Some(Notification {
        title: "Codex".into(),
        body: if body.is_empty() {
            "Turn completed".into()
        } else {
            body.to_owned()
        },
    })
}

/// Handle Codex's single JSON argument; malformed input and delivery errors are ignored.
pub fn notify_codex_argument(argument: &str) {
    if let Ok(event) = serde_json::from_str::<Value>(argument) {
        let notification = notification_for_codex(&event);
        let _ = send_notification(notification.as_ref());
    }
}
