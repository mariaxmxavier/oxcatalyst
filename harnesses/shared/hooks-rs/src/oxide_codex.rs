//! Codex SessionStart integration with Oxide.
//!
//! Re-checks the Oxide Codex wiring after a Codex update by running
//! `oxide-shell doctor codex --fix --no-log`. Its one human line becomes the visible
//! `systemMessage`, and the Bash guidance becomes model context. Missing binary, timeout or
//! a missing line all fail open: the hook result is returned unchanged.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Model context added when the Oxide shell is installed.
pub const BASH_CONTEXT: &str = "Bash commands: pass shell \"bash\" (Oxide bash is first on PATH) or use the oxide-bash MCP tool.";
/// Longest time the doctor may run inside the session-start hook.
const DOCTOR_TIMEOUT: Duration = Duration::from_secs(5);
/// Interval between checks of the doctor process.
const POLL: Duration = Duration::from_millis(25);
/// Extra wait for the stderr reader after the doctor exits, in case a pipe is still open.
const POLL_GRACE: Duration = Duration::from_secs(1);
/// Prefix of the human line printed by `oxide-shell doctor codex`.
const LINE_PREFIX: &str = "oxide:";

/// Path of `oxide-shell.exe` in the stable Oxide bin directory under `home`.
#[must_use]
pub fn shell_binary(home: &Path) -> PathBuf {
    home.join(".oxide").join("bin").join("oxide-shell.exe")
}

/// Extracts the doctor's human line from its stderr text.
#[must_use]
pub fn human_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(LINE_PREFIX))
        .map(str::to_owned)
}

/// Runs `oxide-shell doctor codex --fix --no-log` and returns its human line.
///
/// Returns `None` when the binary is missing, the run exceeds the timeout, or no line is
/// printed. Stdout is discarded so the hook response stays the only JSON on stdout. Stderr is
/// read line by line and only the last human line is kept, so output size is not bounded by
/// the child. A grandchild that keeps the pipe open cannot hang the hook past the timeout.
#[must_use]
pub fn run_doctor(home: &Path) -> Option<String> {
    if home.as_os_str().is_empty() {
        return None;
    }
    let exe = shell_binary(home);
    if !exe.is_file() {
        return None;
    }
    let mut child = Command::new(&exe)
        .args(["doctor", "codex", "--fix", "--no-log"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let stderr = child.stderr.take()?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut found = None;
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(human) = human_line(&line) {
                found = Some(human);
            }
        }
        let _ = sender.send(found);
    });
    let deadline = Instant::now() + DOCTOR_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => {
                kill_tree(&mut child);
                return None;
            }
        }
    }
    receiver.recv_timeout(POLL_GRACE).ok().flatten()
}

/// Kills the doctor and its children (it reads the user PATH through PowerShell on Windows).
fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Whether the doctor line reports a working shell: it ends with `(ok)` or `(fixed)`, not
/// `(drift: ...)`. The exit status is not kept, so the line is the only signal.
#[must_use]
pub fn is_healthy(line: &str) -> bool {
    line.ends_with("(ok)") || line.ends_with("(fixed)")
}

/// Adds the doctor line as `message` and, when the line reports a working shell, the Bash
/// guidance to `context` of a SessionStart result. Drift is shown in `message` only, so the
/// model is not sent to a shell that is not wired. With no installed Oxide shell, or no doctor
/// line, `result` is returned unchanged.
#[must_use]
pub fn augment(result: Option<Value>, home: &Path) -> Option<Value> {
    let Some(line) = run_doctor(home) else {
        return result;
    };
    let mut value = result.unwrap_or_else(|| json!({}));
    if is_healthy(&line) {
        let context = match value.get("context").and_then(Value::as_str) {
            Some(existing) if !existing.trim().is_empty() => {
                format!("{existing}\n{BASH_CONTEXT}")
            }
            _ => BASH_CONTEXT.to_owned(),
        };
        value["context"] = json!(context);
    }
    value["message"] = json!(line);
    Some(value)
}
