//! `codex_hooks::deploy` merges the committed `codex.hooks.json` template into the user's Codex
//! `hooks.json`, keeps the Herdr and RTK entries, and leaves exactly one RTK entry.

use oxcatalyst_hooks::codex_hooks;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

mod common;

const RTK_PS: &str = "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex";
const OXIDE_RTK_COMMAND: &str = "\"${OXIDE_RTK_PATH:-rtk}\" hook codex";

fn template() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hooks/codex.hooks.json")
}

fn temp_hooks(name: &str, content: Option<&Value>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oxc-codex-{name}-{}", common::unique_suffix()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hooks.json");
    if let Some(content) = content {
        fs::write(&path, serde_json::to_string_pretty(content).unwrap()).unwrap();
    }
    path
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Every hook object under every event, with its event name.
fn hooks_of(doc: &Value) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    for (event, groups) in doc["hooks"].as_object().unwrap() {
        for group in groups.as_array().unwrap() {
            for hook in group["hooks"].as_array().unwrap() {
                found.push((event.clone(), hook.clone()));
            }
        }
    }
    found
}

fn rtk_hooks(doc: &Value) -> Vec<Value> {
    hooks_of(doc)
        .into_iter()
        .map(|(_, hook)| hook)
        .filter(|hook| {
            let text = format!("{}{}", hook["command"], hook["commandWindows"]);
            text.contains("hook codex") && !text.contains("oxcatalyst-hook")
        })
        .collect()
}

const OLD_CMD: &str = "cmd /c if defined CODEX_HOME (\"%CODEX_HOME%\\hooks\\oxcatalyst-hook.exe\" no-poll-loops codex) else (\"%USERPROFILE%\\.codex\\hooks\\oxcatalyst-hook.exe\" no-poll-loops codex)";

/// The user's real file shape: old rendered `cmd /c` entries, the Herdr entry, and RTK twice.
fn existing() -> Value {
    json!({
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [{
                    "type": "command",
                    "command": "\"${CODEX_HOME:-$HOME/.codex}/hooks/oxcatalyst-hook\" no-poll-loops codex || true",
                    "commandWindows": OLD_CMD, "timeout": 10 }] },
                { "matcher": "Bash", "hooks": [{
                    "type": "command", "command": OXIDE_RTK_COMMAND, "commandWindows": RTK_PS }] },
                { "matcher": "Bash", "hooks": [{
                    "type": "command", "command": "rtk hook codex", "commandWindows": RTK_PS }] }
            ],
            "SessionStart": [
                { "hooks": [{
                    "type": "command",
                    "command": "powershell -NoProfile -File \"C:\\Users\\u\\.codex\\herdr-agent-state.ps1\" session",
                    "timeout": 10 }] }
            ]
        }
    })
}

#[test]
fn replaces_old_cmd_entries_with_the_template_powershell_form() {
    let path = temp_hooks("replace", Some(&existing()));
    codex_hooks::deploy(&template(), &path, false).expect("deploy");

    let doc = read(&path);
    let windows: Vec<String> = hooks_of(&doc)
        .iter()
        .filter_map(|(_, hook)| hook["commandWindows"].as_str().map(str::to_owned))
        .collect();
    assert!(
        windows
            .iter()
            .all(|w| !w.contains("cmd /c") && !w.contains("if defined")),
        "{windows:?}"
    );
    let no_poll: Vec<_> = windows
        .iter()
        .filter(|w| w.contains("no-poll-loops"))
        .collect();
    assert_eq!(no_poll.len(), 1, "{windows:?}");
    assert!(
        no_poll[0].starts_with("& $(if($env:CODEX_HOME)"),
        "{no_poll:?}"
    );
    // Every template hook is deployed.
    for id in [
        "no-poll-loops",
        "harness-session-start",
        "compact-restore",
        "python-format",
        "python-docstrings",
        "compact-snapshot",
    ] {
        assert_eq!(
            windows.iter().filter(|w| w.contains(id)).count(),
            1,
            "{id}: {windows:?}"
        );
    }
}

#[test]
fn keeps_the_herdr_entry() {
    let path = temp_hooks("herdr", Some(&existing()));
    codex_hooks::deploy(&template(), &path, false).unwrap();

    let herdr = hooks_of(&read(&path))
        .into_iter()
        .filter(|(_, hook)| {
            hook["command"]
                .as_str()
                .unwrap()
                .contains("herdr-agent-state")
        })
        .count();
    assert_eq!(herdr, 1);
}

#[test]
fn dedupes_two_rtk_entries_keeping_the_oxide_form() {
    let path = temp_hooks("dedupe", Some(&existing()));
    codex_hooks::deploy(&template(), &path, false).unwrap();

    let rtk = rtk_hooks(&read(&path));
    assert_eq!(rtk.len(), 1, "{rtk:?}");
    assert_eq!(rtk[0]["command"], OXIDE_RTK_COMMAND);
    assert_eq!(rtk[0]["commandWindows"], RTK_PS);
}

#[test]
fn a_lone_plain_rtk_entry_is_rewritten_to_the_oxide_form() {
    let mut doc = existing();
    let pre = doc["hooks"]["PreToolUse"].as_array_mut().unwrap();
    pre.remove(1);
    pre[1] =
        json!({ "matcher": "Bash", "hooks": [{ "type": "command", "command": "rtk hook codex" }] });
    let path = temp_hooks("plain", Some(&doc));
    codex_hooks::deploy(&template(), &path, false).unwrap();

    let rtk = rtk_hooks(&read(&path));
    assert_eq!(rtk.len(), 1, "{rtk:?}");
    assert_eq!(rtk[0]["command"], OXIDE_RTK_COMMAND);
    assert_eq!(rtk[0]["commandWindows"], RTK_PS);
}

#[test]
fn repeated_deploy_is_idempotent() {
    let path = temp_hooks("repeat", Some(&existing()));
    codex_hooks::deploy(&template(), &path, false).unwrap();
    let first = fs::read_to_string(&path).unwrap();
    let lines = codex_hooks::deploy(&template(), &path, false).unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), first);
    assert!(lines.iter().any(|l| l.contains("current")), "{lines:?}");
}

#[test]
fn creates_the_file_from_the_template_when_missing() {
    let path = temp_hooks("missing", None);
    codex_hooks::deploy(&template(), &path, false).unwrap();

    let doc = read(&path);
    assert!(rtk_hooks(&doc).is_empty());
    assert_eq!(hooks_of(&doc).len(), 6);
}

#[test]
fn dry_run_does_not_write() {
    let path = temp_hooks("dry", Some(&existing()));
    let before = fs::read_to_string(&path).unwrap();
    let lines = codex_hooks::deploy(&template(), &path, true).unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    assert!(!lines.is_empty());
}

#[test]
fn invalid_json_is_an_error_and_is_left_untouched() {
    let path = temp_hooks("invalid", None);
    fs::write(&path, "not json").unwrap();
    assert!(codex_hooks::deploy(&template(), &path, false).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
}
