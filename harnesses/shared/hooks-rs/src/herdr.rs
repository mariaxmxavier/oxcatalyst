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

/// Oxide's Codex PreToolUse hook runs the pinned RTK executable named by this variable.
const RTK_PATH_VARIABLE: &str = "OXIDE_RTK_PATH";

/// Subcommand of Oxide's Claude PreToolUse hook, which runs `rtk rewrite`.
const OXIDE_CLAUDE_HOOK: &str = "hook claude-pre-tool-use";

/// Path of the Zoetrope plugin's release binary, relative to the plugin folder.
const ZOETROPE_BINARY: &str = "target/release/zoetrope-plugin.exe";

/// The agents whose Herdr integration Oxcatalyst declares and verifies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Agent {
    Claude,
    Codex,
}

impl Agent {
    /// The name Herdr uses for the agent in `integration install` and `integration status`.
    fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    /// The config file Herdr writes this agent's Herdr entries into.
    fn config(self, paths: &Paths) -> &Path {
        match self {
            Self::Claude => &paths.claude_settings,
            Self::Codex => &paths.codex_hooks,
        }
    }
}

/// A hook entry Oxcatalyst declares for one agent: the Herdr event and matcher it must hold, and
/// the integration version Herdr must report as current.
struct DeclaredEntry {
    agent: Agent,
    event: &'static str,
    matcher: Option<&'static str>,
    version: u32,
}

/// The Herdr entries Oxcatalyst declares for each agent.
const DECLARED: [DeclaredEntry; 2] = [
    DeclaredEntry {
        agent: Agent::Claude,
        event: "SessionStart",
        matcher: Some(CLAUDE_SESSION_MATCHER),
        version: 11,
    },
    DeclaredEntry {
        agent: Agent::Codex,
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
    value
        .filter(|v| !v.is_empty())
        .unwrap_or("herdr")
        .to_owned()
}

/// The Herdr binary for this process.
pub fn bin() -> String {
    bin_from_env(std::env::var("HERDR_BIN_PATH").ok().as_deref())
}

/// Runs `herdr integration install` for Claude and Codex, then verifies the declared entries.
/// A dry run only lists the planned calls.
pub fn install(bin: &str, paths: &Paths, dry_run: bool) -> io::Result<Vec<String>> {
    if dry_run {
        return Ok(DECLARED
            .iter()
            .map(|entry| format!("herdr    integration install {}", entry.agent.name()))
            .collect());
    }
    for entry in &DECLARED {
        let name = entry.agent.name();
        let output = run(bin, &["integration", "install", name]).map_err(|error| {
            io::Error::other(format!(
                "herdr integration install {name} did not run ({bin}): {error}"
            ))
        })?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "herdr integration install {name} failed ({})",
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
    Ok(DECLARED
        .iter()
        .map(|entry| {
            format!(
                "herdr    {} integration verified (v{})",
                entry.agent.name(),
                entry.version
            )
        })
        .collect())
}

/// Registers the Zoetrope plugin folder with Herdr through `herdr plugin link`. The folder must
/// hold `herdr-plugin.toml` and a release build of `zoetrope-plugin.exe`, because the manifest
/// runs that binary. A dry run only lists the planned call.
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
    let binary = plugin_dir.join(ZOETROPE_BINARY);
    if !binary.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "Zoetrope release build missing: {} (build the plugin in release mode before linking)",
                binary.display()
            ),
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
    for entry in &DECLARED {
        if let Some(text) = &status {
            problems.extend(check_status(text, entry));
        }
        problems.extend(check_config(entry.agent.config(paths), entry));
    }
    problems
}

fn run(bin: &str, args: &[&str]) -> io::Result<Output> {
    Command::new(bin).args(args).stdin(Stdio::null()).output()
}

fn exit_code(output: &Output) -> String {
    output
        .status
        .code()
        .map_or_else(|| "no exit code".into(), |code| format!("exit {code}"))
}

fn check_status(text: &str, entry: &DeclaredEntry) -> Vec<String> {
    let name = entry.agent.name();
    let prefix = format!("{name}: ");
    let Some(state) = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
    else {
        return vec![format!(
            "missing  herdr {name} integration not listed by herdr integration status (run install)"
        )];
    };
    // Herdr 0.9.5 prints `current (v11)`; older builds printed `current (11)`.
    let current = |want: String| state.starts_with(&want);
    if current(format!("current (v{})", entry.version))
        || current(format!("current ({})", entry.version))
    {
        Vec::new()
    } else {
        vec![format!(
            "mismatch herdr {name} integration is '{state}' (expected current v{})",
            entry.version
        )]
    }
}

fn check_config(path: &Path, entry: &DeclaredEntry) -> Vec<String> {
    let name = path.display();
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return vec![format!("missing  {name} (run install)")],
    };
    let doc: Value = match serde_json::from_slice(&bytes) {
        Ok(doc) => doc,
        Err(error) => return vec![format!("mismatch {name} is not valid JSON: {error}")],
    };
    let mut problems = check_session_entry(&doc, &name.to_string(), entry);
    let rtk = rtk_hook_count(&doc);
    if rtk != 1 {
        problems.push(format!(
            "mismatch {name} has {rtk} RTK hook entries (expected exactly 1)"
        ));
    }
    problems
}

fn check_session_entry(doc: &Value, name: &str, entry: &DeclaredEntry) -> Vec<String> {
    let agent = entry.agent.name();
    let herdr: Vec<(Option<String>, String)> = commands(doc, Some(entry.event))
        .into_iter()
        .filter(|(_, command)| command.contains(SCRIPT))
        .collect();
    if herdr.is_empty() {
        return vec![format!(
            "missing  herdr {agent} {} entry in {name} (run install)",
            entry.event
        )];
    }
    let want = entry.matcher.map(str::to_owned);
    if herdr.iter().any(|(matcher, _)| *matcher == want) {
        return Vec::new();
    }
    let got = herdr[0].0.clone().unwrap_or_else(|| "(none)".into());
    vec![format!(
        "mismatch herdr {agent} {} matcher is {got} in {name} (expected {})",
        entry.event,
        want.unwrap_or_else(|| "(none)".into())
    )]
}

/// Whether a hook command is an RTK hook. Matches on the executable, not on any text in the
/// command, so a path or argument that merely contains "rtk" does not count. The executable is
/// `rtk` or `rtk.exe`, Oxide's Codex hook (`${OXIDE_RTK_PATH:-rtk}`), or Oxide's Claude
/// PreToolUse hook (`oxide-shell.exe hook claude-pre-tool-use`), which runs `rtk rewrite`.
pub(crate) fn is_rtk(command: &str) -> bool {
    let executable = executable_of(command);
    if executable.contains(RTK_PATH_VARIABLE) {
        return true;
    }
    let file = executable
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(executable)
        .to_ascii_lowercase();
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    stem == "rtk" || (stem == "oxide-shell" && command.contains(OXIDE_CLAUDE_HOOK))
}

/// How many hooks are RTK hooks. A hook counts once when its `command` or its `commandWindows`
/// (the PowerShell form Codex runs on Windows) is an RTK command.
fn rtk_hook_count(doc: &Value) -> usize {
    let Some(events) = doc.get("hooks").and_then(Value::as_object) else {
        return 0;
    };
    events
        .values()
        .flat_map(|entries| entries.as_array().into_iter().flatten())
        .flat_map(|entry| {
            entry
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .filter(|hook| {
            ["command", "commandWindows"]
                .iter()
                .filter_map(|key| hook.get(*key).and_then(Value::as_str))
                .any(is_rtk)
        })
        .count()
}

/// The executable at the start of a hook command, without quotes. A quoted path may hold spaces.
/// A leading PowerShell call operator (`& `) is skipped.
fn executable_of(command: &str) -> &str {
    let trimmed = command.trim_start();
    let trimmed = trimmed.strip_prefix("& ").map_or(trimmed, str::trim_start);
    match trimmed.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => trimmed.split_whitespace().next().unwrap_or(""),
    }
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
            for hook in entry
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(command) = hook.get("command").and_then(Value::as_str) {
                    found.push((matcher.clone(), command.to_owned()));
                }
            }
        }
    }
    found
}
