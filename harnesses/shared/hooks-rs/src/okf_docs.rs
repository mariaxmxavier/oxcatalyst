//! Rust port of the OKF documentation Stop hook.

use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

pub const PASS: &str =
    "okf-docs: written Markdown concepts have OKF frontmatter and folders are indexed";
pub const MESSAGE: &str = "Files were created in this task without OKF documentation. Write the documents listed below with the okf-docs skill (skills/okf-docs), then finish again.";
const MAX_TRANSCRIPT: u64 = 16 * 1024 * 1024;

/// Repo-relative paths passed to Write during this transcript, in first-seen order.
pub fn written_paths(transcript: &str, cwd: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for line in transcript.split('\n') {
        if !line.contains("\"tool_use\"") || !line.to_ascii_lowercase().contains(".md\"") {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(content) = entry.pointer("/message/content").and_then(Value::as_array) else {
            continue;
        };
        for block in content {
            if block.get("type").and_then(Value::as_str) != Some("tool_use")
                || block.get("name").and_then(Value::as_str) != Some("Write")
            {
                continue;
            }
            let Some(file) = block.pointer("/input/file_path").and_then(Value::as_str) else {
                continue;
            };
            let path = Path::new(file);
            let absolute = if path.is_absolute() {
                path.to_owned()
            } else {
                cwd.join(path)
            };
            let Some(relative) = lexical_relative(cwd, &absolute) else {
                continue;
            };
            if relative.as_os_str().is_empty()
                || relative.components().any(|c| {
                    matches!(
                        c,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                })
            {
                continue;
            }
            let components: Vec<String> = relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            if components
                .iter()
                .any(|part| part == ".git" || part == "node_modules")
            {
                continue;
            }
            let rel = components.join("/");
            if !is_concept_markdown(&rel) {
                continue;
            }
            if seen.insert(rel.clone()) {
                found.push(rel);
            }
        }
    }
    found
}

/// A Markdown file other than the generated `index.md` / `log.md`.
fn is_concept_markdown(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel).to_ascii_lowercase();
    name.ends_with(".md") && name != "index.md" && name != "log.md"
}

/// Required documents and their failure reasons, empty when the written paths are indexed.
pub fn missing_docs(cwd: &Path, paths: &[String]) -> Vec<(String, String)> {
    let mut problems: Vec<(String, String)> = Vec::new();
    let mut problem_indices = HashMap::new();
    let mut folders = Vec::new();
    let mut folder_seen = HashSet::new();
    let mut add = |path: String, reason: String| {
        if let Some(index) = problem_indices.get(&path).copied() {
            problems[index] = (path, reason);
        } else {
            problem_indices.insert(path.clone(), problems.len());
            problems.push((path, reason));
        }
    };
    for rel in paths {
        if !is_concept_markdown(rel) {
            continue;
        }
        if let Some(reason) = document_problem(&cwd.join(rel), true, false) {
            add(rel.clone(), reason);
        }
        let parts: Vec<&str> = rel.split('/').collect();
        for count in (0..parts.len()).rev() {
            let folder = parts[..count].join("/");
            if folder_seen.insert(folder.clone()) {
                folders.push(folder);
            }
        }
    }
    for folder in folders {
        let rel = if folder.is_empty() {
            "index.md".to_owned()
        } else {
            format!("{folder}/index.md")
        };
        let reason = document_problem(&cwd.join(&rel), false, folder.is_empty());
        if let Some(reason) = reason {
            add(rel, reason);
        }
    }
    problems
}

/// Apply Stop-hook gating and return a deny response when created Markdown lacks OKF docs/indexes.
pub fn check(event: &Value) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("Stop")
        || event.get("stop_hook_active") == Some(&Value::Bool(true))
    {
        return None;
    }
    let cwd = Path::new(event.get("cwd")?.as_str()?);
    let transcript_path = Path::new(event.get("transcript_path")?.as_str()?);
    let metadata = fs::metadata(transcript_path).ok()?;
    if metadata.len() > MAX_TRANSCRIPT || !metadata.is_file() {
        return None;
    }
    let transcript = fs::read_to_string(transcript_path).ok()?;
    let paths = written_paths(&transcript, cwd);
    if paths.is_empty() {
        return None;
    }
    let missing = missing_docs(cwd, &paths);
    if missing.is_empty() {
        return None;
    }
    let list = missing
        .iter()
        .map(|(path, reason)| format!("  - {path} ({reason})"))
        .collect::<Vec<_>>()
        .join("\n");
    let deny = format!(
        "{MESSAGE}\n{list}\nEach created Markdown concept needs frontmatter with `type`, `title`, `description` and `resource`; non-Markdown files need no sidecar; each folder index.md lists its Markdown concepts as bullets; the root index.md carries `okf_version: \"0.3\"`."
    );
    Some(
        json!({"deny": deny, "message": format!("okf-docs: {} OKF document(s) missing", missing.len())}),
    )
}

fn document_problem(path: &Path, needs_type: bool, needs_version: bool) -> Option<String> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return Some("missing".into()),
    };
    if !metadata.is_file() {
        return Some("missing".into());
    }
    let text = fs::read_to_string(path).ok()?;
    let block = frontmatter(&text);
    if needs_type && !block.is_some_and(has_type) {
        return Some("no frontmatter with type".into());
    }
    if needs_version && !block.is_some_and(has_version) {
        return Some("no okf_version in frontmatter".into());
    }
    None
}

fn frontmatter(text: &str) -> Option<&str> {
    let text = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let re = Regex::new(r"(?s)^(.*?)\r?\n---").unwrap();
    re.captures(text).and_then(|c| c.get(1)).map(|m| m.as_str())
}
fn has_type(block: &str) -> bool {
    Regex::new(r"(?m)^type:\s*\S").unwrap().is_match(block)
}
fn has_version(block: &str) -> bool {
    Regex::new(r"(?m)^okf_version:\s*\S")
        .unwrap()
        .is_match(block)
}

fn lexical_relative(base: &Path, target: &Path) -> Option<PathBuf> {
    let base = normalize(base)?;
    let target = normalize(target)?;
    let base_parts: Vec<_> = base.components().collect();
    let target_parts: Vec<_> = target.components().collect();
    let common = base_parts
        .iter()
        .zip(&target_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut relative = PathBuf::new();
    for _ in common..base_parts.len() {
        relative.push("..");
    }
    for part in &target_parts[common..] {
        relative.push(part.as_os_str());
    }
    Some(relative)
}
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    return None;
                }
            }
            other => result.push(other.as_os_str()),
        }
    }
    Some(result)
}
