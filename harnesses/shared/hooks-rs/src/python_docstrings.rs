//! Rust implementation of the Python Google-style docstring checker hook.

use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub const PASS: &str = "python-docstrings: no docstring issues";
const MAX_OUTPUT: usize = 4_000;

/// Inspect the Python files written by a PostToolUse event and return findings as model context.
pub fn check(event: &Value) -> Option<Value> {
    let files = edited_python_files(event);
    if files.is_empty() {
        return None;
    }
    let findings: Vec<String> = files.iter().flat_map(|path| inspect_file(path)).collect();
    if findings.is_empty() {
        return None;
    }
    Some(
        json!({"context": format!("Python docstring findings:\n{}", truncate_utf16(&findings.join("\n"), MAX_OUTPUT))}),
    )
}

/// Inspect a Python source path and collect missing module/function/class section findings.
pub fn inspect_file(path: &Path) -> Vec<String> {
    let Ok(source) = fs::read_to_string(path) else {
        return Vec::new();
    };
    inspect_source(&source, &path.to_string_lossy())
}

/// Source parser/checker entrypoint, exposed for focused parser tests.
pub fn inspect_source(source: &str, path: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut findings = Vec::new();
    if module_docstring(&lines).is_none() {
        findings.push(format!("{path}:1: missing module docstring"));
    }

    let defs = definition_re();
    let mut scopes = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let indent = indentation(line);
        if let Some(caps) = defs.captures(line.trim_start()) {
            if let (Some(kind), Some(name)) = (caps.get(1), caps.get(2)) {
                if !name.as_str().starts_with('_') {
                    scopes.push(Definition {
                        kind: kind.as_str().to_owned(),
                        name: name.as_str().to_owned(),
                        line: index + 1,
                        indent,
                        signature: line.trim_start().to_owned(),
                    });
                }
            }
        }
    }

    for (scope_index, definition) in scopes.iter().enumerate() {
        let end = scopes
            .iter()
            .skip(scope_index + 1)
            .find(|other| other.indent <= definition.indent)
            .map(|next| next.line - 1)
            .unwrap_or(lines.len());
        let doc = direct_docstring(&lines, definition.line, end, definition.indent);
        let prefix = format!("{path}:{}: {}", definition.line, definition.name);
        let Some(doc) = doc else {
            findings.push(format!("{prefix}: missing docstring"));
            continue;
        };
        if definition.kind == "class" {
            continue;
        }
        let args = parameters(&definition.signature);
        let args_section = section_text(&doc, "Args").unwrap_or_default();
        for arg in args {
            if !args_section.lines().any(|line| argument_entry(line, &arg)) {
                findings.push(format!("{prefix}: missing Args entry for {arg}"));
            }
        }
        let body = body_lines(&lines, definition.line, end, definition.indent);
        let has_yield = body.iter().any(|line| word_present(line, "yield"));
        let has_return = body
            .iter()
            .any(|line| Regex::new(r"^\s*return\s+\S").unwrap().is_match(line));
        let required = if has_yield {
            Some("Yields")
        } else if has_return {
            Some("Returns")
        } else {
            None
        };
        if let Some(section) = required {
            if !has_section_heading(&doc, section) {
                findings.push(format!("{prefix}: missing {section} section"));
            }
        }
        if body
            .iter()
            .any(|line| Regex::new(r"^\s*raise(?:\s|$)").unwrap().is_match(line))
            && !has_section_heading(&doc, "Raises")
        {
            findings.push(format!("{prefix}: missing Raises section"));
        }
    }
    findings
}

#[derive(Debug)]
struct Definition {
    kind: String,
    name: String,
    line: usize,
    indent: usize,
    signature: String,
}

fn definition_re() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(?:async\s+)?(def|class)\s+([A-Za-z_][A-Za-z0-9_]*)\b").unwrap()
    })
}
fn indentation(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 8 } else { 1 })
        .sum()
}

fn module_docstring(lines: &[&str]) -> Option<String> {
    for (index, line) in lines.iter().enumerate() {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') || text.starts_with("#!") {
            continue;
        }
        return multiline_string_doc(lines, index, text);
    }
    None
}

fn direct_docstring(lines: &[&str], def_line: usize, end: usize, indent: usize) -> Option<String> {
    for (index, line) in lines.iter().enumerate().take(end).skip(def_line) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indentation(line) <= indent {
            return None;
        }
        return multiline_string_doc(lines, index, trimmed);
    }
    None
}

fn multiline_string_doc(lines: &[&str], start: usize, text: &str) -> Option<String> {
    let text = text
        .trim_start_matches(|c: char| matches!(c, 'r' | 'R' | 'u' | 'U' | 'b' | 'B' | 'f' | 'F'));
    let quote = if text.starts_with("\"\"\"") {
        "\"\"\""
    } else if text.starts_with("'''") {
        "'''"
    } else if text.starts_with('"') {
        "\""
    } else if text.starts_with('\'') {
        "'"
    } else {
        return None;
    };
    let body = &text[quote.len()..];
    if let Some(end) = body.find(quote) {
        return Some(body[..end].to_owned());
    }
    let mut collected = vec![body.to_owned()];
    for line in lines.iter().skip(start + 1) {
        if let Some(end) = line.find(quote) {
            collected.push(line[..end].to_owned());
            return Some(collected.join("\n"));
        }
        collected.push((*line).to_owned());
    }
    None
}

fn parameters(signature: &str) -> Vec<String> {
    let Some(open) = signature.find('(') else {
        return Vec::new();
    };
    let Some(close) = matching_paren(signature, open) else {
        return Vec::new();
    };
    let mut positional_only = Vec::new();
    let mut positional = Vec::new();
    let mut keyword_only = Vec::new();
    let mut vararg = None;
    let mut kwarg = None;
    let mut keyword_mode = false;
    for item in split_top_level(&signature[open + 1..close], ',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if item == "/" {
            positional_only.extend(positional.drain(..));
            continue;
        }
        if item == "*" {
            keyword_mode = true;
            continue;
        }
        if let Some(name) = item.strip_prefix("**") {
            kwarg = Some(identifier(name));
            continue;
        }
        if let Some(name) = item.strip_prefix('*') {
            vararg = Some(identifier(name));
            keyword_mode = true;
            continue;
        }
        let name = identifier(item.split('=').next().unwrap_or(item));
        if keyword_mode {
            keyword_only.push(name);
        } else {
            positional.push(name);
        }
    }
    let mut args = positional_only;
    args.extend(positional);
    args.extend(keyword_only);
    args.retain(|arg| !arg.is_empty() && arg != "self" && arg != "cls");
    if let Some(arg) = vararg {
        if arg != "self" && arg != "cls" {
            args.push(arg);
        }
    }
    if let Some(arg) = kwarg {
        if arg != "self" && arg != "cls" {
            args.push(arg);
        }
    }
    args
}

fn identifier(text: &str) -> String {
    text.trim()
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_owned()
}
fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quote = None;
    let chars: Vec<char> = text.chars().collect();
    for (i, ch) in chars.iter().enumerate().skip(open) {
        if let Some(q) = quote {
            if *ch == q {
                quote = None;
            }
            continue;
        }
        if *ch == '\'' || *ch == '"' {
            quote = Some(*ch);
        } else if *ch == '(' {
            depth += 1;
        } else if *ch == ')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}
fn split_top_level(text: &str, separator: char) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    let mut quote = None;
    for (i, ch) in text.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if "([{<".contains(ch) {
            depth += 1;
        } else if ")]}>".contains(ch) {
            depth -= 1;
        } else if ch == separator && depth == 0 {
            result.push(&text[start..i]);
            start = i + ch.len_utf8();
        }
    }
    result.push(&text[start..]);
    result
}

fn section_text(doc: &str, heading: &str) -> Option<String> {
    let lines: Vec<&str> = doc.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != format!("{heading}:") {
            continue;
        }
        let indent = indentation(line);
        let mut body = Vec::new();
        for following in lines.iter().skip(i + 1) {
            if !following.trim().is_empty() && indentation(following) <= indent {
                break;
            }
            body.push(*following);
        }
        return Some(body.join("\n"));
    }
    None
}
fn argument_entry(line: &str, arg: &str) -> bool {
    let trimmed = line.trim();
    let Some((name, _)) = trimmed.split_once(':') else {
        return false;
    };
    name.trim().trim_start_matches('*') == arg
}
fn has_section_heading(doc: &str, section: &str) -> bool {
    doc.lines().any(|line| line.trim() == format!("{section}:"))
}
fn word_present(line: &str, word: &str) -> bool {
    Regex::new(&format!(r"\b{word}\b")).unwrap().is_match(line)
}
fn body_lines<'a>(
    lines: &'a [&'a str],
    def_line: usize,
    end: usize,
    indent: usize,
) -> Vec<&'a str> {
    let mut nested_indent: Option<usize> = None;
    lines
        .iter()
        .take(end)
        .skip(def_line)
        .filter_map(|line| {
            let level = indentation(line);
            if let Some(nested) = nested_indent {
                if level > nested {
                    return None;
                }
                nested_indent = None;
            }
            if level > indent && definition_re().is_match(line.trim_start()) {
                nested_indent = Some(level);
                return None;
            }
            (level > indent).then_some(*line)
        })
        .collect()
}
fn truncate_utf16(text: &str, limit: usize) -> String {
    String::from_utf16_lossy(&text.encode_utf16().take(limit).collect::<Vec<_>>())
}

fn edited_python_files(event: &Value) -> Vec<PathBuf> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("PostToolUse") {
        return Vec::new();
    }
    let Some(cwd) = event.get("cwd").and_then(Value::as_str) else {
        return Vec::new();
    };
    let Ok(root) = fs::canonicalize(cwd) else {
        return Vec::new();
    };
    let Some(tool) = event.get("tool_name").and_then(Value::as_str) else {
        return Vec::new();
    };
    let paths: Vec<String> = match tool {
        "Write" | "Edit" => event
            .pointer("/tool_input/file_path")
            .and_then(Value::as_str)
            .map(|p| vec![p.to_owned()])
            .unwrap_or_default(),
        "apply_patch" => {
            let input = event.get("tool_input");
            let patch = input.and_then(Value::as_str).or_else(|| {
                ["command", "patch", "input"].iter().find_map(|key| {
                    input
                        .and_then(|v| v.get(*key))
                        .filter(|v| !v.is_null())
                        .and_then(Value::as_str)
                })
            });
            patch
                .into_iter()
                .flat_map(str::lines)
                .filter_map(|line| {
                    let rest = line.strip_prefix("*** ")?;
                    ["Add File: ", "Update File: ", "Move to: "]
                        .iter()
                        .find_map(|prefix| rest.strip_prefix(prefix))
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .map(str::to_owned)
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter_map(|path| {
            let lower = path.to_ascii_lowercase();
            if !(lower.ends_with(".py") || lower.ends_with(".pyi")) {
                return None;
            }
            let candidate = Path::new(&path);
            let joined = if candidate.is_absolute() {
                candidate.to_owned()
            } else {
                root.join(candidate)
            };
            let real = fs::canonicalize(joined).ok()?;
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
