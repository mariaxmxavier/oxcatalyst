//! `codex_statusline` registers the Codex footer provider in `config.toml` without touching the rest of
//! the file, and is idempotent.

use oxcatalyst_hooks::codex_statusline::{self, SECTION};
use std::fs;
use std::path::{Path, PathBuf};

mod common;

fn server() -> PathBuf {
    PathBuf::from(r"C:\Users\dudax\.codex\statusline\server.mjs")
}

fn temp_config(name: &str, content: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oxc-cfg-{name}-{}", common::unique_suffix()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    if let Some(content) = content {
        fs::write(&path, content).unwrap();
    }
    path
}

fn parsed(text: &str) -> toml::Table {
    toml::from_str(text).expect("valid TOML")
}

#[test]
fn block_is_node_over_the_deployed_server_with_escaped_windows_path() {
    let block = codex_statusline::block(&server()).unwrap();
    let table = parsed(&block[SECTION.len()..]);
    assert_eq!(table["command"].as_str(), Some("node"));
    assert_eq!(
        table["args"].as_array().unwrap()[0].as_str(),
        Some(r"C:\Users\dudax\.codex\statusline\server.mjs")
    );
    assert!(block.starts_with(SECTION));
}

#[test]
fn a_fresh_config_gets_exactly_the_provider_table() {
    let out = codex_statusline::upsert("", &server()).unwrap();
    let doc = parsed(&out);
    let entry = &doc["mcp_servers"]["oxcatalyst-statusline"];
    assert_eq!(entry["command"].as_str(), Some("node"));
    assert_eq!(entry["args"].as_array().unwrap().len(), 1);
}

#[test]
fn existing_content_and_comments_survive_and_other_servers_stay() {
    let before = "# my codex config\nmodel = \"gpt-5.5\"\n\n[mcp_servers.oxide]\ncommand = \"oxide-shell.exe\"\nargs = [\"mcp\"]\n";
    let out = codex_statusline::upsert(before, &server()).unwrap();
    assert!(out.starts_with("# my codex config\nmodel = \"gpt-5.5\"\n"));
    let doc = parsed(&out);
    assert_eq!(
        doc["mcp_servers"]["oxide"]["command"].as_str(),
        Some("oxide-shell.exe")
    );
    assert_eq!(
        doc["mcp_servers"]["oxcatalyst-statusline"]["command"].as_str(),
        Some("node")
    );
}

#[test]
fn an_existing_entry_is_replaced_in_place_and_the_next_table_is_kept() {
    let before = "[mcp_servers.oxcatalyst-statusline]\ncommand = \"old\"\nargs = [\"x\"]\n\n[other]\nkey = 1\n";
    let out = codex_statusline::upsert(before, &server()).unwrap();
    let doc = parsed(&out);
    assert_eq!(
        doc["mcp_servers"]["oxcatalyst-statusline"]["command"].as_str(),
        Some("node")
    );
    assert_eq!(doc["other"]["key"].as_integer(), Some(1));
    assert_eq!(out.matches(SECTION).count(), 1);
    assert!(out.find(SECTION).unwrap() < out.find("[other]").unwrap());
}

#[test]
fn upsert_is_idempotent() {
    let once = codex_statusline::upsert("model = \"x\"\n", &server()).unwrap();
    let twice = codex_statusline::upsert(&once, &server()).unwrap();
    assert_eq!(once, twice);
}

#[test]
fn invalid_toml_is_an_error_and_register_writes_nothing() {
    let path = temp_config("bad", Some("this is = = not toml\n"));
    assert!(codex_statusline::register(&path, &server(), false).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "this is = = not toml\n");
}

#[test]
fn register_creates_the_file_and_a_dry_run_leaves_it_alone() {
    let path = temp_config("fresh", None);
    let dry = codex_statusline::register(&path, &server(), true).unwrap();
    assert!(dry[0].contains("would be updated"));
    assert!(!path.exists());
    let real = codex_statusline::register(&path, &server(), false).unwrap();
    assert!(real[0].contains("updated"));
    let again = codex_statusline::register(&path, &server(), false).unwrap();
    assert!(again[0].contains("current"));
    assert!(Path::new(&path).exists());
}
