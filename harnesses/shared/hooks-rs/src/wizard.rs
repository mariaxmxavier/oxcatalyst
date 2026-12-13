//! Declarative manual setup wizard with durable dotenv and optional GitHub writes.
use rpassword::prompt_password;
use serde::Deserialize;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Debug, Deserialize)]
pub struct Wizard {
    pub title: String,
    #[serde(default = "default_env")]
    pub env_file: PathBuf,
    pub stages: Vec<Stage>,
}
#[derive(Debug, Deserialize)]
pub struct Stage {
    pub title: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub instructions: Vec<String>,
    #[serde(default)]
    pub confirmation: Option<String>,
    #[serde(default)]
    pub captures: Vec<Capture>,
}
#[derive(Debug, Deserialize)]
pub struct Capture {
    pub key: String,
    pub prompt: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub write_env: bool,
    #[serde(default)]
    pub github_secret: bool,
    #[serde(default)]
    pub github_variable: bool,
}
fn default_env() -> PathBuf {
    PathBuf::from(".env")
}

pub fn load(path: &Path) -> Result<Wizard, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let wizard: Wizard =
        serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    validate(&wizard)?;
    Ok(wizard)
}
fn validate(w: &Wizard) -> Result<(), String> {
    if w.title.trim().is_empty() || w.stages.is_empty() {
        return Err("wizard requires a title and at least one stage".into());
    }
    for s in &w.stages {
        if s.title.trim().is_empty() {
            return Err("stage titles must be nonempty".into());
        }
        for c in &s.captures {
            if !valid_key(&c.key) {
                return Err(format!("invalid capture key {:?}", c.key));
            }
            if c.github_secret && c.github_variable {
                return Err(format!(
                    "{} cannot be both a GitHub secret and variable",
                    c.key
                ));
            }
        }
    }
    Ok(())
}
fn valid_key(k: &str) -> bool {
    let mut chars = k.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

pub fn upsert_env(path: &Path, key: &str, value: &str) -> io::Result<()> {
    let original = fs::read_to_string(path).unwrap_or_default();
    let escaped = value.replace('\'', "'\\''");
    let mut lines: Vec<String> = original
        .lines()
        .filter(|line| line.split_once('=').is_none_or(|(k, _)| k != key))
        .map(str::to_owned)
        .collect();
    lines.push(format!("{key}='{escaped}'"));
    let mut content = lines.join("\n");
    content.push('\n');
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => file.write_all(content.as_bytes()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut create = fs::OpenOptions::new();
            create.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                create.mode(0o600);
            }
            match create.open(path) {
                Ok(mut file) => file.write_all(content.as_bytes()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    fs::write(path, content)
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

pub fn run(w: &Wizard) -> Result<(), String> {
    let stdin = io::stdin();
    let mut line = String::new();
    let mut out = io::stdout().lock();
    let mut env_written = Vec::new();
    let mut gh_written = Vec::new();
    let mut skipped = Vec::new();
    writeln!(out, "\n  {}\n  {} stages\n\n  You drive the browser. Captured values can be saved to {} and GitHub.", w.title, w.stages.len(), w.env_file.display()).map_err(err)?;
    pause(&stdin, &mut out, &mut line)?;
    for (index, stage) in w.stages.iter().enumerate() {
        writeln!(
            out,
            "\n▸ Stage {}/{} · {}",
            index + 1,
            w.stages.len(),
            stage.title
        )
        .map_err(err)?;
        if let Some(url) = &stage.url {
            writeln!(out, "↗ {url}").map_err(err)?;
            open_url(url);
        }
        for text in &stage.instructions {
            writeln!(out, "  • {text}").map_err(err)?;
        }
        if let Some(question) = &stage.confirmation {
            if !confirm(&stdin, &mut out, &mut line, question)? {
                return Err(format!("stopped before stage: {}", stage.title));
            }
        }
        for capture in &stage.captures {
            let previous = read_env(&w.env_file, &capture.key).unwrap_or_default();
            let hint = if previous.is_empty() {
                String::new()
            } else {
                " [Enter keeps current]".into()
            };
            let value = if capture.secret {
                prompt_password(format!("  {}{}: ", capture.prompt, hint)).map_err(err)?
            } else {
                write!(out, "  {}{}: ", capture.prompt, hint).map_err(err)?;
                out.flush().map_err(err)?;
                line.clear();
                if stdin.read_line(&mut line).map_err(err)? == 0 {
                    return Err("input ended while capturing a value".into());
                }
                line.trim_end_matches(['\r', '\n']).to_owned()
            };
            let value = if value.is_empty() && !previous.is_empty() {
                previous
            } else {
                value
            };
            if capture.write_env {
                upsert_env(&w.env_file, &capture.key, &value).map_err(err)?;
                env_written.push(capture.key.clone());
            }
            if capture.github_secret || capture.github_variable {
                if gh_set(&capture.key, &value, capture.github_secret) {
                    gh_written.push(capture.key.clone());
                } else {
                    skipped.push(capture.key.clone());
                }
            }
        }
        if index + 1 < w.stages.len() {
            pause(&stdin, &mut out, &mut line)?;
        }
    }
    writeln!(out, "\n✓ Setup complete").map_err(err)?;
    if !env_written.is_empty() {
        writeln!(
            out,
            "  wrote {} value(s) to {}: {}",
            env_written.len(),
            w.env_file.display(),
            env_written.join(", ")
        )
        .map_err(err)?;
    }
    if !gh_written.is_empty() {
        writeln!(out, "  set GitHub value(s): {}", gh_written.join(", ")).map_err(err)?;
    }
    for key in skipped {
        writeln!(
            out,
            "  skipped GitHub value {key}; set it manually with gh secret/variable set"
        )
        .map_err(err)?;
    }
    Ok(())
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn pause(stdin: &io::Stdin, out: &mut impl Write, line: &mut String) -> Result<(), String> {
    write!(out, "  [Enter to continue] ").map_err(err)?;
    out.flush().map_err(err)?;
    line.clear();
    if stdin.read_line(line).map_err(err)? == 0 {
        return Err("input ended while waiting for confirmation".into());
    }
    Ok(())
}
fn confirm(
    stdin: &io::Stdin,
    out: &mut impl Write,
    line: &mut String,
    question: &str,
) -> Result<bool, String> {
    write!(out, "  ? {question} [y/N] ").map_err(err)?;
    out.flush().map_err(err)?;
    line.clear();
    if stdin.read_line(line).map_err(err)? == 0 {
        return Err("input ended while waiting for confirmation".into());
    }
    Ok(line.trim().starts_with(['y', 'Y']))
}
fn open_url(url: &str) {
    #[cfg(windows)]
    let candidates = [("explorer.exe", url)];
    #[cfg(target_os = "macos")]
    let candidates = [("open", url)];
    #[cfg(all(unix, not(target_os = "macos")))]
    let candidates = [("wslview", url), ("explorer.exe", url), ("xdg-open", url)];
    #[cfg(not(any(windows, unix)))]
    let candidates: [(&str, &str); 0] = [];
    if candidates.iter().any(|(program, arg)| {
        Command::new(program)
            .arg(arg)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }) {
        return;
    }
    eprintln!("could not open a browser; visit {url}");
}
fn gh_set(key: &str, value: &str, secret: bool) -> bool {
    if !Command::new("gh")
        .args(["auth", "status"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        return false;
    }
    let args = if secret {
        vec!["secret", "set", key]
    } else {
        vec!["variable", "set", key, "--body", value]
    };
    let mut cmd = Command::new("gh");
    cmd.args(args);
    if secret {
        cmd.stdin(Stdio::piped());
    }
    match cmd.spawn() {
        Ok(mut child) => {
            if secret {
                if let Some(mut stdin) = child.stdin.take() {
                    if stdin.write_all(value.as_bytes()).is_err() {
                        return false;
                    }
                }
            }
            child.wait().is_ok_and(|s| s.success())
        }
        Err(_) => false,
    }
}
fn read_env(path: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let value = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(k, _)| *k == key)
        .map(|(_, v)| v)
        .last()?;
    if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        Some(inner.replace("'\\''", "'"))
    } else if let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        if inner.contains(['\\', '$', '"']) {
            None
        } else {
            Some(inner.to_owned())
        }
    } else {
        Some(value.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dotenv_upsert_quotes_and_replaces_existing_key() {
        let path = std::env::temp_dir().join(format!("wizard-env-{}.env", std::process::id()));
        fs::write(&path, "KEEP=yes\nTOKEN=old\n").unwrap();
        upsert_env(&path, "TOKEN", "a'b").unwrap();
        let contents = fs::read_to_string(&path).unwrap();
        assert_eq!(contents, "KEEP=yes\nTOKEN='a'\\''b'\n");
        assert_eq!(read_env(&path, "TOKEN").as_deref(), Some("a'b"));
        let _ = fs::remove_file(path);
    }
    #[test]
    fn validates_stage_data_and_names() {
        let w: Wizard = serde_yaml::from_str("title: Example\nstages:\n  - title: Keys\n    captures:\n      - key: GOOD_NAME\n        prompt: Enter\n").unwrap();
        assert!(validate(&w).is_ok());
        assert!(!valid_key("BAD=NAME"));
    }
    #[test]
    fn unsafe_double_quoted_env_value_is_not_reused() {
        let path =
            std::env::temp_dir().join(format!("wizard-env-double-{}.env", std::process::id()));
        fs::write(&path, "TOKEN=\"$VALUE\"\n").unwrap();
        assert_eq!(read_env(&path, "TOKEN"), None);
        let _ = fs::remove_file(path);
    }
}
