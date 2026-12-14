//! Codex on Windows runs hook `commandWindows` through PowerShell 7 (`pwsh -NoProfile -Command`),
//! never cmd or Oxide bash. These tests check the committed `codex.hooks.json` template.
#![cfg(windows)]

mod common;

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn template() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hooks/codex.hooks.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Every `(hook id, commandWindows)` in the template. The id is the word after the executable.
fn windows_commands() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for entries in template()["hooks"].as_object().unwrap().values() {
        for entry in entries.as_array().unwrap() {
            for hook in entry["hooks"].as_array().unwrap() {
                let command = hook["commandWindows"].as_str().expect("commandWindows");
                let id = command.split_whitespace().rev().nth(1).unwrap().to_owned();
                found.push((id, command.to_owned()));
            }
        }
    }
    found
}

fn wrap(command: &str) -> String {
    format!("{command}\nif ($?) {{ exit 0 }}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}\nexit 1")
}

/// Runs a command the way Codex does on Windows, returning (exit code, stdout, stderr).
fn run_like_codex(
    command: &str,
    stdin: &str,
    envs: &[(&str, &str)],
    removed: &[&str],
) -> (i32, String, String) {
    let mut cmd = Command::new("pwsh");
    cmd.args(["-NoProfile", "-Command", &wrap(command)])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in removed {
        cmd.env_remove(name);
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("pwsh 7 must be on PATH");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A directory shaped like `<home>/hooks/oxcatalyst-hook.exe`.
fn hook_home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oxc-{name}-{}", common::unique_suffix()));
    fs::create_dir_all(dir.join("hooks")).unwrap();
    fs::copy(
        env!("CARGO_BIN_EXE_hook"),
        dir.join("hooks").join("oxcatalyst-hook.exe"),
    )
    .unwrap();
    dir
}

fn sleep_loop_payload() -> String {
    json!({"hook_event_name":"PreToolUse","tool_name":"Bash","cwd":".",
        "tool_input":{"command":"while true; do sleep 5; done"}})
    .to_string()
}

fn no_poll_command() -> String {
    windows_commands()
        .into_iter()
        .find(|(id, _)| id == "no-poll-loops")
        .unwrap()
        .1
}

#[test]
fn commands_are_pure_powershell_without_cmd_or_bash_syntax() {
    for (id, command) in windows_commands() {
        for banned in ["cmd /c", "cmd.exe", "if defined", "||", "${", "%"] {
            assert!(
                !command.to_ascii_lowercase().contains(banned),
                "{id}: commandWindows contains {banned:?}: {command}"
            );
        }
        assert!(
            command.starts_with("& "),
            "{id}: must call with &: {command}"
        );
    }
}

#[test]
fn every_command_parses_under_pwsh() {
    for (id, command) in windows_commands() {
        let script = "$e=$null;[void][System.Management.Automation.Language.Parser]::ParseInput($env:OXC_CMD,[ref]$null,[ref]$e);if($e.Count){$e|%{[Console]::Error.WriteLine($_.Message)};exit 3}";
        let out = Command::new("pwsh")
            .args(["-NoProfile", "-Command", script])
            .env("OXC_CMD", &command)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{id}: parse error: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn sleep_loop_is_denied_without_codex_home() {
    let home = hook_home("userprofile");
    let profile = home.join("profile");
    fs::create_dir_all(profile.join(".codex")).unwrap();
    fs::rename(home.join("hooks"), profile.join(".codex").join("hooks")).unwrap();
    let (code, stdout, stderr) = run_like_codex(
        &no_poll_command(),
        &sleep_loop_payload(),
        &[("USERPROFILE", profile.to_str().unwrap())],
        &["CODEX_HOME"],
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    let value: Value = serde_json::from_str(stdout.trim()).expect("JSON on stdout");
    assert!(stdout.contains("deny"), "{value}");
    let _ = fs::remove_dir_all(home);
}

#[test]
fn sleep_loop_is_denied_with_codex_home_containing_a_space() {
    let home = hook_home("with space");
    let spaced = home.join("my codex");
    fs::rename(home.join("hooks"), {
        fs::create_dir_all(&spaced).unwrap();
        spaced.join("hooks")
    })
    .unwrap();
    let (code, stdout, stderr) = run_like_codex(
        &no_poll_command(),
        &sleep_loop_payload(),
        &[("CODEX_HOME", spaced.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("deny"), "{stdout}");
    let _ = fs::remove_dir_all(home);
}

#[test]
fn benign_command_is_allowed() {
    let home = hook_home("benign");
    let payload = json!({"hook_event_name":"PreToolUse","tool_name":"Bash","cwd":".",
        "tool_input":{"command":"git status"}})
    .to_string();
    let (code, stdout, stderr) = run_like_codex(
        &no_poll_command(),
        &payload,
        &[("CODEX_HOME", home.to_str().unwrap())],
        &[],
    );
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(!stdout.contains("deny"), "{stdout}");
    let _ = fs::remove_dir_all(home);
}
