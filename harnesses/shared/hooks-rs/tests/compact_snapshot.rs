#[path = "../src/compact_snapshot.rs"]
mod compact_snapshot;

use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("oxcatalyst-{label}-{}-{nonce}", std::process::id()))
}

#[test]
fn captures_git_state_and_event_metadata_to_hashed_path() {
    let root = temp_dir("compact-snapshot");
    let state = temp_dir("compact-snapshot-state");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&state).unwrap();
    let init = Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(&root)
        .output();
    if init.is_err() {
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(state);
        return;
    }
    fs::write(root.join("untracked.txt"), "content").unwrap();
    let event = json!({
        "hook_event_name":"PreCompact", "session_id":"session-1", "cwd":root,
        "trigger":"manual", "custom_instructions":"keep context", "transcript_path":"/tmp/transcript.json"
    });

    assert_eq!(compact_snapshot::check_in(&event, &state), None);
    let digest = compact_snapshot::test_hash("session-1");
    let saved: Value =
        serde_json::from_slice(&fs::read(state.join(format!("{digest}.json"))).unwrap()).unwrap();
    assert_eq!(saved["session_id"], "session-1");
    assert_eq!(saved["trigger"], "manual");
    assert_eq!(saved["custom_instructions"], "keep context");
    assert_eq!(saved["branch"], "main");
    assert!(
        saved["dirty_files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "?? untracked.txt")
    );
    assert_eq!(saved["recent_commits"], json!([]));
    assert_eq!(saved["transcript_path"], "/tmp/transcript.json");
    assert!(saved["timestamp"].as_str().unwrap().ends_with('Z'));
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(state);
}

#[test]
fn ignores_invalid_events_and_hashes_session_ids_instead_of_using_them_as_paths() {
    let state = temp_dir("compact-snapshot-invalid");
    let root = temp_dir("compact-snapshot-cwd");
    fs::create_dir_all(&root).unwrap();
    assert_eq!(
        compact_snapshot::check_in(
            &json!({"hook_event_name":"SessionStart","cwd":root,"session_id":"x"}),
            &state
        ),
        None
    );
    assert_eq!(
        compact_snapshot::check_in(
            &json!({"hook_event_name":"PreCompact","cwd":root,"session_id":""}),
            &state
        ),
        None
    );
    let event = json!({"hook_event_name":"PreCompact","cwd":root,"session_id":"../outside"});
    compact_snapshot::check_in(&event, &state);
    assert!(
        state
            .join(format!(
                "{}.json",
                compact_snapshot::test_hash("../outside")
            ))
            .is_file()
    );
    assert!(!state.join(r"..\outside.json").exists());
    assert_eq!(
        compact_snapshot::PASS,
        "compact-snapshot: snapshot step done"
    );
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(state);
}
