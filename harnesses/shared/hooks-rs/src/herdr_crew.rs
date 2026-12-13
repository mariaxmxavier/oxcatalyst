//! Tracks herdr-crew upstream for the crew flag resolver.
//!
//! herdr-crew publishes no binaries, so `oxcatalyst update` keeps a research
//! clone of it outside PATH, reads its tier table and status schema version,
//! and refreshes the tracked snapshot at `harnesses/shared/herdr-crew/upstream.toml`.
//! `crew flags` reads that snapshot at run time.

use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

/// Snapshot location relative to the repo root.
pub const SNAPSHOT_PATH: &str = "harnesses/shared/herdr-crew/upstream.toml";
/// Environment variable that moves the research clone.
pub const CLONE_ENV: &str = "OXCATALYST_HERDR_CREW_CLONE";
const UPSTREAM_URL: &str = "https://github.com/rarce/herdr-crew.git";
const HEADER: &str = "# herdr-crew upstream snapshot (rarce/herdr-crew docs/models.md and src/board/schema.rs).\n\
# Refreshed by `oxcatalyst update` from the research clone; do not edit by hand.\n\n";
const TIER_NAMES: [&str; 4] = ["frontier", "strong", "standard", "light"];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Snapshot {
    pub source: String,
    pub status_schema_version: u32,
    pub tiers: Tiers,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Tiers {
    pub frontier: Models,
    pub strong: Models,
    pub standard: Models,
    pub light: Models,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Models {
    pub claude: String,
    pub codex: String,
}

impl Tiers {
    fn named(&self) -> [(&'static str, &Models); 4] {
        [
            ("frontier", &self.frontier),
            ("strong", &self.strong),
            ("standard", &self.standard),
            ("light", &self.light),
        ]
    }
}

/// Parses the snapshot text that `crew flags` reads.
pub fn parse_snapshot(text: &str) -> Result<Snapshot, String> {
    toml::from_str(text).map_err(|error| format!("invalid herdr-crew snapshot: {error}"))
}

/// Reads the tier table from herdr-crew's `docs/models.md`.
///
/// The table is the one whose first header cell is `Tier` and that has
/// Claude Code and Codex columns. Model names are the backticked cells.
pub fn parse_tier_table(markdown: &str) -> Option<Tiers> {
    let lines: Vec<&str> = markdown.lines().collect();
    let header = lines.iter().position(|line| {
        let cells = table_cells(line);
        cells.first() == Some(&"Tier")
            && cells.iter().any(|cell| cell.starts_with("Claude"))
            && cells.iter().any(|cell| cell.starts_with("Codex"))
    })?;
    let header_cells = table_cells(lines[header]);
    let claude_column = header_cells.iter().position(|c| c.starts_with("Claude"))?;
    let codex_column = header_cells.iter().position(|c| c.starts_with("Codex"))?;

    let mut found: Vec<(&str, Models)> = Vec::new();
    for line in lines[header + 1..]
        .iter()
        .take_while(|line| line.trim_start().starts_with('|'))
    {
        let cells = table_cells(line);
        let Some(name) = cells.first().copied() else {
            continue;
        };
        if !TIER_NAMES.contains(&name) {
            continue;
        }
        let claude = backticked(cells.get(claude_column)?)?;
        let codex = backticked(cells.get(codex_column)?)?;
        found.push((name, Models { claude, codex }));
    }
    let pick = |name: &str| {
        found
            .iter()
            .find(|(tier, _)| *tier == name)
            .map(|(_, models)| models.clone())
    };
    Some(Tiers {
        frontier: pick("frontier")?,
        strong: pick("strong")?,
        standard: pick("standard")?,
        light: pick("light")?,
    })
}

fn table_cells(line: &str) -> Vec<&str> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

fn backticked(cell: &str) -> Option<String> {
    let inner = cell.strip_prefix('`')?.strip_suffix('`')?;
    (!inner.is_empty() && !inner.contains('`')).then(|| inner.to_string())
}

/// Reads `"version"` from herdr-crew's `status.json` schema in `src/board/schema.rs`.
pub fn parse_status_schema_version(source: &str) -> Option<u32> {
    let after_key = &source[source.find("\"version\": {")? + "\"version\": {".len()..];
    let after_const = &after_key[after_key.find("\"const\":")? + "\"const\":".len()..];
    let digits: String = after_const
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Reads a research clone and brings the snapshot up to date with it.
///
/// Returns the lines to print. A schema change is a `warning:` line and does not fail.
/// An unreadable clone leaves the snapshot untouched.
pub fn track(clone: &Path, snapshot_path: &Path) -> io::Result<Vec<String>> {
    let models = fs::read_to_string(clone.join("docs").join("models.md"))?;
    let schema = fs::read_to_string(clone.join("src").join("board").join("schema.rs"))?;
    let tiers = parse_tier_table(&models).ok_or_else(|| {
        invalid("no tier table (Tier, Claude Code, Codex columns) in docs/models.md")
    })?;
    let version = parse_status_schema_version(&schema)
        .ok_or_else(|| invalid("no status schema \"version\" const in src/board/schema.rs"))?;
    let current =
        parse_snapshot(&fs::read_to_string(snapshot_path)?).map_err(|error| invalid(&error))?;

    let mut lines = Vec::new();
    if version != current.status_schema_version {
        lines.push(format!(
            "warning: herdr-crew status schema changed {} -> {}; review src/crew.rs and docs/crew.md before trusting the refreshed tiers",
            current.status_schema_version, version
        ));
    }
    for ((name, old), (_, new)) in current.tiers.named().into_iter().zip(tiers.named()) {
        if old.claude != new.claude {
            lines.push(format!(
                "tier {name} claude: {} -> {}",
                old.claude, new.claude
            ));
        }
        if old.codex != new.codex {
            lines.push(format!("tier {name} codex: {} -> {}", old.codex, new.codex));
        }
    }
    if lines.is_empty() {
        return Ok(vec!["in sync".to_string()]);
    }
    let next = Snapshot {
        source: current.source,
        status_schema_version: version,
        tiers,
    };
    fs::write(snapshot_path, render_snapshot(&next))?;
    Ok(lines)
}

fn render_snapshot(snapshot: &Snapshot) -> String {
    format!(
        "{HEADER}{}",
        toml::to_string(snapshot).expect("snapshot serializes to TOML")
    )
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

/// The research clone folder: `CLONE_ENV` when set and non-empty, otherwise
/// `<user home>/.oxcatalyst/research/herdr-crew`. Refuses a folder that is,
/// or contains, a PATH entry, so nothing built from the clone lands on PATH.
pub fn clone_dir(
    user_home: &Path,
    configured: Option<OsString>,
    path_var: Option<&OsStr>,
) -> io::Result<PathBuf> {
    let dir = configured
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            user_home
                .join(".oxcatalyst")
                .join("research")
                .join("herdr-crew")
        });
    if let Some(path_var) = path_var {
        let clone = normalized(&dir);
        let nested = format!("{clone}\\");
        let on_path = std::env::split_paths(path_var).any(|entry| {
            let entry = normalized(&entry);
            entry == clone || entry.starts_with(&nested)
        });
        if on_path {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "research clone {} must not be on PATH (a PATH entry is the clone or inside it); set {CLONE_ENV} to another folder",
                    dir.display()
                ),
            ));
        }
    }
    Ok(dir)
}

fn normalized(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Clones herdr-crew into the research folder, or fast-forwards an existing clone.
pub fn fetch(clone: &Path) -> io::Result<()> {
    let status = if clone.join(".git").exists() {
        Command::new("git")
            .arg("-C")
            .arg(clone)
            .args(["pull", "--ff-only", "--quiet"])
            .status()?
    } else {
        if let Some(parent) = clone.parent() {
            fs::create_dir_all(parent)?;
        }
        Command::new("git")
            .args(["clone", "--depth", "1", "--quiet", UPSTREAM_URL])
            .arg(clone)
            .status()?
    };
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "git could not update the herdr-crew research clone at {}",
            clone.display()
        )))
    }
}

/// The update step: fetch the research clone, then track it.
pub fn refresh(root: &Path, clone: &Path) -> io::Result<Vec<String>> {
    fetch(clone)?;
    track(clone, &root.join(SNAPSHOT_PATH))
}
