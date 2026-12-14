use oxcatalyst_hooks::okf_docs;

use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "oxcatalyst-okf-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ))
}

#[test]
fn written_paths_deduplicate_and_ignore_outside_and_excluded_folders() {
    let root = temp_dir();
    fs::create_dir_all(&root).unwrap();
    let transcript=[
        json!({"message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"docs/page.md"}},{"type":"tool_use","name":"Write","input":{"file_path":"docs/page.md"}}]}}),
        json!({"message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"../outside.md"}},{"type":"tool_use","name":"Write","input":{"file_path":"node_modules/pkg.md"}}]}}),
    ].iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
    assert_eq!(
        okf_docs::written_paths(&transcript, &root),
        vec!["docs/page.md"]
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn missing_docs_requires_concept_type_nested_indexes_and_root_version() {
    let root = temp_dir();
    fs::create_dir_all(root.join("docs/api")).unwrap();
    fs::write(root.join("docs/api/client.md"), "---\ntitle: Client\n---\n").unwrap();
    let missing = okf_docs::missing_docs(&root, &["docs/api/client.md".into()]);
    assert_eq!(
        missing,
        vec![
            (
                "docs/api/client.md".into(),
                "no frontmatter with type".into()
            ),
            ("docs/api/index.md".into(), "missing".into()),
            ("docs/index.md".into(), "missing".into()),
            ("index.md".into(), "missing".into()),
        ]
    );
    fs::write(root.join("docs/api/client.md"), "---\ntype: API\n---\n").unwrap();
    fs::write(
        root.join("docs/api/index.md"),
        "# api\n* [client](client.md)\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/index.md"),
        "# docs\n* [api](api/index.md)\n",
    )
    .unwrap();
    fs::write(root.join("index.md"), "---\ntitle: Bundle\n---\n").unwrap();
    assert_eq!(
        okf_docs::missing_docs(&root, &["docs/api/client.md".into()]),
        vec![("index.md".into(), "no okf_version in frontmatter".into())]
    );
    fs::write(root.join("index.md"), "---\nokf_version: \"0.3\"\n---\n").unwrap();
    assert!(okf_docs::missing_docs(&root, &["docs/api/client.md".into()]).is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn stop_hook_blocks_once_and_ignores_non_markdown_or_second_stop() {
    let root = temp_dir();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("new.md"), "# new\n").unwrap();
    let transcript = root.join("transcript.jsonl");
    let line=json!({"message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"new.md"}}]}}).to_string();
    fs::write(&transcript, format!("{line}\n")).unwrap();
    let event = json!({"hook_event_name":"Stop","cwd":root,"transcript_path":transcript});
    let denied = okf_docs::check(&event).unwrap();
    assert!(
        denied["deny"]
            .as_str()
            .unwrap()
            .contains("new.md (no frontmatter with type)")
    );
    assert_eq!(denied["message"], "okf-docs: 2 OKF document(s) missing");
    assert_eq!(
        okf_docs::check(&json!({"hook_event_name":"Stop","stop_hook_active":true})),
        None
    );
    assert_eq!(
        okf_docs::check(
            &json!({"hook_event_name":"Stop","cwd":root,"transcript_path":transcript,"stop_hook_active":true})
        ),
        None
    );
    assert_eq!(
        okf_docs::PASS,
        "okf-docs: written Markdown concepts have OKF frontmatter and folders are indexed"
    );
    let _ = fs::remove_dir_all(root);
}

fn run_hook(event: &Value, harness: &str) -> (String, bool) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_hook"))
        .args(["okf-docs", harness])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(event.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.success(),
    )
}

fn stop_event(files: &[&str]) -> (PathBuf, Value) {
    let root = temp_dir();
    fs::create_dir_all(&root).unwrap();
    let lines: Vec<String> = files
        .iter()
        .map(|f| {
            json!({"message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":f}}]}})
                .to_string()
        })
        .collect();
    let transcript = root.join("transcript.jsonl");
    fs::write(&transcript, lines.join("\n") + "\n").unwrap();
    let event = json!({"hook_event_name":"Stop","cwd":root,"transcript_path":transcript});
    (root, event)
}

#[test]
fn stop_without_created_markdown_is_silent_in_claude_and_codex() {
    for files in [&[][..], &["src/main.rs", "tool.py"][..]] {
        let (root, event) = stop_event(files);
        for harness in ["claude", "codex"] {
            let (stdout, ok) = run_hook(&event, harness);
            assert!(ok);
            assert_eq!(stdout, "", "{files:?} {harness}");
        }
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn stop_with_created_markdown_still_blocks_through_the_binary() {
    let (root, event) = stop_event(&["docs/api/client.md"]);
    let (stdout, ok) = run_hook(&event, "claude");
    assert!(ok);
    assert!(stdout.contains("\"decision\":\"block\""), "{stdout}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn only_markdown_writes_are_collected() {
    let (root, _) = stop_event(&[]);
    let transcript = [
        json!({"message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"a.rs"}},{"type":"tool_use","name":"Write","input":{"file_path":"B.MD"}},{"type":"tool_use","name":"Write","input":{"file_path":"index.md"}}]}}),
    ].iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
    assert_eq!(okf_docs::written_paths(&transcript, &root), vec!["B.MD"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn inventory_registers_okf_docs_for_claude_only() {
    let hooks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../hooks");
    let codex = fs::read_to_string(hooks.join("codex.hooks.json")).unwrap();
    assert!(!codex.contains("okf-docs"));
    let inventory = fs::read_to_string(hooks.join("inventory.yaml")).unwrap();
    assert!(inventory.contains("id: okf-docs"));
}
