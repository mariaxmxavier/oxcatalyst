use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SKILL_PATH: &str = "../skills/oxcatalyst/workflow-effort/SKILL.md";
const PROFILES: &[&str] = &["default", "inherit", "economy", "balanced", "quality"];

fn skill_text() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(SKILL_PATH);
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("missing skill {}: {error}", path.display()))
}

fn temp_crew(name: &str, toml: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-effort-{name}-{nanos}-{seq}"));
    fs::create_dir_all(&dir).unwrap();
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

#[test]
fn skill_has_frontmatter_named_workflow_effort() {
    let text = skill_text();
    assert!(text.starts_with("---\n"), "skill needs YAML frontmatter");
    assert!(
        text.lines().any(|line| line == "name: workflow-effort"),
        "frontmatter must name the skill workflow-effort"
    );
    assert!(
        text.lines().any(|line| line.starts_with("description: ")),
        "frontmatter needs a description"
    );
}

#[test]
fn every_profile_the_skill_offers_is_accepted_by_the_crew_cli() {
    let text = skill_text();
    for profile in PROFILES {
        assert!(
            text.contains(&format!("`{profile}`")),
            "skill must document profile {profile}"
        );
        let config = temp_crew(
            profile,
            &format!(
                "profile = \"{profile}\"\n\n[[roles]]\nname = \"dev\"\nkind = \"developer\"\n"
            ),
        );
        let output = crew_flags(&config, "dev", "claude");
        stdout_line(&output);
    }
}

#[test]
fn switching_profile_in_crew_toml_changes_the_flags_the_cli_resolves() {
    // The skill edits `profile` in .herdr/crew.toml; the CLI must then resolve the new Profile.
    let balanced = temp_crew(
        "switch-balanced",
        "profile = \"balanced\"\n\n[[roles]]\nname = \"dev\"\nkind = \"developer\"\n",
    );
    let quality = temp_crew(
        "switch-quality",
        "profile = \"quality\"\n\n[[roles]]\nname = \"dev\"\nkind = \"developer\"\n",
    );
    assert_eq!(
        stdout_line(&crew_flags(&balanced, "dev", "claude")),
        "--model sonnet --effort high"
    );
    assert_eq!(
        stdout_line(&crew_flags(&quality, "dev", "claude")),
        "--model opus --effort xhigh"
    );
}

#[test]
fn one_role_override_written_by_the_skill_wins_over_the_profile() {
    // The skill can set one Role's model and effort, leaving the Profile for the rest.
    let config = temp_crew(
        "role-override",
        "profile = \"balanced\"\n\n[[roles]]\nname = \"dev\"\nkind = \"developer\"\n\n[roles.claude]\nmodel = \"opus\"\neffort = \"low\"\n",
    );
    assert_eq!(
        stdout_line(&crew_flags(&config, "dev", "claude")),
        "--model opus --effort low"
    );
}
