//! Registers the Codex statusline provider in `~/.codex/config.toml` as `[mcp_servers.oxcatalyst-statusline]`.
//!
//! The entry is spliced into the file text, so the user's comments and other tables stay as they are.
//! Choosing the footer itself (`/experimental` then `/statusline`) is done in Codex; see
//! harnesses/codex/statusline/index.md.

use std::fs;
use std::io;
use std::path::Path;

/// The table header of the provider's MCP server entry.
pub const SECTION: &str = "[mcp_servers.oxcatalyst-statusline]";

/// The TOML block for the provider: `node <server.mjs>` over stdio.
pub fn block(server: &Path) -> io::Result<String> {
    let mut table = toml::Table::new();
    table.insert("command".into(), toml::Value::String("node".into()));
    table.insert(
        "args".into(),
        toml::Value::Array(vec![toml::Value::String(
            server.to_string_lossy().into_owned(),
        )]),
    );
    let body = toml::to_string(&table).map_err(io::Error::other)?;
    Ok(format!("{SECTION}\n{}", body.trim_end()))
}

/// Returns `config` with the provider's table replaced in place, or appended when it is absent.
/// The result is valid TOML; an invalid input is an error and nothing is written.
pub fn upsert(config: &str, server: &Path) -> io::Result<String> {
    toml::from_str::<toml::Table>(config).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("config.toml is not valid TOML: {error}"),
        )
    })?;
    let block = block(server)?;
    let mut lines: Vec<&str> = config.lines().collect();
    match lines.iter().position(|line| line.trim() == SECTION) {
        Some(start) => {
            let end = lines[start + 1..]
                .iter()
                .position(|line| line.trim_start().starts_with('['))
                .map_or(lines.len(), |offset| start + 1 + offset);
            let replaced: Vec<&str> = block.lines().collect();
            lines.splice(start..end, replaced);
            Ok(join(&lines))
        }
        None => {
            let mut out = config.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&block);
            out.push('\n');
            Ok(out)
        }
    }
}

fn join(lines: &[&str]) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Writes the entry into `config` (created when absent). A dry run only reports what would change.
pub fn register(config: &Path, server: &Path, dry_run: bool) -> io::Result<Vec<String>> {
    let before = match fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let after = upsert(&before, server)?;
    let name = config.display();
    if after == before {
        return Ok(vec![format!("mcp      {name} current")]);
    }
    if dry_run {
        return Ok(vec![format!("mcp      {name} would be updated")]);
    }
    if let Some(parent) = config.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(config, after)?;
    Ok(vec![format!("mcp      {name} updated")])
}
