use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-crew-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_crew(name: &str, toml: &str) -> PathBuf {
    let dir = temp_dir(name);
    let path = dir.join("crew.toml");
    fs::write(&path, toml).unwrap();
    path
}

fn crew_flags(config: &Path, role: &str, agent: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxcatalyst"))
        .args(["crew", "flags", role, "--agent", agent, "--config"])
        .arg(config)
        .output()
        .expect("oxcatalyst runs")
}

fn stdout_line(output: &Output) -> String {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .trim_end()
        .to_string()
}

const ROLES: &str = r#"
[[roles]]
name = "dev"
kind = "developer"

[[roles]]
name = "lead"
kind = "lead"

[[roles]]
name = "reviewer"
kind = "reviewer"

[[roles]]
name = "scout"
kind = "researcher"
"#;

#[test]
fn default_profile_gives_developers_haiku_medium_for_claude() {
    let config = write_crew("default-claude", ROLES);
    let output = crew_flags(&config, "dev", "claude");
    assert_eq!(stdout_line(&output), "--model haiku --effort medium");
}

#[test]
fn default_profile_gives_developers_luna_medium_for_codex() {
    let config = write_crew("default-codex", ROLES);
    let output = crew_flags(&config, "dev", "codex");
    assert_eq!(
        stdout_line(&output),
        "-c model=gpt-6-luna -c model_reasoning_effort=medium"
    );
}

#[test]
fn default_profile_lets_lead_inherit_with_no_flags() {
    let config = write_crew("default-lead", ROLES);
    assert_eq!(stdout_line(&crew_flags(&config, "lead", "claude")), "");
    assert_eq!(stdout_line(&crew_flags(&config, "lead", "codex")), "");
}

#[test]
fn default_profile_gives_reviewers_and_researchers_the_light_tier() {
    let config = write_crew("default-reviewer", ROLES);
    assert_eq!(
        stdout_line(&crew_flags(&config, "reviewer", "claude")),
        "--model haiku --effort medium"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "scout", "codex")),
        "-c model=gpt-6-luna -c model_reasoning_effort=medium"
    );
}

#[test]
fn balanced_profile_uses_herdr_crew_tiers_and_efforts() {
    let config = write_crew(
        "balanced",
        &format!("profile = \"balanced\"\n{ROLES}"),
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "dev", "claude")),
        "--model sonnet --effort high"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "lead", "claude")),
        "--model opus --effort high"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "reviewer", "codex")),
        "-c model=gpt-6.2-astra -c model_reasoning_effort=high"
    );
}

#[test]
fn quality_profile_lifts_reviewers_to_frontier() {
    let config = write_crew("quality", &format!("profile = \"quality\"\n{ROLES}"));
    assert_eq!(
        stdout_line(&crew_flags(&config, "reviewer", "claude")),
        "--model fable --effort high"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "dev", "codex")),
        "-c model=gpt-6.2-astra -c model_reasoning_effort=xhigh"
    );
}

#[test]
fn economy_profile_uses_light_research_tier() {
    let config = write_crew("economy", &format!("profile = \"economy\"\n{ROLES}"));
    assert_eq!(
        stdout_line(&crew_flags(&config, "scout", "claude")),
        "--model haiku --effort medium"
    );
}

#[test]
fn inherit_profile_passes_no_flags() {
    let config = write_crew("inherit", &format!("profile = \"inherit\"\n{ROLES}"));
    assert_eq!(stdout_line(&crew_flags(&config, "dev", "claude")), "");
    assert_eq!(stdout_line(&crew_flags(&config, "dev", "codex")), "");
}

#[test]
fn explicit_role_settings_override_the_profile_per_key() {
    let config = write_crew(
        "override-dev",
        r#"
[[roles]]
name = "dev"
kind = "developer"

[roles.claude]
model = "opus"
effort = "low"
fallback_model = "sonnet"

[roles.codex]
model = "gpt-6.2-sol"
"#,
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "dev", "claude")),
        "--model opus --effort low --fallback-model sonnet"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "dev", "codex")),
        "-c model=gpt-6.2-sol -c model_reasoning_effort=medium"
    );
}

#[test]
fn duty_is_guessed_from_role_name_when_kind_is_absent() {
    let config = write_crew(
        "guess",
        r#"
profile = "quality"

[[roles]]
name = "code-review"

[[roles]]
name = "deep-research"
"#,
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "code-review", "claude")),
        "--model fable --effort high"
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "deep-research", "claude")),
        "--model opus --effort high"
    );
}

#[test]
fn unknown_role_fails_with_a_clear_message() {
    let config = write_crew("unknown-role", ROLES);
    let output = crew_flags(&config, "ghost", "claude");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown role 'ghost'"));
}

#[test]
fn unknown_duty_or_profile_fails() {
    let bad_duty = write_crew(
        "bad-duty",
        "[[roles]]\nname = \"x\"\nkind = \"janitor\"\n",
    );
    let output = crew_flags(&bad_duty, "x", "claude");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown duty 'janitor'"));

    let bad_profile = write_crew("bad-profile", &format!("profile = \"turbo\"\n{ROLES}"));
    let output = crew_flags(&bad_profile, "dev", "claude");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown profile 'turbo'"));
}

#[test]
fn agent_flag_is_required() {
    let config = write_crew("no-agent", ROLES);
    let output = Command::new(env!("CARGO_BIN_EXE_oxcatalyst"))
        .args(["crew", "flags", "dev", "--config"])
        .arg(&config)
        .output()
        .unwrap();
    assert!(!output.status.success());
}
