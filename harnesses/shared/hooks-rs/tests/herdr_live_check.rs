//! Seam 5 tests: the scripted live check, driven through its top-level command.
//!
//! The real check needs a running Herdr session and is run by hand. These tests
//! replace Herdr and the Zoetrope plugin with stub executables named through
//! `HERDR_BIN_PATH` and a `-Herdr`/`-ZoetropeBin` parameter, then check the calls
//! the script makes, its environment, and its pass/fail output.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_dir(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-live-check-{name}-{nanos}-{seq}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The repository root (`harnesses/shared/hooks-rs/../../..`).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn script() -> PathBuf {
    repo_root().join("harnesses/herdr/live-check/herdr-live-check.ps1")
}

const CLAUDE_PANE_JSON: &str = r#"{"result":{"pane":{"pane_id":"w-claude","agent":"claude","agent_session":{"source":"hook","agent":"claude","kind":"id","value":"sess-claude-1"}},"type":"pane_info"}}"#;
const CODEX_PANE_JSON: &str = r#"{"result":{"pane":{"pane_id":"w-codex","agent":"codex","agent_session":{"source":"hook","agent":"codex","kind":"id","value":"sess-codex-1"}},"type":"pane_info"}}"#;
const AGENT_JSON: &str =
    r#"{"result":{"agent":{"name":"live-claude","status":"idle"},"type":"agent_info"}}"#;

/// A stub `herdr` that logs every call and answers the calls the check makes from files
/// in its own folder. `agent start` fails when `fail-start` exists.
fn stub_herdr(dir: &Path) -> PathBuf {
    let script = dir.join("herdr-stub.cmd");
    fs::write(
        &script,
        concat!(
            "@echo off\r\n",
            "echo %*>>\"%~dp0calls.log\"\r\n",
            "if \"%1\"==\"agent\" if \"%2\"==\"start\" if exist \"%~dp0fail-start\" exit /b 1\r\n",
            "if \"%1\"==\"agent\" if \"%2\"==\"read\" type \"%~dp0read-%3.txt\"\r\n",
            "if \"%1\"==\"agent\" if \"%2\"==\"get\" type \"%~dp0agent-get.json\"\r\n",
            "if \"%1\"==\"pane\" if \"%2\"==\"get\" type \"%~dp0pane-get-%3.json\"\r\n",
            "exit /b 0\r\n"
        ),
    )
    .unwrap();
    fs::write(dir.join("pane-get-w-claude.json"), CLAUDE_PANE_JSON).unwrap();
    fs::write(dir.join("pane-get-w-codex.json"), CODEX_PANE_JSON).unwrap();
    fs::write(dir.join("agent-get.json"), AGENT_JSON).unwrap();
    fs::write(
        dir.join("read-live-claude.txt"),
        "bash> printf 'oxcatalyst-%s\\n' $((6*7)) && git status --short\nRTK: git status -> rtk git status\noxcatalyst-42\n",
    )
    .unwrap();
    fs::write(
        dir.join("read-live-codex.txt"),
        "bash> printf 'oxcatalyst-%s\\n' $((6*7)) && git status --short\nrtk: compressed\noxcatalyst-42\n",
    )
    .unwrap();
    stub_rtk(dir, false);
    script
}

/// A stub Zoetrope plugin binary that logs its arguments and the focused-pane context it got.
fn stub_zoetrope(dir: &Path) -> PathBuf {
    let script = dir.join("zoetrope-stub.cmd");
    fs::write(
        &script,
        concat!(
            "@echo off\r\n",
            "echo %*>>\"%~dp0plugin.log\"\r\n",
            "echo %HERDR_PLUGIN_CONTEXT_JSON%>>\"%~dp0plugin.log\"\r\n",
            "exit /b 0\r\n"
        ),
    )
    .unwrap();
    script
}

/// A `pwsh` 7 command that runs the live check script; callers add its parameters.
fn live_check_command() -> Command {
    let mut command = Command::new("pwsh");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script());
    command
}

fn run_check(herdr: &Path, zoetrope: &Path, extra: &[&str]) -> Output {
    live_check_command()
        .args(["-Herdr"])
        .arg(herdr)
        .args(["-ZoetropeBin"])
        .arg(zoetrope)
        .args(["-Rtk"])
        .arg(herdr.with_file_name("rtk-stub.cmd"))
        .args([
            "-ClaudePane",
            "w-claude",
            "-CodexPane",
            "w-codex",
            "-SkipZoeProcessCheck",
        ])
        .args(extra)
        .output()
        .expect("pwsh should run")
}

/// Writes the `rtk` stub next to the Herdr stub. Its `gain` report counts its own calls, so the
/// savings text changes each time RTK runs; `constant` keeps the report the same instead.
fn stub_rtk(dir: &Path, constant: bool) {
    let body = if constant {
        "@echo off\r\necho saved 0 tokens\r\nexit /b 0\r\n"
    } else {
        concat!(
            "@echo off\r\n",
            "echo %*>>\"%~dp0rtk-calls.log\"\r\n",
            "for /f %%n in ('type \"%~dp0rtk-calls.log\" ^| %SystemRoot%\\System32\\find.exe /c /v \"\"') do echo saved %%n tokens\r\n",
            "exit /b 0\r\n"
        )
    };
    fs::write(dir.join("rtk-stub.cmd"), body).unwrap();
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn calls(dir: &Path) -> String {
    fs::read_to_string(dir.join("calls.log")).unwrap_or_default()
}

/// Polls the plugin stub's log until it contains `needle` (its complete context line), or until
/// the deadline passes. Returns whatever was read last, so a failing assertion still shows it.
fn wait_for_plugin_context(path: &Path, needle: &str) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let text = fs::read_to_string(path).unwrap_or_default();
        if text.contains(needle) || std::time::Instant::now() >= deadline {
            return text;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[test]
fn script_requires_powershell_7_and_is_launched_with_pwsh() {
    let source = fs::read_to_string(script()).unwrap();
    let first_line = source.lines().next().unwrap_or_default().trim_end();
    assert_eq!(first_line, "#Requires -Version 7.0", "{source}");
}

#[test]
fn missing_pane_ids_fail_without_starting_any_agent() {
    let dir = temp_dir("no-panes");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);

    let output = live_check_command()
        .arg("-Herdr")
        .arg(&herdr)
        .arg("-ZoetropeBin")
        .arg(&zoetrope)
        .output()
        .unwrap();

    assert!(!output.status.success(), "{}", text(&output));
    assert!(
        !calls(&dir).contains("agent start"),
        "no agent should start"
    );
}

#[test]
fn happy_path_starts_both_workers_checks_output_and_opens_zoe_for_the_focused_worker() {
    let dir = temp_dir("happy");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);

    let output = run_check(&herdr, &zoetrope, &[]);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(out.contains("PASS"), "{out}");

    let log = calls(&dir);
    assert!(
        log.contains("agent start live-claude --kind claude --pane w-claude"),
        "{log}"
    );
    assert!(
        log.contains("agent start live-codex --kind codex --pane w-codex"),
        "{log}"
    );
    assert!(log.contains("agent prompt live-claude"), "{log}");
    assert!(log.contains("agent prompt live-codex"), "{log}");
    assert!(log.contains("pane get w-claude"), "{log}");
    assert!(log.contains("pane get w-codex"), "{log}");

    // The plugin pane is launched detached. Its stub writes the arguments line and then the
    // context line, so wait until the context line is present, not just until the file exists.
    let plugin =
        wait_for_plugin_context(&dir.join("plugin.log"), r#""focused_pane_id":"w-claude""#);
    assert!(
        plugin.contains("pane"),
        "zoetrope must run its pane entry: {plugin}"
    );
    assert!(
        plugin.contains(r#""focused_pane_id":"w-claude""#),
        "zoe must target the focused Claude worker: {plugin}"
    );
}

#[test]
fn agent_start_failure_stops_the_run_and_names_the_step() {
    let dir = temp_dir("start-fail");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);
    fs::write(dir.join("fail-start"), "").unwrap();

    let output = run_check(&herdr, &zoetrope, &[]);
    let out = text(&output);
    assert!(!output.status.success(), "{out}");
    assert!(out.contains("agent start"), "{out}");
    assert!(
        !calls(&dir).contains("agent prompt"),
        "no prompt after a failed start"
    );
}

#[test]
fn non_json_herdr_output_fails_the_raw_json_check() {
    let dir = temp_dir("not-json");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);
    fs::write(
        dir.join("pane-get-w-claude.json"),
        "Herdr: wrapped text, not JSON",
    )
    .unwrap();

    let output = run_check(&herdr, &zoetrope, &[]);
    let out = text(&output);
    assert!(!output.status.success(), "{out}");
    assert!(out.to_lowercase().contains("raw json"), "{out}");
}

#[test]
fn unchanged_rtk_gain_fails_the_compression_check() {
    let dir = temp_dir("no-rtk");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);
    // A "RTK:" line in the pane is not proof of compression; only RTK's savings must move.
    fs::write(
        dir.join("read-live-claude.txt"),
        "bash> printf 'oxcatalyst-%s\\n' $((6*7)) && git status --short\nRTK: git status -> rtk git status\noxcatalyst-42\n",
    )
    .unwrap();
    stub_rtk(&dir, true);

    let output = run_check(&herdr, &zoetrope, &[]);
    let out = text(&output);
    assert!(!output.status.success(), "{out}");
    assert!(out.contains("RTK"), "{out}");
    assert!(out.contains("compressed"), "{out}");
}

#[test]
fn agent_flags_after_the_double_dash_reach_the_start_command() {
    let dir = temp_dir("flags");
    let herdr = stub_herdr(&dir);
    let zoetrope = stub_zoetrope(&dir);

    let output = run_check(
        &herdr,
        &zoetrope,
        &["-ClaudeFlags", "--model haiku --effort medium"],
    );
    assert!(output.status.success(), "{}", text(&output));
    let log = calls(&dir);
    assert!(
        log.contains("--pane w-claude -- --model haiku --effort medium"),
        "{log}"
    );
}
