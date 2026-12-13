#[path = "../src/frontmatter.rs"]
mod frontmatter;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_root() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "oxcatalyst-frontmatter-{}-{nonce}",
        std::process::id()
    ))
}

fn write_skill(root: &std::path::Path, relative: &str, contents: &str) {
    let path = root.join("harnesses").join(relative).join("SKILL.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn recursively_validates_yaml_syntax_and_required_frontmatter() {
    let root = temp_root();
    write_skill(
        &root,
        "shared/skills/good",
        "---\nname: good\ndescription: fine\n---\nbody\n",
    );
    write_skill(
        &root,
        "claude/skills/bad",
        "---\nname: [broken\ndescription: nope\n---\n",
    );
    write_skill(&root, "codex/skills/missing", "---\nname: missing\n---\n");
    write_skill(
        &root,
        "deep/skills/duplicate",
        "---\nname: first\nname: second\ndescription: dup\n---\n",
    );

    let failures = frontmatter::validate_root(&root);
    assert_eq!(failures.len(), 3, "{failures:#?}");
    assert!(
        failures
            .iter()
            .any(|error| error.replace('\\', "/").contains("bad/SKILL.md"))
    );
    assert!(failures.iter().any(|error| {
        error
            .replace('\\', "/")
            .contains("missing/SKILL.md: missing `description`")
    }));
    assert!(
        failures
            .iter()
            .any(|error| error.replace('\\', "/").contains("duplicate/SKILL.md"))
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn reports_missing_frontmatter_block() {
    let root = temp_root();
    write_skill(&root, "skill", "# no metadata\n");
    let failures = frontmatter::validate_root(&root);
    assert_eq!(failures.len(), 1);
    assert!(
        failures[0]
            .replace('\\', "/")
            .ends_with("skill/SKILL.md: no frontmatter block")
    );
    let _ = fs::remove_dir_all(root);
}
