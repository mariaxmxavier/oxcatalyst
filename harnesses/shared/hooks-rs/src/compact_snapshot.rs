//! Rust port of the `compact-snapshot` hook.

use serde_json::{Map, Value, json};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const PASS: &str = "compact-snapshot: snapshot step done";
const MAX_GIT_OUTPUT: usize = 1_048_576;
const RETENTION: Duration = Duration::from_secs(7 * 86_400);

/// Capture bounded Git state before compaction. Failures intentionally leave the event unblocked.
pub fn check(event: &Value, harness: &str) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("PreCompact")
        || event.get("cwd").and_then(Value::as_str).is_none()
    {
        return None;
    }
    let session_id = event.get("session_id")?.as_str()?;
    if session_id.is_empty() || session_id.encode_utf16().count() > 512 {
        return None;
    }
    let cwd = PathBuf::from(event.get("cwd")?.as_str()?);
    let directory = snapshot_directory(harness);
    capture(event, session_id, &cwd, &directory);
    None
}

/// Testable capture entrypoint using an explicit state directory.
pub fn check_in(event: &Value, directory: &Path) -> Option<Value> {
    if event.get("hook_event_name").and_then(Value::as_str) != Some("PreCompact")
        || event.get("cwd").and_then(Value::as_str).is_none()
    {
        return None;
    }
    let session_id = event.get("session_id")?.as_str()?;
    if session_id.is_empty() || session_id.encode_utf16().count() > 512 {
        return None;
    }
    let cwd = PathBuf::from(event.get("cwd")?.as_str()?);
    capture(event, session_id, &cwd, directory);
    None
}

fn capture(event: &Value, session_id: &str, cwd: &Path, directory: &Path) {
    let _ = capture_inner(event, session_id, cwd, directory);
}

fn capture_inner(
    event: &Value,
    session_id: &str,
    cwd: &Path,
    directory: &Path,
) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    let branch = git(cwd, &["branch", "--show-current"]);
    let dirty_files: Vec<_> = git(cwd, &["status", "--short"])
        .split('\n')
        .filter(|line| !line.is_empty())
        .take(100)
        .map(Value::from)
        .collect();
    let recent_commits: Vec<_> = git(cwd, &["log", "-5", "--oneline"])
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(Value::from)
        .collect();

    let mut snapshot = Map::new();
    snapshot.insert("session_id".into(), json!(session_id));
    if let Some(value) = event.get("trigger") {
        snapshot.insert("trigger".into(), value.clone());
    }
    snapshot.insert(
        "custom_instructions".into(),
        event
            .get("custom_instructions")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null),
    );
    snapshot.insert("cwd".into(), json!(cwd.to_string_lossy()));
    snapshot.insert("branch".into(), json!(branch));
    snapshot.insert("dirty_files".into(), json!(dirty_files));
    snapshot.insert("recent_commits".into(), json!(recent_commits));
    snapshot.insert("timestamp".into(), json!(iso_timestamp(SystemTime::now())));
    snapshot.insert(
        "transcript_path".into(),
        event
            .get("transcript_path")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null),
    );

    let target = directory.join(format!("{}.json", session_digest(session_id)));
    let temp = directory.join(format!(
        "{}.{}.tmp",
        target.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let bytes = serde_json::to_vec(&Value::Object(snapshot)).map_err(std::io::Error::other)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    file.write_all(&bytes)?;
    file.flush()?;
    drop(file);
    if fs::rename(&temp, &target).is_err() {
        // std::fs::rename does not replace an existing destination on Windows.
        let _ = fs::remove_file(&target);
        fs::rename(&temp, &target)?;
    }
    cleanup(directory);
    Ok(())
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let mut child = match Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return String::new(),
    };
    let Some(mut stdout) = child.stdout.take() else {
        return String::new();
    };
    let reader = thread::spawn(move || {
        let mut output = Vec::with_capacity(4096);
        let mut chunk = [0u8; 8192];
        while output.len() < MAX_GIT_OUTPUT {
            match stdout.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => output.extend_from_slice(&chunk[..n.min(MAX_GIT_OUTPUT - output.len())]),
            }
        }
        output
    });
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = reader.join().unwrap_or_default();
                return if status.success() {
                    String::from_utf8_lossy(&output).trim().to_owned()
                } else {
                    String::new()
                };
            }
            Ok(None) if start.elapsed() < Duration::from_secs(2) => {
                thread::sleep(Duration::from_millis(10))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return String::new();
            }
        }
    }
}

fn cleanup(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if let Ok(metadata) = fs::metadata(&path)
            && metadata
                .modified()
                .ok()
                .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
                .is_some_and(|age| age > RETENTION)
        {
            let _ = fs::remove_file(path);
        }
    }
}

fn snapshot_directory(harness: &str) -> PathBuf {
    let (name, folder) = if harness == "codex" {
        ("CODEX_HOME", ".codex")
    } else {
        ("CLAUDE_CONFIG_DIR", ".claude")
    };
    let home = env::var_os(name).map(PathBuf::from).unwrap_or_else(|| {
        env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(folder)
    });
    home.join("state").join("compact-snapshots")
}

fn iso_timestamp(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = duration.as_secs() as i64;
    let millis = duration.subsec_millis();
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        day_seconds / 3600,
        day_seconds / 60 % 60,
        day_seconds % 60
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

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
    let bits = (data.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bits.to_be_bytes());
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
    for block in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, b) in block.as_chunks::<4>().0.iter().take(16).enumerate() {
            w[i] = u32::from_be_bytes(*b);
        }
        for i in 16..64 {
            let x = w[i - 15];
            let y = w[i - 2];
            w[i] = w[i - 16]
                .wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
                .wrapping_add(w[i - 7])
                .wrapping_add(y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut q] = h;
        for i in 0..64 {
            let t1 = q
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add((a & b) ^ (a & c) ^ (b & c));
            q = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, q]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// The digest that names a session's snapshot file.
pub fn session_digest(session_id: &str) -> String {
    sha256_hex(session_id.as_bytes())
}
