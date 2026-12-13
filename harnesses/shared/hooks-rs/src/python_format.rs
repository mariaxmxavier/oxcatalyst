//! Rust port of the Python-format hook and its edited-file resolution helpers.

use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const PASS: &str = "python-format: no Python file reformatted";
pub const TIMEOUT: Duration = Duration::from_secs(15);
/// The formatter program and the arguments it runs with.
pub const BLACK_COMMAND: &str = "black";
pub const BLACK_ARGS: [&str; 1] = ["--quiet"];
const MAX_CONTEXT: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlackResult {
    pub status: i32,
    pub stderr: String,
}

/// Format edited Python files, returning model context when files changed or Black cannot parse.
pub fn check(event: &Value) -> Option<Value> {
    check_with(event, run_black)
}

/// Same logic with an injectable formatter runner for isolated tests.
pub fn check_with<F>(event: &Value, mut run: F) -> Option<Value>
where
    F: FnMut(&Path, &Path) -> Result<BlackResult, String>,
{
    let cwd = event.get("cwd")?.as_str()?;
    let files = edited_python_files(event);
    let mut messages = Vec::new();
    for file in files {
        let before = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };
        let result = match run(&file, Path::new(cwd)) {
            Ok(result) => result,
            Err(_) => continue,
        };
        let name = file
            .strip_prefix(
                canonical(Path::new(cwd))
                    .as_deref()
                    .unwrap_or(Path::new(cwd)),
            )
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if result.status != 0 && contains_parse_error(&result.stderr) {
            messages.push(format!(
                "Black could not format {name}: {}",
                truncate_utf16(result.stderr.trim(), 1_000)
            ));
        } else if result.status == 0 && fs::read(&file).is_ok_and(|after| after != before) {
            messages.push(format!("Black formatted {name}."));
        }
    }
    if messages.is_empty() {
        return None;
    }
    let context = truncate_utf16(&messages.join("\n"), MAX_CONTEXT);
    Some(json!({"context": context}))
}

/// Resolve edited `.py` and `.pyi` files from Write, Edit, or apply_patch events.
pub fn edited_python_files(event: &Value) -> Vec<PathBuf> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("PostToolUse") {
        return Vec::new();
    }
    let Some(cwd) = event.get("cwd").and_then(Value::as_str) else {
        return Vec::new();
    };
    let Some(root) = canonical(Path::new(cwd)) else {
        return Vec::new();
    };
    let Some(tool) = event.get("tool_name").and_then(Value::as_str) else {
        return Vec::new();
    };
    let paths = match tool {
        "Write" | "Edit" => event
            .pointer("/tool_input/file_path")
            .and_then(Value::as_str)
            .map(|p| vec![p.to_owned()])
            .unwrap_or_default(),
        "apply_patch" => parse_patch_paths(patch_content(event)),
        _ => Vec::new(),
    };
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter_map(|named| {
            if !is_python(&named) {
                return None;
            }
            let path = Path::new(&named);
            let joined = if path.is_absolute() {
                path.to_owned()
            } else {
                root.join(path)
            };
            let real = canonical(&joined)?;
            if real == root
                || !real.starts_with(&root)
                || !real.is_file()
                || !seen.insert(real.clone())
            {
                return None;
            }
            Some(real)
        })
        .collect()
}

fn patch_content(event: &Value) -> Option<&str> {
    let input = event.get("tool_input")?;
    if let Some(text) = input.as_str() {
        return Some(text);
    }
    let object = input.as_object()?;
    ["command", "patch", "input"].iter().find_map(|key| {
        object
            .get(*key)
            .filter(|v| !v.is_null())
            .and_then(Value::as_str)
    })
}

fn parse_patch_paths(patch: Option<&str>) -> Vec<String> {
    patch
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|line| {
            let rest = line.strip_prefix("*** ")?;
            ["Add File: ", "Update File: ", "Move to: "]
                .iter()
                .find_map(|prefix| rest.strip_prefix(prefix))
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
        })
        .collect()
}

fn is_python(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".py") || lower.ends_with(".pyi")
}

fn canonical(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}

fn contains_parse_error(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("cannot parse")
        || lower.contains("syntaxerror")
        || lower.contains("invalid syntax")
}

fn truncate_utf16(text: &str, units: usize) -> String {
    String::from_utf16_lossy(&text.encode_utf16().take(units).collect::<Vec<_>>())
}

fn run_black(file: &Path, cwd: &Path) -> Result<BlackResult, String> {
    let mut command = Command::new(BLACK_COMMAND);
    command
        .args(BLACK_ARGS)
        .arg(file)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW, matching windowsHide.
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let Some(stderr) = child.stderr.take() else {
        return Err("Black stderr unavailable".into());
    };
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(1_048_576).read_to_end(&mut bytes);
        bytes
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(-1),
            Ok(None) if start.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("Black timed out or could not be waited".into());
            }
        }
    };
    let stderr = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    Ok(BlackResult { status, stderr })
}
