#[path = "../src/okf_docs.rs"]
mod okf_docs;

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
