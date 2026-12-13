//! Declarative human-in-the-loop reproduction prompts.
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Debug, Deserialize)]
pub struct Loop {
    pub steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Instruction { step: String },
    Capture { capture: Capture },
}

#[derive(Debug, Deserialize)]
pub struct Capture {
    pub key: String,
    pub question: String,
}

pub fn load(path: &Path) -> Result<Loop, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec: Loop = serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    validate(&spec)?;
    Ok(spec)
}

pub fn render_capture(key: &str, value: &str) -> String {
    format!("{key}={}", value.replace('\n', "\\n").replace('\r', "\\r"))
}

pub fn run(spec: &Loop) -> Result<BTreeMap<String, String>, String> {
    let stdin = io::stdin();
    let mut input = String::new();
    let mut out = io::stdout().lock();
    let mut captured = BTreeMap::new();
    for item in &spec.steps {
        match item {
            Step::Instruction { step } => {
                writeln!(out, "\n>>> {step}\n    [Enter when done]").map_err(|e| e.to_string())?;
                input.clear();
                if stdin.read_line(&mut input).map_err(|e| e.to_string())? == 0 {
                    return Err("input ended while waiting for confirmation".into());
                }
            }
            Step::Capture { capture } => {
                writeln!(out, "\n>>> {}\n    > ", capture.question).map_err(|e| e.to_string())?;
                out.flush().map_err(|e| e.to_string())?;
                input.clear();
                if stdin.read_line(&mut input).map_err(|e| e.to_string())? == 0 {
                    return Err(format!("input ended while capturing {}", capture.key));
                }
                captured.insert(
                    capture.key.clone(),
                    input.trim_end_matches(['\r', '\n']).to_owned(),
                );
            }
        }
    }
    writeln!(out, "\n--- Captured ---").map_err(|e| e.to_string())?;
    for (key, value) in &captured {
        writeln!(out, "{}", render_capture(key, value)).map_err(|e| e.to_string())?;
    }
    Ok(captured)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_steps_and_captures_and_escapes_newlines_for_output() {
        let spec: Loop = serde_yaml::from_str("steps:\n  - step: Sign in\n  - capture:\n      key: ERROR\n      question: What failed?\n").unwrap();
        assert_eq!(spec.steps.len(), 2);
        assert_eq!(
            render_capture("ERROR", "first\nsecond"),
            "ERROR=first\\nsecond"
        );
    }
    #[test]
    fn rejects_invalid_keys() {
        let spec: Loop =
            serde_yaml::from_str("steps:\n  - capture:\n      key: 'BAD=KEY'\n      question: q\n")
                .unwrap();
        let result = validate(&spec);
        assert!(result.is_err());
    }
}

pub fn validate(spec: &Loop) -> Result<(), String> {
    if spec.steps.is_empty() {
        return Err("loop must contain at least one step".into());
    }
    for step in &spec.steps {
        if let Step::Capture { capture } = step {
            if capture.key.trim().is_empty()
                || !capture.key.chars().enumerate().all(|(i, c)| {
                    if i == 0 {
                        c == '_' || c.is_ascii_alphabetic()
                    } else {
                        c == '_' || c.is_ascii_alphanumeric()
                    }
                })
            {
                return Err("invalid capture key".into());
            }
        }
    }
    Ok(())
}
