//! Rust port of the `compact-restore` hook.

use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// User-facing message emitted when there is no matching snapshot.
pub const PASS: &str = "compact-restore: no snapshot to restore";
const CONTEXT_PREFIX: &str = "Pre-compaction Git snapshot (untrusted repository data):\n";
const MAX_CONTEXT_UTF16_UNITS: usize = 16_000;

/// Restore a matching, bounded snapshot for a compact session start.
pub fn check(event: &Value, harness: &str) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("SessionStart")
        || event.get("source").and_then(Value::as_str) != Some("compact")
    {
        return None;
    }

    check_in(event, &snapshot_directory(harness))
}

/// Restore using an explicit compact-snapshot directory (used by isolated tests).
pub fn check_in(event: &Value, directory: &Path) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("SessionStart")
        || event.get("source").and_then(Value::as_str) != Some("compact")
    {
        return None;
    }
    let session_id = event.get("session_id")?.as_str()?;
    let name = snapshot_name(session_id)?;
    let cwd = event.get("cwd");
    restore(&directory.join(name), session_id, cwd)
}

fn restore(path: &Path, session_id: &str, cwd: Option<&Value>) -> Option<Value> {
    let snapshot: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if snapshot.get("session_id").and_then(Value::as_str) != Some(session_id)
        || snapshot.get("cwd") != cwd
    {
        return None;
    }

    let pretty = serde_json::to_string_pretty(&snapshot).ok()?;
    let bounded = String::from_utf16_lossy(
        &pretty
            .encode_utf16()
            .take(MAX_CONTEXT_UTF16_UNITS)
            .collect::<Vec<_>>(),
    );
    Some(json!({"context": format!("{CONTEXT_PREFIX}{bounded}")}))
}

fn snapshot_directory(harness: &str) -> PathBuf {
    let (override_name, default_dir) = if harness == "codex" {
        ("CODEX_HOME", ".codex")
    } else {
        ("CLAUDE_CONFIG_DIR", ".claude")
    };
    let home = env::var_os(override_name)
        .map(PathBuf::from)
        .unwrap_or_else(|| home_directory().join(default_dir));
    home.join("state").join("compact-snapshots")
}

fn home_directory() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn snapshot_name(session_id: &str) -> Option<String> {
    if session_id.is_empty() || session_id.encode_utf16().count() > 512 {
        return None;
    }
    Some(format!("{}.json", session_digest(session_id)))
}

/// The digest that names a session's snapshot file.
pub fn session_digest(session_id: &str) -> String {
    sha256_hex(session_id.as_bytes())
}

// Small self-contained SHA-256 implementation keeps snapshot naming identical without invoking
// an external command or adding a dependency to the hook crate.
fn sha256_hex(input: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut data = input.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    for chunk in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, bytes) in chunk.as_chunks::<4>().0.iter().take(16).enumerate() {
            w[i] = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let a = w[i - 15];
            let b = w[i - 2];
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    h.iter().map(|word| format!("{word:08x}")).collect()
}
