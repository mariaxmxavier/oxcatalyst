//! Shared runner for `oxide-shell doctor <harness>` used by the SessionStart hooks.
//!
//! Runs the doctor from the stable Oxide bin directory under a bounded time and keeps its one
//! human line. Missing binary, timeout or a missing line all yield `None`, so callers fail open.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Longest time the doctor may run inside a session-start hook.
const DOCTOR_TIMEOUT: Duration = Duration::from_secs(5);
/// Interval between checks of the doctor process.
const POLL: Duration = Duration::from_millis(25);
/// Extra wait for the stderr reader after the doctor exits, in case a pipe is still open.
const POLL_GRACE: Duration = Duration::from_secs(1);
/// Prefix of the human line printed by `oxide-shell doctor <harness>`.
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

/// Runs `oxide-shell` with `args` and returns its human line.
///
/// Returns `None` when the binary is missing, the run exceeds the timeout, or no line is
/// printed. Stdout is discarded so the hook response stays the only JSON on stdout. Stderr is
/// read line by line and only the last human line is kept, so output size is not bounded by
/// the child. A grandchild that keeps the pipe open cannot hang the hook past the timeout.
#[must_use]
pub fn run(home: &Path, args: &[&str]) -> Option<String> {
    if home.as_os_str().is_empty() {
        return None;
    }
    let exe = shell_binary(home);
    if !exe.is_file() {
        return None;
    }
    let mut child = Command::new(&exe)
        .args(args)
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

/// Sets the doctor line as the visible `message` of a SessionStart result. A missing result
/// becomes a new object, so callers can add their own fields to the returned value.
#[must_use]
pub fn with_message(result: Option<Value>, line: &str) -> Value {
    let mut value = result.unwrap_or_else(|| json!({}));
    value["message"] = json!(line);
    value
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
