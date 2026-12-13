//! Stand-in for `oxide-shell.exe` used by the hook integration tests.
//!
//! Writes its arguments to `doctor-args.txt` beside itself and prints one doctor line on stderr.
//! The line comes from `FAKE_DOCTOR_LINE` when set, otherwise a healthy Claude line.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let exe = PathBuf::from(env::args().next().unwrap_or_default());
    if let Some(dir) = exe.parent() {
        let _ = fs::write(dir.join("doctor-args.txt"), args.join(" "));
    }
    let line = env::var("FAKE_DOCTOR_LINE")
        .unwrap_or_else(|_| "oxide: claude shell -> C:\\o\\bash.exe (ok)".to_owned());
    eprintln!("{line}");
}
