use oxcatalyst_hooks::shell_usage;

use serde_json::json;
use std::{fs, path::PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oxcatalyst-shell-usage-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn event(tool: &str, session: &str) -> serde_json::Value {
    json!({"hook_event_name": "PostToolUse", "tool_name": tool, "session_id": session})
}

fn counts(dir: &std::path::Path, session: &str) -> serde_json::Value {
    let text =
        fs::read_to_string(dir.join(format!("oxcatalyst-shell-usage-{session}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn bash_and_powershell_calls_are_counted_per_session() {
    let dir = temp_dir("count");
    shell_usage::record(&event("Bash", "s1"), &dir);
    shell_usage::record(&event("Bash", "s1"), &dir);
    shell_usage::record(&event("PowerShell", "s1"), &dir);
    shell_usage::record(&event("PowerShell", "s2"), &dir);
    assert_eq!(counts(&dir, "s1"), json!({"bash": 2, "powershell": 1}));
    assert_eq!(counts(&dir, "s2"), json!({"bash": 0, "powershell": 1}));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn other_tools_and_missing_sessions_write_nothing() {
    let dir = temp_dir("ignore");
    shell_usage::record(&event("Read", "s1"), &dir);
    shell_usage::record(&json!({"tool_name": "Bash"}), &dir);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn session_ids_cannot_escape_the_state_dir() {
    let dir = temp_dir("safe");
    shell_usage::record(&event("Bash", "../evil"), &dir);
    assert!(dir.join("oxcatalyst-shell-usage-___evil.json").exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_corrupt_state_file_is_restarted() {
    let dir = temp_dir("corrupt");
    fs::write(dir.join("oxcatalyst-shell-usage-s1.json"), "{broken").unwrap();
    shell_usage::record(&event("Bash", "s1"), &dir);
    assert_eq!(counts(&dir, "s1"), json!({"bash": 1, "powershell": 0}));
    let _ = fs::remove_dir_all(dir);
}
