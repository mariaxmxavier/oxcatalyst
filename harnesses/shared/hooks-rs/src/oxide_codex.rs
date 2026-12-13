//! Codex SessionStart integration with Oxide.
//!
//! Re-checks the Oxide Codex wiring after a Codex update by running
//! `oxide-shell doctor codex --fix --no-log`. Its one human line becomes the visible
//! `systemMessage`, and the Bash guidance becomes model context. Missing binary, timeout or
//! a missing line all fail open: the hook result is returned unchanged.

use crate::oxide_doctor;
use serde_json::{Value, json};
use std::path::Path;

/// Model context added when the Oxide shell is installed.
pub const BASH_CONTEXT: &str = "Bash commands: pass shell \"bash\" (Oxide bash is first on PATH) or use the oxide-bash MCP tool.";
/// Doctor arguments for the Codex SessionStart check.
const DOCTOR_ARGS: &[&str] = &["doctor", "codex", "--fix", "--no-log"];

/// Runs `oxide-shell doctor codex --fix --no-log` and returns its human line.
#[must_use]
pub fn run_doctor(home: &Path) -> Option<String> {
    oxide_doctor::run(home, DOCTOR_ARGS)
}

/// Whether the doctor line reports a working shell: it ends with `(ok)` or `(fixed)`, not
/// `(drift: ...)`. The exit status is not kept, so the line is the only signal.
#[must_use]
pub fn is_healthy(line: &str) -> bool {
    line.ends_with("(ok)") || line.ends_with("(fixed)")
}

/// Adds the doctor line as `message` and, when the line reports a working shell, the Bash
/// guidance to `context` of a SessionStart result. Drift is shown in `message` only, so the
/// model is not sent to a shell that is not wired. With no installed Oxide shell, or no doctor
/// line, `result` is returned unchanged.
#[must_use]
pub fn augment(result: Option<Value>, home: &Path) -> Option<Value> {
    let Some(line) = run_doctor(home) else {
        return result;
    };
    let mut value = result.unwrap_or_else(|| json!({}));
    if is_healthy(&line) {
        let context = match value.get("context").and_then(Value::as_str) {
            Some(existing) if !existing.trim().is_empty() => {
                format!("{existing}\n{BASH_CONTEXT}")
            }
            _ => BASH_CONTEXT.to_owned(),
        };
        value["context"] = json!(context);
    }
    value["message"] = json!(line);
    Some(value)
}
