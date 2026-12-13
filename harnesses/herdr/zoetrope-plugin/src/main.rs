//! Windows Zoetrope plugin for Herdr.
//!
//! Mirrors upstream Zoetrope's `herdr/pane.sh`, `resolve.sh` and `open.sh`:
//!
//! * `pane`: the graph pane's command. Reads the focused pane from
//!   `HERDR_PLUGIN_CONTEXT_JSON`, asks Herdr for it through `HERDR_BIN_PATH`,
//!   and runs `zoe --provider <agent> --follow <session id>` when the pane runs
//!   a Claude or Codex session. Failures are shown and held until Enter.
//! * `open [overlay|popup|split|tab|zoomed]`: the action. Closes the plugin's
//!   own pane when the focused pane is one, otherwise opens the graph pane.

use serde_json::Value;
use std::env;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio, exit};

const DEFAULT_PLUGIN_ID: &str = "oxcatalyst.zoetrope";
const PLACEMENTS: [&str; 5] = ["overlay", "popup", "split", "tab", "zoomed"];

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("pane") if args.len() == 1 => pane(),
        Some("open") if args.len() <= 2 => open(args.get(1).map(String::as_str)),
        _ => {
            eprintln!(
                "usage: zoetrope-plugin pane | open [overlay|popup|split|tab|zoomed]"
            );
            2
        }
    };
    exit(code);
}

fn pane() -> i32 {
    match resolve_and_run() {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("zoetrope: {message}");
            hold();
            1
        }
    }
}

fn open(placement: Option<&str>) -> i32 {
    let placement = placement.unwrap_or("overlay");
    if !PLACEMENTS.contains(&placement) {
        eprintln!(
            "zoetrope: unknown placement {placement}; use one of {}",
            PLACEMENTS.join(", ")
        );
        return 2;
    }
    match open_or_close(placement) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("zoetrope: {message}");
            1
        }
    }
}

fn resolve_and_run() -> Result<(), String> {
    let id = focused_pane_id().ok_or("no focused pane in the Herdr plugin context")?;
    let pane = pane_get(&id)?;
    let session = pane
        .get("agent_session")
        .filter(|s| s.is_object())
        .ok_or(
            "focused pane has no agent session; start Claude or Codex in it, \
             or run `herdr integration install`",
        )?;
    let agent = text(session, "agent");
    if agent.is_empty() {
        return Err("focused pane's agent session is not read yet; wait for the agent's \
                    SessionStart hook or run `herdr integration install`"
            .into());
    }
    if agent != "claude" && agent != "codex" {
        return Err(format!("focused pane runs {agent}, not claude or codex"));
    }
    let kind = text(session, "kind");
    if kind != "id" {
        return Err(format!("agent session kind is {kind}, expected id"));
    }
    let value = text(session, "value");
    if value.is_empty() {
        return Err("agent session has no id".into());
    }
    run_zoe(agent, value)
}

fn open_or_close(placement: &str) -> Result<(), String> {
    if let Some(id) = focused_pane_id() {
        let pane = pane_get(&id)?;
        if text(&pane, "label") == "zoetrope" && text(&pane, "agent").is_empty() {
            herdr_raw(&["plugin", "pane", "close", &id])?;
            return Ok(());
        }
    }
    let plugin = env::var("HERDR_PLUGIN_ID")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_PLUGIN_ID.to_string());
    herdr_raw(&[
        "plugin",
        "pane",
        "open",
        "--plugin",
        &plugin,
        "--entrypoint",
        "graph",
        "--placement",
        placement,
    ])?;
    Ok(())
}

fn run_zoe(agent: &str, session: &str) -> Result<(), String> {
    let zoe = env::var("ZOE_BIN")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "zoe".to_string());
    let mut command = Command::new(&zoe);
    command.args(["--provider", agent, "--follow", session]);
    if let Some(profile) = env::var_os("USERPROFILE") {
        if env::var_os("HOME").is_none() {
            command.env("HOME", &profile);
        }
        if agent == "codex" && env::var_os("CODEX_HOME").is_none() {
            command.env("CODEX_HOME", PathBuf::from(&profile).join(".codex"));
        }
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!(
            "zoe exited with code {}",
            status.code().unwrap_or(-1)
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(format!(
            "zoe not found at {zoe}; install Zoetrope or set ZOE_BIN"
        )),
        Err(e) => Err(format!("cannot run zoe at {zoe}: {e}")),
    }
}

/// Focused pane id from `HERDR_PLUGIN_CONTEXT_JSON`, if present.
fn focused_pane_id() -> Option<String> {
    let context = env::var("HERDR_PLUGIN_CONTEXT_JSON").ok()?;
    let value: Value = serde_json::from_str(&context).ok()?;
    value
        .get("focused_pane_id")?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// The `result.pane` object of `herdr pane get <id>`.
fn pane_get(id: &str) -> Result<Value, String> {
    let stdout = herdr_raw(&["pane", "get", id])?;
    parse_json(&stdout)?
        .pointer("/result/pane")
        .cloned()
        .ok_or_else(|| "Herdr returned unreadable output".to_string())
}

/// Runs the Herdr CLI and returns its stdout, turning Herdr errors into messages.
fn herdr_raw(args: &[&str]) -> Result<String, String> {
    let bin = env::var("HERDR_BIN_PATH")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "herdr".to_string());
    let output = Command::new(&bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run Herdr at {bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if let Ok(value) = serde_json::from_str::<Value>(stdout.trim()) {
        if let Some(message) = value.pointer("/error/message").and_then(Value::as_str) {
            return Err(format!("Herdr error: {message}"));
        }
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "Herdr error: exited with code {} {stderr}",
            output.status.code().unwrap_or(-1)
        )
        .trim_end()
        .to_string());
    }
    Ok(stdout)
}

fn parse_json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text.trim()).map_err(|_| "Herdr returned unreadable output".to_string())
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Keeps the message on screen until a key press, as upstream does.
fn hold() {
    eprint!("  press enter to close ");
    let _ = io::stderr().flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
}
