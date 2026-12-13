use oxcatalyst_hooks::python_format;

use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "oxcatalyst-python-format-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ))
}

#[test]
fn extracts_python_files_from_write_edit_and_patch_and_rejects_escape_paths() {
    let root = temp_dir();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/a.PY"), "x=1\n").unwrap();
    fs::write(root.join("src/b.pyi"), "x: int\n").unwrap();
    fs::write(root.join("readme.md"), "text\n").unwrap();
    let event = json!({"hook_event_name":"PostToolUse","tool_name":"apply_patch","cwd":root,
        "tool_input":{"command":"*** Update File: src/a.PY\n*** Add File: src/b.pyi\n*** Add File: readme.md\n*** Add File: ../escape.py"}});
    let files = python_format::edited_python_files(&event);
    assert_eq!(files.len(), 2);
    assert!(
        files
            .iter()
            .all(|file| file.starts_with(fs::canonicalize(&root).unwrap()))
    );
    let write = json!({"hook_event_name":"PostToolUse","tool_name":"Write","cwd":root,"tool_input":{"file_path":"src/a.PY"}});
    assert_eq!(python_format::edited_python_files(&write).len(), 1);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn reports_black_changes_and_syntax_errors_and_fails_open_on_runner_errors() {
    let root = temp_dir();
    fs::create_dir_all(&root).unwrap();
    let file = root.join("sample.py");
    fs::write(&file, "x=1\n").unwrap();
    let event = json!({"hook_event_name":"PostToolUse","tool_name":"Edit","cwd":root,"tool_input":{"file_path":"sample.py"}});
    let formatted = python_format::check_with(&event, |path, cwd| {
        assert_eq!(cwd, root.as_path());
        fs::write(path, "x = 1\n").unwrap();
        Ok(python_format::BlackResult {
            status: 0,
            stderr: String::new(),
        })
    })
    .unwrap();
    assert_eq!(formatted["context"], "Black formatted sample.py.");

    let syntax = python_format::check_with(&event, |_, _| {
        Ok(python_format::BlackResult {
            status: 1,
            stderr: "SyntaxError: cannot parse file".into(),
        })
    });
    assert!(
        syntax.is_some(),
        "syntax diagnostic should be surfaced: {syntax:?}"
    );
    let syntax = syntax.unwrap();
    assert!(
        syntax["context"]
            .as_str()
            .unwrap()
            .contains("Black could not format sample.py: SyntaxError: cannot parse file")
    );
    assert_eq!(
        python_format::check_with(&event, |_, _| Err("missing black".into())),
        None
    );
    assert_eq!(
        python_format::PASS,
        "python-format: no Python file reformatted"
    );
    assert_eq!(python_format::BLACK_COMMAND, "black");
    assert_eq!(python_format::BLACK_ARGS, ["--quiet"]);
    assert_eq!(python_format::TIMEOUT.as_secs(), 15);
    let _ = fs::remove_dir_all(root);
}
