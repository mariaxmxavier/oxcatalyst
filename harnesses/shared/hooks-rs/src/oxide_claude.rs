//! Claude SessionStart integration with Oxide.
//!
//! Re-checks the Oxide Claude Bash wiring after a Claude Code update by running
//! `oxide-shell doctor claude --fix`. Its one human line becomes the visible `systemMessage`.
//! When the shell is healthy the model is told the Bash tool is Oxide. Missing
//! binary, timeout or a missing line all fail open: the hook result is returned unchanged.

use crate::oxide_doctor;
use serde_json::Value;
use std::path::Path;

/// Model context added when the Oxide shell is healthy.
pub const GUIDANCE: &str = crate::oxide_guidance::SHELL_CONTEXT;

/// Doctor arguments for the Claude SessionStart check.
const DOCTOR_ARGS: &[&str] = &["doctor", "claude", "--fix"];

/// Runs `oxide-shell doctor claude --fix` and returns its human line.
#[must_use]
pub fn run_doctor(home: &Path) -> Option<String> {
    oxide_doctor::run(home, DOCTOR_ARGS)
}

/// Adds the doctor line as `message` of a SessionStart result. With no installed Oxide shell,
/// or no doctor line, `result` is returned unchanged.
#[must_use]
pub fn augment(result: Option<Value>, home: &Path) -> Option<Value> {
    let Some(line) = run_doctor(home) else {
        return result;
    };
    let value = oxide_doctor::with_message(result, &line);
    if crate::oxide_codex::is_healthy(&line) {
        return Some(crate::oxide_guidance::append_context(value, GUIDANCE));
    }
    Some(value)
}
