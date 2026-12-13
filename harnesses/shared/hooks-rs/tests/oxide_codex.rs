#[path = "../src/oxide_codex.rs"]
mod oxide_codex;
#[path = "../src/oxide_doctor.rs"]
mod oxide_doctor;

use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn temp_home(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-oxide-codex-{name}-{nanos}-{seq}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn human_line_is_the_oxide_prefixed_line_of_stderr() {
    let stderr = "warning: something\n  oxide: codex shell -> C:\\o\\bash.exe via PATH shim + MCP oxide-bash (ok)\n";
    assert_eq!(
        oxide_doctor::human_line(stderr).as_deref(),
        Some("oxide: codex shell -> C:\\o\\bash.exe via PATH shim + MCP oxide-bash (ok)")
    );
    assert_eq!(oxide_doctor::human_line("nothing here"), None);
}

#[test]
fn missing_shell_binary_returns_none_and_keeps_result_unchanged() {
    let home = temp_home("missing");
    assert_eq!(oxide_codex::run_doctor(&home), None);
    let result = Some(json!({"context": "guidance"}));
    assert_eq!(oxide_codex::augment(result.clone(), &home), result);
    assert_eq!(oxide_codex::augment(None, &home), None);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn only_ok_or_fixed_lines_count_as_healthy() {
    assert!(oxide_codex::is_healthy(
        "oxide: codex shell -> C:\\o\\bash.exe (ok)"
    ));
    assert!(oxide_codex::is_healthy(
        "oxide: codex shell -> C:\\o\\bash.exe (fixed)"
    ));
    assert!(!oxide_codex::is_healthy(
        "oxide: codex shell -> <no active release> (drift: path: user PATH order)"
    ));
}

#[test]
fn shell_binary_lives_in_the_stable_oxide_bin_directory() {
    let home = PathBuf::from(r"C:\Users\tester");
    assert_eq!(
        oxide_doctor::shell_binary(&home),
        home.join(".oxide").join("bin").join("oxide-shell.exe")
    );
}

#[test]
fn bash_guidance_names_the_bash_shell_and_the_mcp_tool() {
    assert!(oxide_codex::BASH_CONTEXT.contains("shell \"bash\""));
    assert!(oxide_codex::BASH_CONTEXT.contains("oxide-bash MCP tool"));
}
