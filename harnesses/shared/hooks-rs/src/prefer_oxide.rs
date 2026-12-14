//! Claude PreToolUse guard that keeps every command on the Oxide shell, so RTK sees it.
//!
//! Denies the PowerShell tool and tells the agent to use the Bash tool (Oxide). When the Oxide
//! shell (`CLAUDE_CODE_GIT_BASH_PATH`) is missing or not a file the call is allowed with a warning,
//! so a broken install never locks the agent out.
use serde_json::{Value, json};
use std::path::Path;

const DENY: &str = "The PowerShell tool is disabled. Use the Bash tool: it runs the Oxide shell, so every command goes through Oxide and RTK. C:/x and /c/x paths work in Oxide. If a command needs PowerShell, run it from Bash with `pwsh -NoProfile -Command ...`.";
const UNAVAILABLE: &str = "prefer-oxide: the Oxide shell is unavailable (CLAUDE_CODE_GIT_BASH_PATH is missing or not a file), so PowerShell is allowed. Run `oxide-shell doctor claude --fix` and restart Claude Code.";

/// Returns a deny for a PowerShell call, a warning `message` when the Oxide shell is unavailable,
/// and nothing for every other tool.
#[must_use]
pub fn check(event: &Value, shell_path: Option<&str>) -> Option<Value> {
    if event.get("tool_name").and_then(Value::as_str) != Some("PowerShell") {
        return None;
    }
    let available = shell_path
        .map(str::trim)
        .is_some_and(|p| !p.is_empty() && Path::new(p).is_file());
    if available {
        Some(
            json!({"deny": DENY, "message": "prefer-oxide: PowerShell denied, use the Bash tool (Oxide)"}),
        )
    } else {
        Some(json!({"message": UNAVAILABLE}))
    }
}
