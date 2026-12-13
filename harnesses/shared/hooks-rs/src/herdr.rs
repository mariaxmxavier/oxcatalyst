//! Herdr integration for Claude and Codex. Runs Herdr's own integration installer, then checks
//! that the agent config files hold the entries Oxcatalyst declares: one Herdr-tagged SessionStart
//! entry per agent with the declared matcher and integration version, and exactly one RTK hook.

use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

/// Claude's documented SessionStart sources, as Herdr declares them for its Claude hook.
const CLAUDE_SESSION_MATCHER: &str = "^(startup|resume|clear|compact|fork)$";

/// Herdr writes `herdr-agent-state.sh` and `.ps1`; the stem identifies a Herdr-tagged command.
const SCRIPT: &str = "herdr-agent-state";

/// Command text that marks an RTK hook: RTK's own hook, or Oxide's Claude PreToolUse hook that
/// runs `rtk rewrite`.
const RTK_MARKERS: &[&str] = &["rtk", "claude-pre-tool-use"];

struct Expected {
    target: &'static str,
    event: &'static str,
    matcher: Option<&'static str>,
    version: u32,
}

/// The Herdr entries Oxcatalyst declares for each agent.
const EXPECTED: [Expected; 2] = [
    Expected {
        target: "claude",
        event: "SessionStart",
        matcher: Some(CLAUDE_SESSION_MATCHER),
        version: 11,
    },
    Expected {
        target: "codex",
        event: "SessionStart",
        matcher: None,
        version: 10,
    },
];

/// Config files Herdr writes into and Oxcatalyst verifies.
pub struct Paths {
    pub claude_settings: PathBuf,
    pub codex_hooks: PathBuf,
}

/// Resolves the Herdr binary from `HERDR_BIN_PATH`, falling back to `herdr` on PATH.
pub fn bin_from_env(value: Option<&str>) -> String {
    value.filter(|v| !v.is_empty()).unwrap_or("herdr").to_owned()
}

/// The Herdr binary for this process.
pub fn bin() -> String {
    bin_from_env(std::env::var("HERDR_BIN_PATH").ok().as_deref())
}

/// Runs `herdr integration install` for Claude and Codex, then verifies the declared entries.
/// A dry run only lists the planned calls.
pub fn install(bin: &str, paths: &Paths, dry_run: bool) -> io::Result<Vec<String>> {
    if dry_run {
        return Ok(EXPECTED
            .iter()
            .map(|e| format!("herdr    integration install {}", e.target))
            .collect());
    }
    for expected in &EXPECTED {
        let output = run(bin, &["integration", "install", expected.target]).map_err(|error| {
            io::Error::other(format!(
                "herdr integration install {} did not run ({bin}): {error}",
                expected.target
            ))
        })?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "herdr integration install {} failed ({})",
                expected.target,
                exit_code(&output)
            )));
        }
    }
    let problems = drift(bin, paths);
    if !problems.is_empty() {
        return Err(io::Error::other(format!(
            "herdr integration check failed:\n  {}",
            problems.join("\n  ")
        )));
    }
    Ok(EXPECTED
        .iter()
        .map(|e| format!("herdr    {} integration verified (v{})", e.target, e.version))
        .collect())
}

/// Registers the Zoetrope plugin folder with Herdr through `herdr plugin link`. The folder must
/// hold `herdr-plugin.toml`. A dry run only lists the planned call.
pub fn link_plugin(bin: &str, plugin_dir: &Path, dry_run: bool) -> io::Result<Vec<String>> {
    let folder = plugin_dir.display().to_string();
    if dry_run {
        return Ok(vec![format!("herdr    plugin link {folder}")]);
    }
    if !plugin_dir.join("herdr-plugin.toml").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Zoetrope plugin manifest herdr-plugin.toml not found in {folder}"),
        ));
    }
    let output = run(bin, &["plugin", "link", &folder]).map_err(|error| {
        io::Error::other(format!(
            "herdr plugin link {folder} did not run ({bin}): {error}"
        ))
    })?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "herdr plugin link {folder} failed ({})",
            exit_code(&output)
        )));
    }
    Ok(vec![format!("herdr    zoetrope plugin linked ({folder})")])
}

/// Read-only check: Herdr's integration status and both config files against the declaration.
/// An empty result means they agree.
pub fn drift(bin: &str, paths: &Paths) -> Vec<String> {
    let mut problems = Vec::new();
    let status = match run(bin, &["integration", "status"]) {
        Ok(output) if output.status.success() => {
            Some(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => {
            problems.push(format!(
                "missing  herdr integration status failed ({})",
                exit_code(&output)
            ));
            None
        }
        Err(error) => {
            problems.push(format!(
                "missing  herdr integration status did not run ({bin}): {error}"
            ));
            None
        }
    };
    for expected in &EXPECTED {
        if let Some(text) = &status {
            problems.extend(check_status(text, expected));
        }
        let path = match expected.target {
            "claude" => &paths.claude_settings,
            _ => &paths.codex_hooks,
        };
        problems.extend(check_config(path, expected));
    }
    problems
}

fn run(bin: &str, args: &[&str]) -> io::Result<Output> {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
}

fn exit_code(output: &Output) -> String {
    output
        .status
        .code()
        .map_or_else(|| "no exit code".into(), |code| format!("exit {code}"))
}

fn check_status(text: &str, expected: &Expected) -> Vec<String> {
    let prefix = format!("{}: ", expected.target);
    let Some(state) = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
    else {
        return vec![format!(
            "missing  herdr {} integration not listed by herdr integration status (run install)",
            expected.target
        )];
    };
    let want = format!("current ({})", expected.version);
    if state.starts_with(&want) {
        Vec::new()
    } else {
        vec![format!(
            "mismatch herdr {} integration is '{state}' (expected current v{})",
            expected.target, expected.version
        )]
    }
}

fn check_config(path: &Path, expected: &Expected) -> Vec<String> {
    let name = path.display();
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return vec![format!("missing  {name} (run install)")],
    };
    let doc: Value = match serde_json::from_slice(&bytes) {
        Ok(doc) => doc,
        Err(error) => return vec![format!("mismatch {name} is not valid JSON: {error}")],
    };
    let mut problems = check_session_entry(&doc, &name.to_string(), expected);
    let rtk = commands(&doc, None)
        .iter()
        .filter(|(_, command)| is_rtk(command))
        .count();
    if rtk != 1 {
        problems.push(format!(
            "mismatch {name} has {rtk} RTK hook entries (expected exactly 1)"
        ));
    }
    problems
}

fn check_session_entry(doc: &Value, name: &str, expected: &Expected) -> Vec<String> {
    let herdr: Vec<(Option<String>, String)> = commands(doc, Some(expected.event))
        .into_iter()
        .filter(|(_, command)| command.contains(SCRIPT))
        .collect();
    if herdr.is_empty() {
        return vec![format!(
            "missing  herdr {} {} entry in {name} (run install)",
            expected.target, expected.event
        )];
    }
    let want = expected.matcher.map(str::to_owned);
    if herdr.iter().any(|(matcher, _)| *matcher == want) {
        return Vec::new();
    }
    let got = herdr[0].0.clone().unwrap_or_else(|| "(none)".into());
    vec![format!(
        "mismatch herdr {} {} matcher is {got} in {name} (expected {})",
        expected.target,
        expected.event,
        want.unwrap_or_else(|| "(none)".into())
    )]
}

fn is_rtk(command: &str) -> bool {
    let lower = command.to_ascii_lowercase();
    RTK_MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Every `(matcher, command)` under one event, or under all events when `event` is `None`.
fn commands(doc: &Value, event: Option<&str>) -> Vec<(Option<String>, String)> {
    let mut found = Vec::new();
    let Some(events) = doc.get("hooks").and_then(Value::as_object) else {
        return found;
    };
    for (name, entries) in events {
        if event.is_some_and(|wanted| wanted != name) {
            continue;
        }
        for entry in entries.as_array().into_iter().flatten() {
            let matcher = entry
                .get("matcher")
                .and_then(Value::as_str)
                .filter(|m| !m.is_empty())
                .map(str::to_owned);
            for hook in entry.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                if let Some(command) = hook.get("command").and_then(Value::as_str) {
                    found.push((matcher.clone(), command.to_owned()));
                }
            }
        }
    }
    found
}
