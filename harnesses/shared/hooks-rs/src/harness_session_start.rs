//! Rust port of the `harness-session-start` reminder hook.

use serde_json::{Value, json};

/// User-facing message emitted when the hook allows a session start without context.
pub const PASS: &str = "workstation guidance: oxcatalyst manage this agent configuration";

/// Adds the workstation configuration reminder only for session-start events.
///
/// This preserves the JavaScript hook behavior: every other event returns no result.
pub fn check(event: &Value) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("SessionStart") {
        return None;
    }

    Some(json!({
        "context": "Workstation agent configuration is managed by oxcatalyst. Check local AGENTS.md guidance before editing."
    }))
}
