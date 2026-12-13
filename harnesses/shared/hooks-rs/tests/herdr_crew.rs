use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const UPSTREAM_MODELS: &str = r#"# Models and effort per role

Some prose before the table.

| Tier | Claude Code (`--model`) | Codex (`model`) | pi | agy (`--model`) |
| --- | --- | --- | --- | --- |
| frontier | `fable` | `gpt-6.2-astra` | your provider's model | `gemini-4-argon` |
| strong | `opus` | `gpt-6.2-astra` | your provider's model | `gemini-4-neon` |
| standard | `sonnet` | `gpt-6.2-sol` | your provider's model | `gemini-4-hydrogen` |
| light | `haiku` | `gpt-6-luna` | your provider's model | `gemini-3.8-flash` |
"#;

const UPSTREAM_SCHEMA: &str = r#"
//! The JSON Schema of `status.json`.
pub fn generate() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "version": { "description": "Format version. Always 1 today.", "const": 1 },
    })
}
"#;

const ROLES: &str = r#"
profile = "balanced"

[[roles]]
name = "lead"
kind = "lead"
"#;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-herdr-crew-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A temp repo root holding the committed upstream snapshot, as a checkout would.
fn seed_root(name: &str) -> PathBuf {
    let root = temp_dir(name);
    let snapshot_dir = root.join("harnesses/shared/herdr-crew");
    fs::create_dir_all(&snapshot_dir).unwrap();
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../herdr-crew/upstream.toml");
    fs::copy(committed, snapshot_dir.join("upstream.toml")).unwrap();
    root
}

/// A local stand-in for a herdr-crew research clone.
fn fake_clone(name: &str, models: &str, schema: &str) -> PathBuf {
    let clone = temp_dir(name);
    fs::create_dir_all(clone.join("docs")).unwrap();
    fs::create_dir_all(clone.join("src/board")).unwrap();
    fs::write(clone.join("docs/models.md"), models).unwrap();
    fs::write(clone.join("src/board/schema.rs"), schema).unwrap();
    clone
}

fn snapshot_path(root: &Path) -> PathBuf {
    root.join("harnesses/shared/herdr-crew/upstream.toml")
}

fn run_oxcatalyst(root: &Path, args: &[&str], envs: &[(&str, OsString)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oxcatalyst"));
    command.args(args).env("OXCATALYST_ROOT", root);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("oxcatalyst runs")
}

fn track_at(root: &Path, clone: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oxcatalyst"));
    command
        .args(["crew", "track", "--clone"])
        .arg(clone)
        .env("OXCATALYST_ROOT", root);
    command.output().expect("oxcatalyst runs")
}

fn crew_flags(root: &Path, config: &Path, role: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxcatalyst"))
        .args(["crew", "flags", role, "--agent", "claude", "--config"])
        .arg(config)
        .env("OXCATALYST_ROOT", root)
        .output()
        .expect("oxcatalyst runs")
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn track_reports_in_sync_and_keeps_snapshot_when_upstream_matches() {
    let root = seed_root("in-sync");
    let before = fs::read_to_string(snapshot_path(&root)).unwrap();
    let clone = fake_clone("in-sync-clone", UPSTREAM_MODELS, UPSTREAM_SCHEMA);

    let output = track_at(&root, &clone);

    assert_success(&output);
    assert_eq!(stdout_text(&output).trim_end(), "in sync");
    assert_eq!(fs::read_to_string(snapshot_path(&root)).unwrap(), before);
}

#[test]
fn track_refreshes_the_tier_table_that_crew_flags_resolve_from() {
    let root = seed_root("tier-change");
    let changed = UPSTREAM_MODELS.replace("| strong | `opus` |", "| strong | `opus-6` |");
    let clone = fake_clone("tier-change-clone", &changed, UPSTREAM_SCHEMA);

    let output = track_at(&root, &clone);

    assert_success(&output);
    let text = stdout_text(&output);
    assert!(text.contains("strong"), "{text}");
    assert!(text.contains("opus-6"), "{text}");
    assert!(!text.contains("warning"), "{text}");
    assert!(
        fs::read_to_string(snapshot_path(&root))
            .unwrap()
            .contains("opus-6")
    );

    let config = root.join("crew.toml");
    fs::write(&config, ROLES).unwrap();
    let flags = crew_flags(&root, &config, "lead");
    assert_success(&flags);
    assert_eq!(
        stdout_text(&flags).trim_end(),
        "--model opus-6 --effort high"
    );
}

#[test]
fn track_flags_a_status_schema_version_change_without_failing() {
    let root = seed_root("schema-change");
    let changed = UPSTREAM_SCHEMA.replace("\"const\": 1", "\"const\": 2");
    let clone = fake_clone("schema-change-clone", UPSTREAM_MODELS, &changed);

    let output = track_at(&root, &clone);

    assert_success(&output);
    let text = stdout_text(&output);
    assert!(text.starts_with("warning:"), "{text}");
    assert!(text.contains("1 -> 2"), "{text}");
    assert!(
        fs::read_to_string(snapshot_path(&root))
            .unwrap()
            .contains("status_schema_version = 2")
    );
}

#[test]
fn track_fails_and_keeps_snapshot_when_the_tier_table_is_missing() {
    let root = seed_root("no-table");
    let before = fs::read_to_string(snapshot_path(&root)).unwrap();
    let clone = fake_clone(
        "no-table-clone",
        "# Models\n\nNo table here.\n",
        UPSTREAM_SCHEMA,
    );

    let output = track_at(&root, &clone);

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("tier table"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(snapshot_path(&root)).unwrap(), before);
}

#[test]
fn clone_dir_defaults_to_the_research_folder_under_the_user_home() {
    let root = seed_root("clone-default");
    let home = temp_dir("clone-default-home");
    let output = run_oxcatalyst(
        &root,
        &["crew", "clone-dir"],
        &[
            ("USERPROFILE", home.clone().into()),
            ("OXCATALYST_HERDR_CREW_CLONE", OsString::new()),
        ],
    );

    assert_success(&output);
    let printed = PathBuf::from(stdout_text(&output).trim_end());
    assert_eq!(
        printed,
        home.join(".oxcatalyst").join("research").join("herdr-crew")
    );
}

#[test]
fn clone_dir_honours_the_configured_location() {
    let root = seed_root("clone-override");
    let custom = temp_dir("clone-custom").join("herdr-crew-src");
    let output = run_oxcatalyst(
        &root,
        &["crew", "clone-dir"],
        &[("OXCATALYST_HERDR_CREW_CLONE", custom.clone().into())],
    );

    assert_success(&output);
    assert_eq!(PathBuf::from(stdout_text(&output).trim_end()), custom);
}

#[test]
fn clone_dir_refuses_a_location_that_is_on_path() {
    let root = seed_root("clone-on-path");
    let custom = temp_dir("clone-path").join("herdr-crew-src");
    let on_path = custom.join("target").join("release");
    let path = std::env::join_paths([on_path]).unwrap();
    let output = run_oxcatalyst(
        &root,
        &["crew", "clone-dir"],
        &[
            ("OXCATALYST_HERDR_CREW_CLONE", custom.into()),
            ("PATH", path),
        ],
    );

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("PATH"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
