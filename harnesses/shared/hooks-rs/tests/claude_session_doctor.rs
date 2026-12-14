//! Drives the `hook` binary as Claude Code and Codex run it at SessionStart.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const OK_LINE: &str = "oxide: claude shell -> C:\\o\\bash.exe (ok)";
const DRIFT_LINE: &str =
    "oxide: claude shell -> <no active release> (drift: path: user PATH order)";

mod common;

fn temp_home(name: &str) -> PathBuf {
    let suffix = common::unique_suffix();
    let dir = std::env::temp_dir().join(format!("oxcatalyst-claude-doctor-{name}-{suffix}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Places the fake `oxide-shell.exe` where the hook looks for it under `home`.
fn install_fake_shell(home: &Path) -> PathBuf {
    let bin = home.join(".oxide").join("bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("oxide-shell.exe");
    fs::copy(env!("CARGO_BIN_EXE_fake-oxide-shell"), &exe).unwrap();
    exe
}

/// Runs `hook harness-session-start <harness>` with `home` as the user profile.
fn run_session_start(home: &Path, harness: &str, doctor_line: Option<&str>) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hook"));
    command
        .args(["harness-session-start", harness])
        .env("USERPROFILE", home)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(line) = doctor_line {
        command.env("FAKE_DOCTOR_LINE", line);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            json!({"hook_event_name": "SessionStart", "cwd": "."})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("hook stdout is not JSON ({e}): {:?}", output.stdout))
}

fn recorded_doctor_args(shell: &Path) -> String {
    fs::read_to_string(shell.parent().unwrap().join("doctor-args.txt")).unwrap()
}

#[test]
fn claude_session_start_runs_the_claude_doctor_and_shows_its_line() {
    let home = temp_home("healthy");
    let shell = install_fake_shell(&home);

    let output = run_session_start(&home, "claude", None);

    assert_eq!(output["systemMessage"], OK_LINE);
    assert_eq!(recorded_doctor_args(&shell), "doctor claude --fix");
    let _ = fs::remove_dir_all(home);
}

#[test]
fn claude_drift_line_is_shown_and_the_workstation_reminder_is_kept() {
    let home = temp_home("drift");
    install_fake_shell(&home);

    let output = run_session_start(&home, "claude", Some(DRIFT_LINE));

    assert_eq!(output["systemMessage"], DRIFT_LINE);
    assert!(
        output["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .starts_with("Workstation agent configuration is managed by oxcatalyst.")
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn claude_session_start_without_an_oxide_shell_adds_no_doctor_line() {
    let home = temp_home("missing");

    let output = run_session_start(&home, "claude", None);

    assert_eq!(
        output["systemMessage"],
        "harness-session-start: Workstation agent configuration is managed by oxcatalyst. Check local AGENTS.md guidance before editing."
    );
    assert!(
        output["systemMessage"]
            .as_str()
            .unwrap()
            .starts_with("harness-session-start")
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn codex_session_start_still_runs_the_codex_doctor_not_the_claude_one() {
    let home = temp_home("codex");
    let shell = install_fake_shell(&home);

    let output = run_session_start(&home, "codex", None);

    assert_eq!(output["systemMessage"], OK_LINE);
    assert_eq!(recorded_doctor_args(&shell), "doctor codex --fix --no-log");
    let _ = fs::remove_dir_all(home);
}

#[test]
fn claude_healthy_session_start_tells_the_model_the_bash_tool_is_oxide() {
    let home = temp_home("guidance");
    install_fake_shell(&home);
    let output = run_session_start(&home, "claude", None);
    let context = output["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(context.contains("the Bash tool is Oxide"), "{context}");
    let drift = run_session_start(&home, "claude", Some(DRIFT_LINE));
    let drift_context = drift["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(!drift_context.contains("the Bash tool is Oxide"));
    let _ = fs::remove_dir_all(home);
}
