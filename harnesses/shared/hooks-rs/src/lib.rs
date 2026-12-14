//! Rust implementations of the shared pre-tool-use guard hooks.
pub mod codex_hooks;
pub mod codex_notification;
pub mod codex_statusline;
pub mod compact_restore;
pub mod compact_snapshot;
pub mod crew;
pub mod desktop_notification;
pub mod frontmatter;
pub mod harness_session_start;
pub mod herdr;
pub mod herdr_crew;
pub mod hitl_loop;
pub mod installer;
pub mod link_skills;
pub mod list_skills;
pub mod okf_docs;
pub mod oxide_claude;
pub mod oxide_codex;
pub mod oxide_doctor;
pub mod oxide_guidance;
pub mod prefer_oxide;
pub mod python_docstrings;
pub mod python_format;
pub mod shell_usage;
pub mod wizard;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub fn check(id: &str, event: &Value, cwd: &Path) -> Option<Value> {
    let command = event.pointer("/tool_input/command")?.as_str()?;
    if event.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    match id {
        "uv-preference" => check_uv(command, cwd),
        "npm-script-preference" => check_npm(command, cwd),
        "no-poll-loops" if is_polling(command) => Some(deny(
            "Sleep loops are denied. Run the command in the foreground if it fits the tool timeout; otherwise run it in the background once and wait for its completion notice.",
            "no-poll-loops: sleep loop denied",
        )),
        _ => None,
    }
}

fn deny(reason: &str, message: &str) -> Value {
    json!({"deny": reason, "message": message})
}
fn find_up(start: &Path, file: &str) -> Option<PathBuf> {
    let mut dir = start;
    loop {
        if dir.join(file).exists() {
            return Some(dir.to_owned());
        }
        let parent = dir.parent()?;
        if parent == dir {
            return None;
        }
        dir = parent;
    }
}
fn check_uv(command: &str, cwd: &Path) -> Option<Value> {
    let pip =
        Regex::new(r"(?i)(^|[;&|\s(])(pip3?|python3?\s+-m\s+pip)\s+(install|uninstall)(\s|$)")
            .unwrap();
    let uv = Regex::new(r"(?i)(^|[;&|\s(])uv\s+pip\s").unwrap();
    if command.contains("uv-skip")
        || !pip.is_match(command)
        || uv.is_match(command)
        || find_up(cwd, "uv.lock").is_none()
    {
        return None;
    }
    Some(deny(
        "This project is managed by uv (uv.lock found), and pip would change the environment without updating the lockfile. Use `uv add <package>` / `uv remove <package>` for dependencies, `uv sync` to install, and `uv run <command>` to execute. If uv cannot cover the case, append `# uv-skip` to the command and run it again.",
        "uv preference: use uv instead of pip in this project",
    ))
}

fn runner_targets(command: &str) -> Vec<String> {
    let clean: String = command
        .chars()
        .map(|c| if ";|&()`\"'".contains(c) { ' ' } else { c })
        .collect();
    let tokens: Vec<&str> = clean.split_whitespace().collect();
    let mut targets = BTreeSet::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        let start = if ["npx", "pnpx", "bunx"].contains(&t) {
            Some(i)
        } else if (t == "bun" && tokens.get(i + 1) == Some(&"x"))
            || (["pnpm", "yarn"].contains(&t)
                && tokens
                    .get(i + 1)
                    .is_some_and(|x| ["dlx", "exec"].contains(x)))
            || (t == "npm" && tokens.get(i + 1) == Some(&"exec"))
        {
            Some(i + 1)
        } else {
            None
        };
        if let Some(s) = start {
            let mut j = s + 1;
            while j < tokens.len() {
                let tok = tokens[j];
                if tok == "--" {
                    j += 1;
                    continue;
                }
                if let Some(pkg) = tok.strip_prefix("--package=") {
                    targets.insert(bin_name(pkg));
                    break;
                }
                if tok == "-p" || tok == "--package" {
                    if let Some(pkg) = tokens.get(j + 1) {
                        targets.insert(bin_name(pkg));
                    }
                    break;
                }
                if tok.starts_with('-') {
                    j += 1;
                    continue;
                }
                targets.insert(bin_name(tok));
                break;
            }
            i = j;
        }
        i += 1;
    }
    targets.into_iter().filter(|s| !s.is_empty()).collect()
}
fn bin_name(spec: &str) -> String {
    let base = if spec.starts_with('@') {
        let at = spec.rfind('@').unwrap_or(0);
        if at > 0 { &spec[..at] } else { spec }
    } else {
        spec.split('@').next().unwrap_or(spec)
    };
    base.rsplit('/').next().unwrap_or(base).to_owned()
}
fn check_npm(command: &str, cwd: &Path) -> Option<Value> {
    let runners = Regex::new(
        r"(?i)(^|[;&|\s(])(npx|pnpx|bunx|bun\s+x|(pnpm|yarn)\s+(dlx|exec)|npm\s+exec)(\s|$)",
    )
    .unwrap();
    if command.contains("npm-script-skip") || !runners.is_match(command) {
        return None;
    }
    let targets = runner_targets(command);
    if targets.is_empty() {
        return None;
    }
    let pkg = find_up(cwd, "package.json")?;
    let value: Value = serde_json::from_slice(&fs::read(pkg.join("package.json")).ok()?).ok()?;
    let scripts = value.get("scripts")?.as_object()?;
    let manager = if pkg.join("bun.lock").exists() || pkg.join("bun.lockb").exists() {
        "bun run"
    } else if pkg.join("pnpm-lock.yaml").exists() {
        "pnpm run"
    } else if pkg.join("yarn.lock").exists() {
        "yarn run"
    } else {
        "npm run"
    };
    let matches: Vec<String> = scripts
        .iter()
        .filter_map(|(name, body)| {
            let body = body.as_str().unwrap_or("");
            let words: Vec<&str> = Regex::new(r"[^A-Za-z0-9@/_.-]+")
                .unwrap()
                .split(body)
                .filter(|s| !s.is_empty())
                .collect();
            if targets
                .iter()
                .any(|t| name == t || words.contains(&t.as_str()))
            {
                Some(format!(
                    "  {manager} {name}  ({})",
                    body.chars().take(80).collect::<String>()
                ))
            } else {
                None
            }
        })
        .collect();
    if matches.is_empty() {
        return None;
    }
    Some(deny(
        &format!(
            "A package-runner invocation ({}) was detected, but this project's package.json defines an equivalent script. Prefer the script so the version and options match the project configuration:\n{}\nFor extra arguments use `{manager} <script> -- <args>`. Only when no script can do it, append `# npm-script-skip` to the command and run it again.",
            targets.join(" "),
            matches.join("\n")
        ),
        "npm script preference: a package.json script covers this package runner",
    ))
}

/// Detect the same Bash and PowerShell polling forms recognized by the hook implementation.
pub fn is_polling(src: &str) -> bool {
    if src.len() > 64 * 1024 {
        return false;
    }
    if powershell_polling(src) {
        return true;
    }
    let commands = tokenize_shell(src);
    let assignment = Regex::new(r"^\w+=").unwrap();
    let mut pending = 0usize;
    let mut depth = 0usize;
    for words in commands {
        let mut i = 0;
        while i < words.len() {
            let word = words[i].rsplit('/').next().unwrap_or(&words[i]);
            if word == "do" {
                if pending > 0 {
                    pending -= 1;
                    depth += 1;
                }
            } else if word == "done" {
                depth = depth.saturating_sub(1);
                break;
            } else if ["while", "until", "for"].contains(&word) {
                pending += 1;
                break;
            } else if word == "timeout" || word == "nice" {
                while words.get(i + 1).is_some_and(|w| w.starts_with('-')) {
                    i += 1;
                }
                if word == "timeout" || words.get(i) == Some(&"-n".to_owned()) {
                    i += 1;
                }
            } else if ![
                "then", "else", "elif", "if", "{", "!", "time", "exec", "command",
            ]
            .contains(&word)
                && !assignment.is_match(word)
            {
                if word == "sleep" && depth > 0 {
                    return true;
                }
                if word == "watch" && watch_has_interval(&words[i + 1..]) {
                    return true;
                }
                break;
            }
            i += 1;
        }
    }
    false
}

fn watch_has_interval(args: &[String]) -> bool {
    let short_n = Regex::new(r"^-[A-Za-z]*n").unwrap();
    for arg in args {
        if !arg.starts_with('-') || arg == "--" {
            return false;
        }
        if arg == "--interval" || arg.starts_with("--interval=") || short_n.is_match(arg) {
            return true;
        }
    }
    false
}

fn tokenize_shell(src: &str) -> Vec<Vec<String>> {
    let source = mask_heredocs(src);
    let mut commands = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = source.char_indices().peekable();
    let heredoc_marker =
        Regex::new(r#"^(-?)[ \t]*(?:'([^']+)'|"([^"]+)"|([^\s;&|()<>'"]+))"#).unwrap();
    let end_word = |word: &mut String, words: &mut Vec<String>| {
        if !word.is_empty() {
            words.push(std::mem::take(word));
        }
    };
    let end_command =
        |word: &mut String, words: &mut Vec<String>, commands: &mut Vec<Vec<String>>| {
            end_word(word, words);
            if !words.is_empty() {
                commands.push(std::mem::take(words));
            }
        };
    while let Some((idx, c)) = chars.next() {
        if c == '\'' || c == '"' {
            while let Some((_, x)) = chars.next() {
                if c == '"' && x == '\\' {
                    chars.next();
                    continue;
                }
                if x == c {
                    break;
                }
            }
            word.push('\0');
        } else if c == '\\' {
            if let Some((_, x)) = chars.next()
                && x != '\n'
            {
                word.push('\0');
            }
        } else if c == '#' && word.is_empty() {
            while let Some((_, x)) = chars.next() {
                if x == '\n' {
                    chars.next();
                    break;
                }
            }
            end_command(&mut word, &mut words, &mut commands);
        } else if c == '<' && source[idx..].starts_with("<<") && !source[idx..].starts_with("<<<") {
            let tail = &source[idx + 2..];
            if let Some(m) = heredoc_marker.captures(tail) {
                for _ in 0..=m[0].len() {
                    chars.next();
                }
            } else {
                chars.next();
            }
        } else if c == '\n' || ";&|()`.".contains(c) {
            end_command(&mut word, &mut words, &mut commands);
        } else if c == ' ' || c == '\t' || c == '\r' {
            end_word(&mut word, &mut words);
        } else {
            word.push(c);
        }
    }
    end_command(&mut word, &mut words, &mut commands);
    commands
}

fn mask_heredocs(src: &str) -> String {
    let marker = Regex::new(r#"<<(-?)[ \t]*(?:'([^']+)'|"([^"]+)"|([^\s;&|()<>'"]+))"#).unwrap();
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    let mut out = String::with_capacity(src.len());
    let mut terms: Vec<String> = Vec::new();
    let mut body = false;
    for line in lines {
        let bare = line.trim();
        if body {
            out.push_str(
                &line
                    .chars()
                    .map(|c| if c == '\n' || c == '\r' { c } else { ' ' })
                    .collect::<String>(),
            );
            if let Some(pos) = terms.iter().position(|t| bare == t) {
                terms.remove(pos);
            }
            if terms.is_empty() {
                body = false;
            }
            continue;
        }
        out.push_str(line);
        for cap in marker.captures_iter(line) {
            terms.push(
                cap.get(2)
                    .or_else(|| cap.get(3))
                    .or_else(|| cap.get(4))
                    .unwrap()
                    .as_str()
                    .to_owned(),
            );
        }
        if !terms.is_empty() && line.ends_with('\n') {
            body = true;
        }
    }
    out
}

fn powershell_polling(src: &str) -> bool {
    let masked = Regex::new(r#"(?s)'(?:''|[^'])*'|"(?:`.|[^"])*"|#[^\r\n]*"#)
        .unwrap()
        .replace_all(src, |caps: &regex::Captures| " ".repeat(caps[0].len()))
        .into_owned();
    let loops = Regex::new(r"(?i)\b(?:while|for|foreach|do)\b").unwrap();
    let sleep_command = Regex::new(r"(?i)(?:^|[;\n|&{}])\s*(?:start-sleep|sleep)\b").unwrap();
    for m in loops.find_iter(&masked) {
        let bytes = masked.as_bytes();
        let mut i = m.end();
        let mut parens = 0i32;
        while i < bytes.len() {
            match bytes[i] as char {
                '(' => parens += 1,
                ')' => parens -= 1,
                '{' if parens == 0 => break,
                '}' if parens == 0 => break,
                _ => (),
            }
            i += 1;
        }
        if bytes.get(i) != Some(&b'{') {
            continue;
        }
        let start = i + 1;
        i += 1;
        let mut depth = 1i32;
        while i < bytes.len() && depth > 0 {
            match bytes[i] as char {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => (),
            }
            i += 1;
        }
        let end = if depth == 0 { i - 1 } else { bytes.len() };
        if sleep_command.is_match(&masked[start..end]) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_polling_shell_loops_but_ignores_quotes_comments() {
        assert!(is_polling("while true; do sleep 2; done"));
        assert!(is_polling(
            "while true; do timeout 5 nice -n 1 sleep 2; done"
        ));
        assert!(is_polling("for x in a b; do\n sleep 1\ndone"));
        assert!(is_polling("watch -n 1 status"));
        assert!(is_polling("watch --interval=2 status"));
        assert!(is_polling("while ($true) { Start-Sleep -Seconds 1 }"));
        assert!(is_polling("do { sleep 1 } while ($true)"));
        assert!(!is_polling("echo 'while true; do sleep 1; done'"));
        assert!(!is_polling(
            "cat <<'EOF'\nwhile true; do sleep 1; done\nEOF\necho ok"
        ));
        assert!(is_polling(
            "cat <<EOF\nexample text\nEOF\nwhile true; do sleep 1; done"
        ));
        assert!(!is_polling("# while true; do sleep 1; done\necho ok"));
        assert!(!is_polling("while true; do echo sleep; done"));
    }
    #[test]
    fn parses_package_runner_targets() {
        assert_eq!(runner_targets("npx prettier@3 --check ."), vec!["prettier"]);
        assert_eq!(runner_targets("pnpm dlx @scope/tool@2"), vec!["tool"]);
        assert_eq!(
            runner_targets("bun x -p prettier@3 prettier --check"),
            vec!["prettier"]
        );
    }
}
