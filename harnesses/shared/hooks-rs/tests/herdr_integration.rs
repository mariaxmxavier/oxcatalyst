use oxcatalyst_hooks::herdr;

use std::fs;
use std::path::{Path, PathBuf};

const CLAUDE_SESSION_MATCHER: &str = "^(startup|resume|clear|compact|fork)$";

mod common;

fn temp_dir(name: &str) -> PathBuf {
    let suffix = common::unique_suffix();
    let dir = std::env::temp_dir().join(format!("oxcatalyst-herdr-{name}-{suffix}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A stub `herdr` command: records every invocation and prints `status` for `integration status`.
fn stub_herdr(dir: &Path, status: &str) -> String {
    fs::write(dir.join("status.txt"), status).unwrap();
    let script = dir.join("herdr-stub.cmd");
    fs::write(
        &script,
        "@echo off\r\necho %*>>\"%~dp0calls.log\"\r\nif \"%1\"==\"integration\" if \"%2\"==\"status\" type \"%~dp0status.txt\"\r\nexit /b 0\r\n",
    )
    .unwrap();
    script.to_string_lossy().into_owned()
}

fn calls(dir: &Path) -> String {
    fs::read_to_string(dir.join("calls.log")).unwrap_or_default()
}

fn claude_settings(session_matcher: &str) -> String {
    format!(
        r#"{{
  "hooks": {{
    "SessionStart": [
      {{ "matcher": "{session_matcher}", "hooks": [
        {{ "type": "command", "command": "\"C:/Users/u/.claude/hooks/herdr-agent-state.ps1\" session", "timeout": 10 }}
      ] }}
    ],
    "PreToolUse": [
      {{ "matcher": "Bash", "hooks": [
        {{ "type": "command", "command": "~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use" }}
      ] }}
    ]
  }}
}}"#
    )
}

fn codex_hooks(rtk_entries: usize) -> String {
    let rtk = r#"{ "type": "command", "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex" }"#;
    let rtk_block = vec![rtk; rtk_entries].join(",");
    format!(
        r#"{{
  "hooks": {{
    "SessionStart": [
      {{ "hooks": [
        {{ "type": "command", "command": "\"C:/Users/u/.codex/hooks/herdr-agent-state.ps1\" session", "timeout": 10 }}
      ] }},
      {{ "matcher": "startup|resume", "hooks": [
        {{ "type": "command", "command": "\"${{CODEX_HOME:-$HOME/.codex}}/hooks/oxcatalyst-hook\" harness-session-start codex || true" }}
      ] }}
    ],
    "PreToolUse": [
      {{ "matcher": "Bash", "hooks": [ {rtk_block} ] }}
    ]
  }}
}}"#
    )
}

fn paths(dir: &Path, claude: &str, codex: &str) -> herdr::Paths {
    let settings = dir.join("settings.json");
    let hooks = dir.join("hooks.json");
    fs::write(&settings, claude).unwrap();
    fs::write(&hooks, codex).unwrap();
    herdr::Paths {
        claude_settings: settings,
        codex_hooks: hooks,
    }
}

const CURRENT: &str = "claude: current (11) (C:\\Users\\u\\.claude\\settings.json)\r\ncodex: current (10) (C:\\Users\\u\\.codex\\hooks.json)\r\n";

#[test]
fn bin_defaults_to_herdr_on_path_and_honours_herdr_bin_path() {
    assert_eq!(herdr::bin_from_env(None), "herdr");
    assert_eq!(herdr::bin_from_env(Some("")), "herdr");
    assert_eq!(
        herdr::bin_from_env(Some("C:/herdr/herdr.exe")),
        "C:/herdr/herdr.exe"
    );
}

#[test]
fn install_runs_herdr_installer_for_claude_and_codex_then_verifies() {
    let dir = temp_dir("install-ok");
    let bin = stub_herdr(&dir, CURRENT);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );

    let lines = herdr::install(&bin, &paths, false).expect("install should succeed");

    let log = calls(&dir);
    assert!(log.contains("integration install claude"), "{log}");
    assert!(log.contains("integration install codex"), "{log}");
    assert!(!lines.is_empty());
}

#[test]
fn install_fails_when_claude_session_start_matcher_differs_from_declaration() {
    let dir = temp_dir("install-matcher");
    let bin = stub_herdr(&dir, CURRENT);
    let paths = paths(&dir, &claude_settings("startup"), &codex_hooks(1));

    let error = herdr::install(&bin, &paths, false).expect_err("mismatch must fail install");
    let message = error.to_string();
    assert!(message.contains("claude"), "{message}");
    assert!(message.contains("matcher"), "{message}");
}

#[test]
fn install_fails_when_herdr_reports_an_outdated_integration_version() {
    let dir = temp_dir("install-outdated");
    let status = "claude: outdated (v10 < v11) (C:\\x\\settings.json)\r\ncodex: current (10) (C:\\x\\hooks.json)\r\n";
    let bin = stub_herdr(&dir, status);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );

    let error = herdr::install(&bin, &paths, false).expect_err("outdated integration must fail");
    assert!(error.to_string().contains("claude"), "{error}");
}

#[test]
fn install_fails_when_codex_hooks_have_no_herdr_session_entry() {
    let dir = temp_dir("install-missing-codex");
    let bin = stub_herdr(&dir, CURRENT);
    let codex_without_herdr = r#"{ "hooks": { "PreToolUse": [ { "hooks": [ { "type": "command", "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex" } ] } ] } }"#;
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        codex_without_herdr,
    );

    let error = herdr::install(&bin, &paths, false).expect_err("missing entry must fail install");
    let message = error.to_string();
    assert!(message.contains("codex"), "{message}");
    assert!(message.contains("SessionStart"), "{message}");
}

#[test]
fn install_fails_when_an_agent_has_two_rtk_hook_entries() {
    let dir = temp_dir("install-rtk-dup");
    let bin = stub_herdr(&dir, CURRENT);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(2),
    );

    let error = herdr::install(&bin, &paths, false).expect_err("two RTK hooks must fail");
    let message = error.to_string();
    assert!(message.contains("RTK"), "{message}");
    assert!(message.contains("expected exactly 1"), "{message}");
}

#[test]
fn install_dry_run_reports_planned_herdr_calls_without_running_herdr() {
    let dir = temp_dir("install-dry");
    let bin = stub_herdr(&dir, CURRENT);
    let paths = paths(&dir, "not json", "not json");

    let lines = herdr::install(&bin, &paths, true).expect("dry run never checks files");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("integration install claude")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("integration install codex")),
        "{lines:?}"
    );
    assert!(calls(&dir).is_empty(), "dry run must not invoke herdr");
}

#[test]
fn drift_is_empty_when_herdr_and_declared_entries_agree() {
    let dir = temp_dir("drift-ok");
    let bin = stub_herdr(&dir, CURRENT);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );
    assert!(herdr::drift(&bin, &paths).is_empty());
}

#[test]
fn drift_reports_a_herdr_binary_that_cannot_run() {
    let dir = temp_dir("drift-no-bin");
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );
    let drift = herdr::drift(&dir.join("no-such-herdr.exe").to_string_lossy(), &paths);
    assert!(
        drift
            .iter()
            .any(|l| l.starts_with("missing") && l.contains("herdr")),
        "{drift:?}"
    );
}

#[test]
fn rtk_count_ignores_hooks_that_only_mention_rtk_in_a_path() {
    let dir = temp_dir("rtk-path-codex");
    let bin = stub_herdr(&dir, CURRENT);
    let codex = r#"{ "hooks": {
  "SessionStart": [
    { "hooks": [ { "type": "command", "command": "\"C:/Users/u/.codex/hooks/herdr-agent-state.ps1\" session", "timeout": 10 } ] },
    { "matcher": "startup|resume", "hooks": [ { "type": "command", "command": "\"C:/Users/u/rtk-notes/tools/notify.exe\" hook codex" } ] }
  ],
  "PreToolUse": [ { "matcher": "Bash", "hooks": [ { "type": "command", "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex" } ] } ]
} }"#;
    let paths = paths(&dir, &claude_settings(CLAUDE_SESSION_MATCHER), codex);
    assert!(
        herdr::drift(&bin, &paths).is_empty(),
        "a path containing rtk is not an RTK hook"
    );
}

#[test]
fn rtk_count_ignores_non_rtk_executables_that_mention_rtk_in_a_directory() {
    let dir = temp_dir("rtk-path-claude");
    let bin = stub_herdr(&dir, CURRENT);
    let claude = claude_settings(CLAUDE_SESSION_MATCHER).replace(
        "\"command\": \"~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use\" }",
        "\"command\": \"~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use\" },\n        { \"type\": \"command\", \"command\": \"C:/rtk-audit/log.exe --quiet\" }",
    );
    let paths = paths(&dir, &claude, &codex_hooks(1));
    assert!(
        herdr::drift(&bin, &paths).is_empty(),
        "C:/rtk-audit/log.exe is not an RTK hook"
    );
}

#[test]
fn rtk_count_recognises_rtk_executables_with_spaces_in_their_path() {
    let dir = temp_dir("rtk-quoted-path");
    let bin = stub_herdr(&dir, CURRENT);
    let codex = r#"{ "hooks": {
  "SessionStart": [ { "hooks": [ { "type": "command", "command": "\"C:/Users/u/.codex/hooks/herdr-agent-state.ps1\" session", "timeout": 10 } ] } ],
  "PreToolUse": [ { "matcher": "Bash", "hooks": [ { "type": "command", "command": "\"C:/Program Files/rtk/rtk.exe\" hook codex" } ] } ]
} }"#;
    let paths = paths(&dir, &claude_settings(CLAUDE_SESSION_MATCHER), codex);
    assert!(
        herdr::drift(&bin, &paths).is_empty(),
        "a quoted rtk.exe path is one RTK hook"
    );
}

#[test]
fn link_plugin_refuses_a_plugin_that_has_no_release_build() {
    let dir = temp_dir("plugin-unbuilt");
    fs::write(dir.join("herdr-plugin.toml"), "").unwrap();
    let error = herdr::link_plugin("herdr", &dir, false).expect_err("unbuilt plugin must not link");
    assert!(error.to_string().contains("zoetrope-plugin.exe"), "{error}");
    assert!(error.to_string().contains("release"), "{error}");
}

const RTK_PS_COMMAND: &str =
    "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex";

fn codex_with_pre_tool_hook(hook: &str) -> String {
    format!(
        r#"{{ "hooks": {{
  "SessionStart": [ {{ "hooks": [ {{ "type": "command", "command": "\"C:/Users/u/.codex/hooks/herdr-agent-state.ps1\" session", "timeout": 10 }} ] }} ],
  "PreToolUse": [ {{ "matcher": "Bash", "hooks": [ {hook} ] }} ]
}} }}"#
    )
}

#[test]
fn powershell_rtk_command_windows_form_counts_as_one_rtk_entry() {
    let dir = temp_dir("rtk-ps-form");
    let bin = stub_herdr(&dir, CURRENT);
    let hook = serde_json::json!({
        "type": "command",
        "command": "\"${OXIDE_RTK_PATH:-rtk}\" hook codex",
        "commandWindows": RTK_PS_COMMAND,
    })
    .to_string();
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_with_pre_tool_hook(&hook),
    );
    assert!(herdr::drift(&bin, &paths).is_empty());
}

#[test]
fn powershell_rtk_form_alone_counts_and_a_path_containing_rtk_does_not() {
    let dir = temp_dir("rtk-ps-only");
    let bin = stub_herdr(&dir, CURRENT);
    let rtk = serde_json::json!({"type": "command", "commandWindows": RTK_PS_COMMAND}).to_string();
    let other = serde_json::json!({
        "type": "command",
        "commandWindows": "& C:\\Users\\u\\rtk-notes\\tools\\notify.exe hook codex",
    })
    .to_string();
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_with_pre_tool_hook(&format!("{rtk},{other}")),
    );
    assert!(herdr::drift(&bin, &paths).is_empty());
}

/// Lines recorded from Herdr 0.9.5 `herdr integration status`.
const HERDR_095_STATUS: &str = "claude: current (v11) (C:\\Users\\u\\.claude\\settings.json)\r\ncodex: current (v10) (C:\\Users\\u\\.codex\\hooks.json)\r\n";

#[test]
fn install_accepts_the_v_prefixed_status_herdr_0_9_5_prints() {
    let dir = temp_dir("install-v-prefix");
    let bin = stub_herdr(&dir, HERDR_095_STATUS);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );

    herdr::install(&bin, &paths, false).expect("v-prefixed current status must pass");
}

#[test]
fn install_rejects_a_v_prefixed_current_status_for_the_wrong_version() {
    let dir = temp_dir("install-v-wrong");
    let status = "claude: current (v10) (C:\\x\\settings.json)\r\ncodex: current (v10) (C:\\x\\hooks.json)\r\n";
    let bin = stub_herdr(&dir, status);
    let paths = paths(
        &dir,
        &claude_settings(CLAUDE_SESSION_MATCHER),
        &codex_hooks(1),
    );

    let error = herdr::install(&bin, &paths, false).expect_err("wrong version must fail");
    assert!(error.to_string().contains("claude"), "{error}");
}
