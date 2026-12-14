use oxcatalyst_hooks::prefer_oxide;

use serde_json::json;
use std::{fs, path::PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "oxcatalyst-prefer-oxide-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn event(tool: &str) -> serde_json::Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": tool, "tool_input": {"command": "Get-ChildItem"}})
}

#[test]
fn powershell_is_denied_with_a_reason_naming_the_bash_tool_and_oxide() {
    let dir = temp_dir("deny");
    let shell = dir.join("bash.exe");
    fs::write(&shell, "").unwrap();
    let result = prefer_oxide::check(&event("PowerShell"), shell.to_str()).unwrap();
    let reason = result["deny"].as_str().unwrap();
    assert!(reason.contains("Bash tool"), "{reason}");
    assert!(reason.contains("Oxide"), "{reason}");
    assert!(!reason.contains("Git Bash"), "{reason}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn other_tools_are_never_denied() {
    let dir = temp_dir("other");
    let shell = dir.join("bash.exe");
    fs::write(&shell, "").unwrap();
    assert!(prefer_oxide::check(&event("Bash"), shell.to_str()).is_none());
    assert!(prefer_oxide::check(&event("Read"), shell.to_str()).is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_missing_shell_path_allows_powershell_with_a_warning() {
    let dir = temp_dir("missing");
    let gone = dir.join("gone").join("bash.exe");
    let result = prefer_oxide::check(&event("PowerShell"), gone.to_str()).unwrap();
    assert!(result.get("deny").is_none());
    assert!(
        result["message"]
            .as_str()
            .unwrap()
            .contains("Oxide shell is unavailable")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_directory_or_unset_shell_path_allows_powershell_with_a_warning() {
    let dir = temp_dir("notfile");
    for path in [dir.to_str(), None, Some("")] {
        let result = prefer_oxide::check(&event("PowerShell"), path).unwrap();
        assert!(result.get("deny").is_none());
        assert!(result["message"].as_str().unwrap().contains("unavailable"));
    }
    let _ = fs::remove_dir_all(dir);
}
