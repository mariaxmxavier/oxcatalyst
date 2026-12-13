#[allow(dead_code)]
#[path = "../src/herdr.rs"]
mod herdr;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxcatalyst-zoetrope-{name}-{nanos}-{seq}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The repository root this test suite belongs to (`harnesses/shared/hooks-rs/../../..`).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// A stub `herdr` command that records every invocation in `calls.log`.
fn stub_herdr(dir: &Path) -> PathBuf {
    let script = dir.join("herdr-stub.cmd");
    fs::write(
        &script,
        "@echo off\r\necho %*>>\"%~dp0calls.log\"\r\nexit /b 0\r\n",
    )
    .unwrap();
    script
}

fn calls(dir: &Path) -> String {
    fs::read_to_string(dir.join("calls.log")).unwrap_or_default()
}

/// A stub `herdr` that rejects every call with exit code 1.
fn failing_herdr(dir: &Path) -> PathBuf {
    let script = dir.join("herdr-fail.cmd");
    fs::write(&script, "@echo off\r\nexit /b 1\r\n").unwrap();
    script
}

/// A plugin folder shaped like the real one after its release build: it holds the manifest and
/// the `target/release` binary the manifest runs.
fn plugin_folder(dir: &Path) -> PathBuf {
    let plugin = dir.join("zoetrope-plugin");
    let release = plugin.join("target").join("release");
    fs::create_dir_all(&release).unwrap();
    fs::write(
        plugin.join("herdr-plugin.toml"),
        "id = \"oxcatalyst.zoetrope\"\n",
    )
    .unwrap();
    fs::write(release.join("zoetrope-plugin.exe"), b"stub").unwrap();
    plugin
}

#[test]
fn link_plugin_runs_herdr_plugin_link_on_the_plugin_folder() {
    let dir = temp_dir("link-ok");
    let bin = stub_herdr(&dir);
    let plugin = plugin_folder(&dir);

    let lines =
        herdr::link_plugin(&bin.to_string_lossy(), &plugin, false).expect("link should succeed");

    let log = calls(&dir);
    assert!(log.contains("plugin link"), "{log}");
    assert!(
        log.contains(&plugin.to_string_lossy().into_owned()),
        "{log}"
    );
    assert!(lines.iter().any(|l| l.contains("zoetrope")), "{lines:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn link_plugin_fails_when_the_plugin_manifest_is_missing() {
    let dir = temp_dir("link-no-manifest");
    let bin = stub_herdr(&dir);
    let empty = dir.join("empty-plugin");
    fs::create_dir_all(&empty).unwrap();

    let error = herdr::link_plugin(&bin.to_string_lossy(), &empty, false)
        .expect_err("missing manifest must fail");
    assert!(error.to_string().contains("herdr-plugin.toml"), "{error}");
    assert!(calls(&dir).is_empty(), "no herdr call without a manifest");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn link_plugin_fails_when_herdr_rejects_the_link() {
    let dir = temp_dir("link-rejected");
    let bin = failing_herdr(&dir);
    let plugin = plugin_folder(&dir);

    let error = herdr::link_plugin(&bin.to_string_lossy(), &plugin, false)
        .expect_err("rejected link must fail install");
    assert!(error.to_string().contains("plugin link"), "{error}");
    let _ = fs::remove_dir_all(dir);
}

/// Runs the real `oxcatalyst` binary in a dry run against a temporary home, so nothing real
/// is built, linked or written.
fn oxcatalyst_install_dry_run(home: &Path, herdr: &Path) -> String {
    let oxide_repo = home.join("oxide");
    fs::create_dir_all(&oxide_repo).unwrap();
    fs::write(
        oxide_repo.join("Cargo.toml"),
        "[package]\nname = \"oxide\"\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_oxcatalyst"))
        .args(["install", "--dry-run"])
        .env("OXCATALYST_ROOT", repo_root())
        .env("USERPROFILE", home)
        .env("HOME", home)
        .env("CODEX_HOME", home.join(".codex"))
        .env("OXIDE_REPO", &oxide_repo)
        .env("HERDR_BIN_PATH", herdr)
        .output()
        .expect("oxcatalyst should run");
    assert!(
        output.status.success(),
        "install --dry-run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn install_dry_run_plans_zoetrope_plugin_link_without_calling_herdr() {
    let home = temp_dir("dry-run");
    let herdr = stub_herdr(&home);

    let stdout = oxcatalyst_install_dry_run(&home, &herdr);

    assert!(
        stdout.contains("herdr    plugin link"),
        "dry run must plan the plugin link: {stdout}"
    );
    assert!(stdout.contains("zoetrope-plugin"), "{stdout}");
    assert!(calls(&home).is_empty(), "dry run must not invoke herdr");
    let _ = fs::remove_dir_all(home);
}
