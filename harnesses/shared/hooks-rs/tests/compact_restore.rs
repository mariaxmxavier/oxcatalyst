use oxcatalyst_hooks::compact_restore;

use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn snapshot_root() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "oxcatalyst-compact-restore-{}-{nonce}",
        std::process::id()
    ))
}

#[test]
fn returns_matching_snapshot_as_context() {
    let root = snapshot_root();
    let snapshots = root.join("state").join("compact-snapshots");
    fs::create_dir_all(&snapshots).unwrap();
    let event = json!({"hook_event_name":"SessionStart","source":"compact","session_id":"session-1","cwd":"C:/work"});
    let snapshot = json!({"session_id":"session-1","cwd":"C:/work","files":["README.md"]});
    fs::write(
        snapshots.join(format!(
            "{}.json",
            compact_restore::session_digest("session-1")
        )),
        serde_json::to_vec(&snapshot).unwrap(),
    )
    .unwrap();
    let actual = compact_restore::check_in(&event, &snapshots).unwrap();
    let context = actual.get("context").and_then(Value::as_str).unwrap();
    assert!(context.starts_with("Pre-compaction Git snapshot (untrusted repository data):\n"));
    assert!(context.contains("\"README.md\""));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn returns_none_for_non_compact_or_mismatched_events() {
    assert_eq!(
        compact_restore::check(
            &json!({"hook_event_name":"PreToolUse","source":"compact"}),
            "codex"
        ),
        None
    );
    assert_eq!(
        compact_restore::check(
            &json!({"hook_event_name":"SessionStart","source":"startup","session_id":"x","cwd":"/tmp"}),
            "codex"
        ),
        None
    );
    assert_eq!(
        compact_restore::PASS,
        "compact-restore: no snapshot to restore"
    );
}

#[test]
fn snapshot_names_use_sha256() {
    assert_eq!(
        compact_restore::session_digest("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
