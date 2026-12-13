#[path = "../src/python_docstrings.rs"]
mod python_docstrings;

use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "oxcatalyst-docstrings-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ))
}

#[test]
fn reports_missing_google_sections_and_ignores_private_and_nested_scope_defs() {
    let source = r#"def public(arg, *items, **options):
    """Do work."""
    def nested():
        return 1
    if arg:
        raise ValueError()
    return list(items)

def _private():
    pass

class Public:
    pass
"#;
    let findings = python_docstrings::inspect_source(source, "example.py");
    assert!(findings.contains(&"example.py:1: public: missing Args entry for arg".into()));
    assert!(findings.contains(&"example.py:1: public: missing Args entry for items".into()));
    assert!(findings.contains(&"example.py:1: public: missing Args entry for options".into()));
    assert!(findings.contains(&"example.py:1: public: missing Returns section".into()));
    assert!(findings.contains(&"example.py:1: public: missing Raises section".into()));
    assert!(
        findings
            .iter()
            .any(|finding| finding == "example.py:3: nested: missing docstring")
    );
    assert!(!findings.iter().any(|finding| finding.contains("_private")));
    assert!(
        findings
            .iter()
            .any(|finding| finding == "example.py:12: Public: missing docstring")
    );
}

#[test]
fn accepts_documented_args_and_yield_section() {
    let source = r#"""Module docs."""

def items(count):
    """Yield items.

    Args:
        count: number of items

    Yields:
        Each item.
    """
    yield count
"#;
    let findings = python_docstrings::inspect_source(source, "ok.py");
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn hook_inspects_only_confined_edited_python_files() {
    let root = temp_dir();
    fs::create_dir_all(&root).unwrap();
    let file = root.join("module.py");
    fs::write(&file, "def function():\n    pass\n").unwrap();
    let event = json!({"hook_event_name":"PostToolUse","tool_name":"Write","cwd":root,"tool_input":{"file_path":"module.py"}});
    let result = python_docstrings::check(&event).unwrap();
    assert!(
        result["context"]
            .as_str()
            .unwrap()
            .starts_with("Python docstring findings:\n")
    );
    assert!(
        result["context"]
            .as_str()
            .unwrap()
            .contains("module docstring")
    );
    assert_eq!(
        python_docstrings::check(&json!({"hook_event_name":"PreToolUse"})),
        None
    );
    assert_eq!(
        python_docstrings::PASS,
        "python-docstrings: no docstring issues"
    );
    let _ = fs::remove_dir_all(root);
}
