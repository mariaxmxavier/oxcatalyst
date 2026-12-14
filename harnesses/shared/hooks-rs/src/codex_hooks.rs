//! Deploys the committed `codex.hooks.json` template into the user's Codex `hooks.json`.
//!
//! Oxcatalyst's own hooks (`oxcatalyst-hook`) are replaced by the template's entries, so the old
//! `cmd /c if defined` form disappears. Herdr's entry and unrelated hooks are kept. RTK's Codex
//! hook is deduplicated to one entry in Oxide's form: `rtk init -g --codex` writes a plain
//! `rtk hook codex` entry next to Oxide's `${OXIDE_RTK_PATH:-rtk}` one.

use serde_json::{Map, Value, json};
use std::{fs, io, path::Path};

use crate::herdr::is_rtk;

/// Identifies a hook that Oxcatalyst's template owns.
const MANAGED: &str = "oxcatalyst-hook";

/// The POSIX command of Oxide's RTK Codex hook.
const RTK_COMMAND: &str = "\"${OXIDE_RTK_PATH:-rtk}\" hook codex";

/// The PowerShell command of Oxide's RTK Codex hook, run by Codex on Windows.
const RTK_COMMAND_WINDOWS: &str =
    "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex";

/// Merges `template` into the Codex `hooks.json` at `hooks`, creating it when absent. A dry run
/// only reports what would change.
pub fn deploy(template: &Path, hooks: &Path, dry_run: bool) -> io::Result<Vec<String>> {
    let template_doc = parse(&fs::read_to_string(template)?, template)?;
    let before = match fs::read_to_string(hooks) {
        Ok(text) => Some(parse(&text, hooks)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let merged = merge(before.clone().unwrap_or_else(|| json!({})), &template_doc);
    let name = hooks.display();
    if before.as_ref() == Some(&merged) {
        return Ok(vec![format!("hooks    {name} current")]);
    }
    if dry_run {
        return Ok(vec![format!("hooks    {name} would be updated")]);
    }
    let mut rendered = serde_json::to_string_pretty(&merged).map_err(io::Error::other)?;
    rendered.push('\n');
    fs::write(hooks, rendered)?;
    Ok(vec![format!("hooks    {name} updated")])
}

fn parse(text: &str, path: &Path) -> io::Result<Value> {
    serde_json::from_str(text).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is not valid JSON: {error}", path.display()),
        )
    })
}

fn merge(mut doc: Value, template: &Value) -> Value {
    if !doc.is_object() {
        doc = json!({});
    }
    let root = doc.as_object_mut().expect("object");
    if let Some(description) = template.get("description") {
        root.insert("description".into(), description.clone());
    }
    if !root.get("hooks").is_some_and(Value::is_object) {
        root.insert("hooks".into(), json!({}));
    }
    let events = root
        .get_mut("hooks")
        .and_then(Value::as_object_mut)
        .expect("hooks is an object");
    drop_managed(events);
    dedupe_rtk(events);
    for (event, groups) in template
        .get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let mut combined: Vec<Value> = groups.as_array().cloned().unwrap_or_default();
        if let Some(kept) = events.get(event).and_then(Value::as_array) {
            combined.extend(kept.iter().cloned());
        }
        events.insert(event.clone(), Value::Array(combined));
    }
    doc
}

fn command_text(hook: &Value) -> impl Iterator<Item = &str> {
    ["command", "commandWindows"]
        .into_iter()
        .filter_map(|key| hook.get(key).and_then(Value::as_str))
}

/// Applies `keep` to every hook object, dropping the ones it rejects, then drops emptied groups
/// and events.
fn retain_hooks(events: &mut Map<String, Value>, mut keep: impl FnMut(&mut Value) -> bool) {
    for groups in events.values_mut() {
        let Some(groups) = groups.as_array_mut() else {
            continue;
        };
        for group in groups.iter_mut() {
            if let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                hooks.retain_mut(&mut keep);
            }
        }
        groups.retain(|group| {
            group
                .get("hooks")
                .and_then(Value::as_array)
                .is_none_or(|hooks| !hooks.is_empty())
        });
    }
    events.retain(|_, groups| groups.as_array().is_none_or(|groups| !groups.is_empty()));
}

fn drop_managed(events: &mut Map<String, Value>) {
    retain_hooks(events, |hook| {
        !command_text(hook).any(|command| command.contains(MANAGED))
    });
}

/// Keeps one RTK hook, preferring one already in Oxide's form, and rewrites it to that form.
fn dedupe_rtk(events: &mut Map<String, Value>) {
    let is_rtk_hook = |hook: &Value| command_text(hook).any(is_rtk);
    let mut candidates = Vec::new();
    for groups in events.values() {
        for group in groups.as_array().into_iter().flatten() {
            for hook in group
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if is_rtk_hook(hook) {
                    candidates
                        .push(hook.get("command").and_then(Value::as_str) == Some(RTK_COMMAND));
                }
            }
        }
    }
    let Some(keep) = candidates
        .iter()
        .position(|oxide| *oxide)
        .or_else(|| (!candidates.is_empty()).then_some(0))
    else {
        return;
    };
    let mut index = 0;
    retain_hooks(events, |hook| {
        if !is_rtk_hook(hook) {
            return true;
        }
        let this = index;
        index += 1;
        if this != keep {
            return false;
        }
        if let Some(object) = hook.as_object_mut() {
            object.insert("command".into(), Value::from(RTK_COMMAND));
            object.insert("commandWindows".into(), Value::from(RTK_COMMAND_WINDOWS));
        }
        true
    });
}
