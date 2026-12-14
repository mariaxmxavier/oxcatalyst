//! Claude Code and Codex command-hook adapter.
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read},
    path::PathBuf,
};

use oxcatalyst_hooks::compact_restore;
use oxcatalyst_hooks::compact_snapshot;
use oxcatalyst_hooks::desktop_notification;
use oxcatalyst_hooks::harness_session_start;
use oxcatalyst_hooks::okf_docs;
use oxcatalyst_hooks::oxide_claude;
use oxcatalyst_hooks::oxide_codex;
use oxcatalyst_hooks::prefer_oxide;
use oxcatalyst_hooks::python_docstrings;
use oxcatalyst_hooks::python_format;
use oxcatalyst_hooks::shell_usage;

const BLOCK_EVENTS: &[&str] = &["PostToolUse", "UserPromptSubmit", "Stop", "SubagentStop"];
const CONTEXT_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "SubagentStart",
];

fn system_message(id: &str, result: Option<&Value>, pass: Option<&str>) -> String {
    if let Some(message) = result
        .and_then(|r| r.get("message"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        return message.to_owned();
    }
    if result.is_some_and(|r| r.get("deny").is_some()) {
        return format!("{id}: blocked");
    }
    if let Some(context) = result
        .and_then(|r| r.get("context"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        let first = context
            .trim()
            .lines()
            .next()
            .unwrap_or("")
            .trim_end_matches(':');
        let short: String = first.chars().take(117).collect();
        return if first.chars().count() > 120 {
            format!("{id}: {short}...")
        } else {
            format!("{id}: {first}")
        };
    }
    pass.filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{id}: ok"))
}

fn respond(
    harness: &str,
    id: &str,
    event: &Value,
    result: Option<Value>,
    pass: Option<&str>,
) -> Option<Value> {
    let name = event
        .get("hook_event_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    if harness == "claude"
        && name == "PreCompact"
        && result.as_ref().is_none_or(|r| r.get("deny").is_none())
    {
        return None;
    }
    let mut output = json!({"systemMessage": system_message(id, result.as_ref(), pass)});
    if let Some(deny) = result
        .as_ref()
        .and_then(|r| r.get("deny"))
        .and_then(Value::as_str)
    {
        if name == "PreToolUse" {
            output["hookSpecificOutput"] = json!({
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": deny
            });
        } else if harness == "claude" || BLOCK_EVENTS.contains(&name) {
            output["decision"] = json!("block");
            output["reason"] = json!(deny);
        }
    } else if let Some(context) = result
        .as_ref()
        .and_then(|r| r.get("context"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        && ((harness == "claude"
            && ["SessionStart", "UserPromptSubmit", "PostToolUse"].contains(&name))
            || (harness == "codex" && CONTEXT_EVENTS.contains(&name)))
    {
        output["hookSpecificOutput"] = json!({"hookEventName": name, "additionalContext": context});
    }
    Some(output)
}

fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let id = args.next().ok_or("missing hook id")?;
    let harness = args
        .next()
        .unwrap_or_else(|| env::var("OXCATALYST_HARNESS").unwrap_or_else(|_| "claude".into()));
    if !["claude", "codex"].contains(&harness.as_str()) {
        return Err(format!("invalid harness: {harness}"));
    }
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let event: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let cwd = event
        .get("cwd")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or(env::current_dir().map_err(|e| e.to_string())?);
    let (result, pass) = match id.as_str() {
        "uv-preference" | "npm-script-preference" | "no-poll-loops" => {
            (oxcatalyst_hooks::check(&id, &event, &cwd), None)
        }
        "harness-session-start" => {
            let session = harness_session_start::check(&event);
            let result = match harness.as_str() {
                _ if session.is_none() => None,
                "codex" => oxide_codex::augment(session, &home_dir()),
                "claude" => oxide_claude::augment(session, &home_dir()),
                _ => session,
            };
            (result, Some(harness_session_start::PASS))
        }
        "compact-restore" => (
            compact_restore::check(&event, &harness),
            Some(compact_restore::PASS),
        ),
        "compact-snapshot" => (
            compact_snapshot::check(&event, &harness),
            Some(compact_snapshot::PASS),
        ),
        "desktop-notify" => {
            let notification = desktop_notification::notification_for_claude(&event);
            desktop_notification::send_notification(notification.as_ref());
            (None, Some(desktop_notification::DESKTOP_NOTIFY_PASS))
        }
        "desktop-notify-stop" => {
            let notification = desktop_notification::notification_for_claude_stop(&event);
            desktop_notification::send_notification(notification.as_ref());
            (None, Some(desktop_notification::DESKTOP_NOTIFY_STOP_PASS))
        }
        "python-format" => (python_format::check(&event), Some(python_format::PASS)),
        "python-docstrings" => (
            python_docstrings::check(&event),
            Some(python_docstrings::PASS),
        ),
        "prefer-oxide" => (
            prefer_oxide::check(
                &event,
                env::var("CLAUDE_CODE_GIT_BASH_PATH").ok().as_deref(),
            ),
            None,
        ),
        "shell-usage" => {
            // Silent counter for the status line: no system message on every tool call.
            shell_usage::record(&event, &env::temp_dir());
            return Ok(());
        }
        "okf-docs" => {
            // Quiet unless Markdown was created and its OKF documents are missing.
            let Some(result) = okf_docs::check(&event) else {
                return Ok(());
            };
            (Some(result), None)
        }
        _ => return Err(format!("hook not ported to Rust yet: {id}")),
    };
    if let Some(output) = respond(&harness, &id, &event, result, pass) {
        println!(
            "{}",
            serde_json::to_string(&output).map_err(|e| e.to_string())?
        );
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("oxcatalyst hook: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_pre_tool_denial_uses_permission_decision_contract() {
        let event = json!({"hook_event_name":"PreToolUse"});
        let result = json!({"deny":"blocked","message":"guard fired"});
        let output = respond("codex", "test", &event, Some(result), None).unwrap();
        assert_eq!(output["hookSpecificOutput"]["permissionDecision"], "deny");
        assert_eq!(
            output["hookSpecificOutput"]["permissionDecisionReason"],
            "blocked"
        );
        assert_eq!(output["systemMessage"], "guard fired");
    }

    #[test]
    fn claude_prefer_oxide_denial_and_warning_use_the_pre_tool_contract() {
        let event = json!({"hook_event_name":"PreToolUse","tool_name":"PowerShell"});
        let deny = prefer_oxide::check(
            &event,
            Some("C:/definitely/missing/bash.exe/../../../../Windows/System32/cmd.exe"),
        );
        let output = respond("claude", "prefer-oxide", &event, deny, None).unwrap();
        assert_eq!(output["hookSpecificOutput"]["permissionDecision"], "deny");
        let warn = prefer_oxide::check(&event, None);
        let output = respond("claude", "prefer-oxide", &event, warn, None).unwrap();
        assert!(output.get("hookSpecificOutput").is_none());
        assert!(
            output["systemMessage"]
                .as_str()
                .unwrap()
                .contains("unavailable")
        );
    }

    #[test]
    fn claude_pre_compact_discards_success_output() {
        let event = json!({"hook_event_name":"PreCompact"});
        assert!(respond("claude", "snapshot", &event, None, Some("done")).is_none());
    }

    #[test]
    fn codex_session_context_is_nonempty_and_event_scoped() {
        let event = json!({"hook_event_name":"SessionStart"});
        let result = json!({"context":"guidance"});
        let output = respond("codex", "session", &event, Some(result), Some("pass")).unwrap();
        assert_eq!(
            output["hookSpecificOutput"]["additionalContext"],
            "guidance"
        );
        assert_eq!(output["systemMessage"], "session: guidance");

        let event = json!({"hook_event_name":"Notification"});
        let output = respond(
            "codex",
            "session",
            &event,
            Some(json!({"context":"guidance"})),
            None,
        )
        .unwrap();
        assert!(output.get("hookSpecificOutput").is_none());
    }
}
