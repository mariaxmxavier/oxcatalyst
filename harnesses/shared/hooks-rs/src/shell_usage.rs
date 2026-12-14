//! Counts Bash and PowerShell tool calls per session so the status line can show whether the
//! agent keeps using Oxide bash. State file: `oxcatalyst-shell-usage-<session>.json` in the temp dir,
//! the same name `harnesses/claude/statusline/lib/shell.mjs` reads.
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Sanitized exactly like the status line does: anything outside [A-Za-z0-9_-] becomes `_`.
pub fn state_file_name(session: &str) -> String {
    let safe: String = session
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("oxcatalyst-shell-usage-{safe}.json")
}

/// Add one call to the session's counter when the event is a Bash or PowerShell tool call.
/// Fails open: any I/O problem only loses a count.
pub fn record(event: &Value, dir: &Path) {
    let key = match event.get("tool_name").and_then(Value::as_str) {
        Some("Bash") => "bash",
        Some("PowerShell") => "powershell",
        _ => return,
    };
    let Some(session) = event
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    else {
        return;
    };
    let path = dir.join(state_file_name(session));
    let mut counts = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    for name in ["bash", "powershell"] {
        if !counts.get(name).is_some_and(Value::is_u64) {
            counts[name] = json!(0);
        }
    }
    let next = counts[key].as_u64().unwrap_or(0) + 1;
    counts[key] = json!(next);
    let _ = fs::write(path, counts.to_string());
}
