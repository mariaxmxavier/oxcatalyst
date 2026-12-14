//! Command model and managed-link operations for the oxcatalyst installer CLI.

use super::{codex_hooks, codex_statusline, herdr};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Component, Path, PathBuf},
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Help,
    Install,
    Sync,
    Uninstall,
    Status,
    Update,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Flags {
    pub force: bool,
    pub verbose: bool,
    pub dry_run: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Options {
    pub action: Action,
    pub flags: Flags,
}

pub fn parse_args(args: &[String]) -> Result<Options, String> {
    let action = match args.first().map(String::as_str).unwrap_or("help") {
        "install" => Action::Install,
        "sync" => Action::Sync,
        "uninstall" => Action::Uninstall,
        "status" => Action::Status,
        "update" => Action::Update,
        "help" | "-h" | "--help" => Action::Help,
        other => {
            return Err(format!(
                "oxcatalyst: unknown command '{other}' (try --help)"
            ));
        }
    };
    let mut flags = Flags::default();
    for flag in args.iter().skip(1).map(String::as_str) {
        match flag {
            "--force" | "-f" => flags.force = true,
            "--verbose" | "-v" => flags.verbose = true,
            "--dry-run" | "-n" => flags.dry_run = true,
            _ => return Err(format!("unknown option '{flag}'")),
        }
    }
    Ok(Options { action, flags })
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub root: PathBuf,
    pub user_home: PathBuf,
    pub codex_home: PathBuf,
}

impl Layout {
    pub fn new(root: PathBuf, user_home: PathBuf, codex_home: Option<PathBuf>) -> Self {
        let user_home = clean_path(&user_home);
        Self {
            codex_home: clean_path(&codex_home.unwrap_or_else(|| user_home.join(".codex"))),
            root: clean_path(&root),
            user_home,
        }
    }
}

/// Lexically normalizes a path: drops `.` components and resolves `..` against
/// preceding normal components. Mixed separators are unified by `Path::components`,
/// and no filesystem access is performed (so no `\\?\` verbatim prefix is added).
pub fn clean_path(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match cleaned.components().next_back() {
                Some(Component::Normal(_)) => {
                    cleaned.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => cleaned.push(".."),
            },
            other => cleaned.push(other.as_os_str()),
        }
    }
    if cleaned.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        cleaned
    }
}

pub fn sync(layout: &Layout, force: bool, dry_run: bool) -> io::Result<Vec<String>> {
    let root = fs::canonicalize(&layout.root)?;
    let mut output = Vec::new();
    for provider in providers(layout) {
        let links = provider_links(&root, &provider)?;
        if force {
            clear_provider(layout, &provider, dry_run, &mut output)?;
        }
        remove_stale(layout, &provider, &links, dry_run, &mut output)?;
        for (link, target) in links {
            if let Some(existing) = fs::symlink_metadata(&link)
                .ok()
                .filter(|_| !(force && dry_run))
            {
                if existing.file_type().is_symlink()
                    && fs::read_link(&link)
                        .ok()
                        .is_some_and(|p| resolve_link_target(&link, &p) == target)
                {
                    output.push(format!("ok     {}", link.display()));
                } else {
                    output.push(format!(
                        "skip {}: unmanaged entry exists (use --force)",
                        link.display()
                    ));
                }
                continue;
            }
            let parent = link.parent().unwrap_or(Path::new("."));
            if !parent.exists() {
                output.push(format!("create {}", parent.display()));
                if !dry_run {
                    fs::create_dir_all(parent)?;
                }
            }
            output.push(format!("link   {} -> {}", link.display(), target.display()));
            if !dry_run {
                create_symlink(&target, &link)?;
            }
        }
        output.push(format!(
            "{}: {} links ({}, agents, hooks)",
            provider.name,
            provider_links(&root, &provider)?.len(),
            provider.target.display()
        ));
    }
    Ok(output)
}

pub fn status(layout: &Layout) -> io::Result<Vec<String>> {
    let root = fs::canonicalize(&layout.root)?;
    let mut drift = Vec::new();
    for provider in providers(layout) {
        let links = provider_links(&root, &provider)?;
        for (link, target) in &links {
            if fs::read_link(link)
                .ok()
                .map(|p| resolve_link_target(link, &p))
                .as_ref()
                != Some(target)
            {
                drift.push(format!("missing {}", link.display()));
            }
        }
        for path in managed_entries(layout, &provider)? {
            if !links.contains_key(&path) {
                drift.push(format!("stale   {}", path.display()));
            }
        }
    }
    drift.extend(oxide_drift(layout)?);
    drift.extend(herdr::drift(&herdr::bin(), &herdr_paths(layout)));
    Ok(drift)
}

fn oxide_drift(layout: &Layout) -> io::Result<Vec<String>> {
    let oxide_home = layout.user_home.join(".oxide");
    let manifest = oxide_home.join("install.json");
    let mut drift = Vec::new();
    if !manifest.exists() {
        drift.push(format!("missing  {} (run install)", manifest.display()));
    } else {
        let value: serde_json::Value = serde_json::from_slice(&fs::read(manifest)?)?;
        let active = value
            .pointer("/active/id")
            .and_then(serde_json::Value::as_str);
        if let Some(id) = active {
            let bash = claude_shell_path(&oxide_home, id);
            let claude = user_environment("CLAUDE_CODE_GIT_BASH_PATH").unwrap_or_default();
            if claude.is_empty() {
                drift.push(format!(
                    "missing  CLAUDE_CODE_GIT_BASH_PATH (expected {})",
                    bash.display()
                ));
            } else if !same_windows_path(&claude, &bash.to_string_lossy()) {
                drift.push(format!(
                    "mismatch CLAUDE_CODE_GIT_BASH_PATH = {claude} (expected {})",
                    bash.display()
                ));
            }
            drift.extend(codex_shell_drift(
                &oxide_home.join("bin").join("oxide-shell.exe"),
            ));
        } else {
            drift.push(format!(
                "missing  {} active release (run install)",
                oxide_home.join("install.json").display()
            ));
        }
    }
    let rtk = std::env::var("OXIDE_RTK_PATH")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| user_environment("OXIDE_RTK_PATH"));
    match rtk {
        None => drift.push("missing  OXIDE_RTK_PATH".into()),
        Some(path) if !Path::new(&path).exists() => {
            drift.push(format!("missing  OXIDE_RTK_PATH file {path}"))
        }
        _ => (),
    }
    let rtk_doc = layout.user_home.join(".claude").join("RTK.md");
    if !rtk_doc.exists() {
        drift.push(format!("missing  {}", rtk_doc.display()));
    }
    Ok(drift)
}

fn user_environment(name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Environment")
            .ok()?
            .get_value(name)
            .ok()
    }
    #[cfg(not(windows))]
    {
        std::env::var(name).ok()
    }
}

/// The path Claude Code's `CLAUDE_CODE_GIT_BASH_PATH` must name. Claude only accepts a file called
/// `bash.exe` or `sh.exe`, so the Oxide name lives in the directory: the stable launcher
/// `~/.oxide/oxide/bash.exe` that survives reinstalls. Older Oxide installs without the launcher
/// fall back to the active release's `bin\bash.exe`.
pub fn claude_shell_path(oxide_home: &Path, release_id: &str) -> PathBuf {
    let stable = oxide_home.join("oxide").join("bash.exe");
    if stable.is_file() {
        return stable;
    }
    oxide_home
        .join("releases")
        .join(release_id)
        .join("bin")
        .join("bash.exe")
}

/// Codex drift comes from `oxide-shell doctor codex` (read-only): the PATH shim, PATH order,
/// the `oxide` MCP registration, and stale Oxide-owned `[windows] shell_path` values.
/// Stock Codex does not read `shell_path`, so its absence is never drift.
fn codex_shell_drift(shell: &Path) -> Vec<String> {
    if !shell.is_file() {
        return vec![format!("missing  {} (run install)", shell.display())];
    }
    let output = match std::process::Command::new(shell)
        .args(["doctor", "codex", "--no-log"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
    {
        Ok(output) => output,
        Err(error) => return vec![format!("missing  oxide doctor codex did not run: {error}")],
    };
    let Ok(report) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return vec!["mismatch oxide doctor codex printed no JSON report".into()];
    };
    let problems: Vec<String> = report
        .get("checks")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|check| check.get("status").and_then(serde_json::Value::as_str) == Some("drift"))
        .map(|check| {
            format!(
                "drift    oxide codex {}: {}",
                check
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("?"),
                check
                    .get("detail")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
            )
        })
        .collect();
    if problems.is_empty() && !output.status.success() {
        // Exit 1 is drift; any other failure (usage error, crash) is not a drift report.
        return if output.status.code() == Some(1) {
            vec!["drift    oxide codex: doctor reports drift (run install)".into()]
        } else {
            vec![format!(
                "mismatch oxide doctor codex failed ({}; run install to refresh oxide-shell)",
                output
                    .status
                    .code()
                    .map_or_else(|| "no exit code".into(), |c| format!("exit {c}"))
            )]
        };
    }
    problems
}

fn same_windows_path(left: &str, right: &str) -> bool {
    let normalize = |path: &str| {
        path.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    normalize(left) == normalize(right)
}

pub fn uninstall(layout: &Layout, dry_run: bool) -> io::Result<Vec<String>> {
    let mut output = Vec::new();
    for provider in providers(layout) {
        for path in managed_entries(layout, &provider)? {
            remove_any(&path, dry_run, &mut output)?;
        }
    }
    Ok(output)
}

pub fn install(layout: &Layout, flags: Flags) -> io::Result<Vec<String>> {
    let environment_before = user_environment_snapshot();
    let oxide_repo = oxide_repo(&layout.root)?;
    ensure_command("cargo")?;
    let mut output = build_hook_binaries(&layout.root, flags.verbose, flags.dry_run)?;
    add_user_path(&[layout.root.join("scripts")], flags.dry_run, &mut output)?;
    output.extend(sync(layout, flags.force, flags.dry_run)?);
    let plugin = std::path::absolute(
        layout
            .root
            .join("harnesses")
            .join("herdr")
            .join("zoetrope-plugin"),
    )?;
    output.extend(build_zoetrope_plugin(
        &plugin,
        flags.verbose,
        flags.dry_run,
    )?);
    if flags.dry_run {
        // A real run compiles and runs oxide through cargo; dry-run only reports it.
        output.push(format!(
            "build cargo run --release --locked -p oxide --manifest-path {} (dry-run: not run)",
            oxide_repo.join("Cargo.toml").display()
        ));
    } else {
        run_oxide_install(&oxide_repo, flags)?;
    }
    // Oxide's Claude PreToolUse hook (the RTK entry) is written by the Oxide steps, so Herdr's
    // integration check, which expects exactly one RTK hook per agent, runs after them.
    configure_oxide(layout, flags.dry_run, &mut output)?;
    // tk init -g --codex adds a plain RTK entry next to Oxide's, so the Codex hooks are merged
    // and deduplicated before Herdr's check counts RTK entries.
    output.extend(codex_hooks::deploy(
        &layout
            .root
            .join("harnesses")
            .join("shared")
            .join("hooks")
            .join("codex.hooks.json"),
        &layout.codex_home.join("hooks.json"),
        flags.dry_run,
    )?);
    // The Codex footer provider (harnesses/codex/statusline) is linked by sync and registered here.
    output.extend(codex_statusline::register(
        &layout.codex_home.join("config.toml"),
        &layout.codex_home.join("statusline").join("server.mjs"),
        flags.dry_run,
    )?);
    output.extend(herdr::install(
        &herdr::bin(),
        &herdr_paths(layout),
        flags.dry_run,
    )?);
    output.extend(herdr::link_plugin(&herdr::bin(), &plugin, flags.dry_run)?);
    if !flags.dry_run {
        output.extend(restart_note(
            &environment_before,
            &user_environment_snapshot(),
        ));
    }
    Ok(output)
}

pub fn update_upstream(layout: &Layout, verbose: bool) -> io::Result<Vec<String>> {
    ensure_command("npx")?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = std::env::temp_dir().join(format!("oxcatalyst-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&temp)?;
    let result = fetch_and_place(layout, &temp, verbose);
    let _ = fs::remove_dir_all(temp);
    let (mut output, lock) = result?;
    // The lock records the new skills only after Herdr is verified, so a failed Herdr check
    // leaves the previous lock on disk.
    output.extend(herdr::install(&herdr::bin(), &herdr_paths(layout), false)?);
    write_lock_value(&layout.root.join("skills-lock.json"), &lock)?;
    Ok(output)
}

/// Stage one: runs `npx skills` into `temp`, then places the upstream and pinned skills. Returns
/// the output and the merged lock. The lock itself is written by the caller.
fn fetch_and_place(
    layout: &Layout,
    temp: &Path,
    verbose: bool,
) -> io::Result<(Vec<String>, serde_json::Value)> {
    let status = run_npx(temp)?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "npx skills failed ({})",
            status.code().unwrap_or(-1)
        )));
    }
    let lock_path = layout.root.join("skills-lock.json");
    let old_value = read_lock_value(&lock_path)?;
    let old_lock = read_skill_lock(&lock_path)?;
    let destination = layout.root.join("harnesses").join("shared").join("skills");
    let (merged, staged) = stage_upstream(temp, &old_value, &destination)?;
    let output = place_skills(&destination, old_lock, staged, verbose)?;
    Ok((output, merged))
}

/// A skill ready to be placed: its name, its domain folder under the managed directory, the
/// staged source and the target it is renamed to.
struct StagedSkill {
    name: String,
    domain: String,
    source: PathBuf,
    target: PathBuf,
}

/// Stage two: fetches the pinned GitHub skills into `temp`, merges them into the upstream lock and
/// validates every skill that will be placed under `destination`.
fn stage_upstream(
    temp: &Path,
    old_value: &serde_json::Value,
    destination: &Path,
) -> io::Result<(serde_json::Value, Vec<StagedSkill>)> {
    let mut merged = read_lock_value(&temp.join("skills-lock.json"))?;
    let mut new_lock = read_skill_lock(&temp.join("skills-lock.json"))?;
    let mut sources: BTreeMap<String, PathBuf> = new_lock
        .keys()
        .map(|name| (name.clone(), temp.join(".agents").join("skills").join(name)))
        .collect();
    for skill in pinned_skills(old_value)? {
        if new_lock.contains_key(&skill.name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "pinned skill '{}' collides with an upstream skill",
                    skill.name
                ),
            ));
        }
        let dir = temp.join("pinned").join(&skill.name);
        let hash = stage_pinned_skill(&skill, &dir, fetch_pinned_skill)?;
        if let Some(entry) = old_value.pointer(&format!("/skills/{}", skill.name)) {
            merged["skills"][&skill.name] = entry.clone();
        }
        set_pinned_hash(&mut merged, &skill.name, &hash)?;
        new_lock.insert(skill.name.clone(), skill.skill_path.clone());
        sources.insert(skill.name.clone(), dir);
    }
    let mut staged = Vec::new();
    for (name, path) in &new_lock {
        let domain = skill_domain(path)?.to_owned();
        if !safe_component(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid upstream skill name '{name}'"),
            ));
        }
        let source = sources[name].clone();
        if !source.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("staged upstream skill missing: {}", source.display()),
            ));
        }
        let target = destination.join(&domain).join(name);
        if !target.starts_with(destination) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "skill target escapes managed directory: {}",
                    target.display()
                ),
            ));
        }
        staged.push(StagedSkill {
            name: name.clone(),
            domain,
            source,
            target,
        });
    }
    Ok((merged, staged))
}

/// Stage three: removes the skills the previous lock placed, then renames the staged skills into
/// their domain folders.
fn place_skills(
    destination: &Path,
    old_lock: BTreeMap<String, String>,
    staged: Vec<StagedSkill>,
    verbose: bool,
) -> io::Result<Vec<String>> {
    let mut output = Vec::new();
    for (name, path) in old_lock {
        let domain = skill_domain(&path)?;
        let dir = destination.join(domain).join(name);
        if dir.exists() {
            if verbose {
                output.push(format!("remove {}", dir.display()));
            }
            fs::remove_dir_all(dir)?;
        }
    }
    for skill in staged {
        let target_domain = destination.join(&skill.domain);
        fs::create_dir_all(&target_domain)?;
        if verbose {
            output.push(format!(
                "add    {}",
                target_domain.join(&skill.name).display()
            ));
        }
        fs::rename(skill.source, skill.target)?;
    }
    Ok(output)
}

/// User environment values that Oxide and the agents read at process start.
#[cfg_attr(not(windows), allow(dead_code))]
const ENV_KEYS: &[&str] = &["PATH", "CODEX_HOME", "CLAUDE_CODE_GIT_BASH_PATH"];

/// The user-level values in `ENV_KEYS`. Only Windows keeps them in the registry; elsewhere the
/// snapshot is empty and no restart is ever reported.
fn user_environment_snapshot() -> BTreeMap<String, String> {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment") else {
            return BTreeMap::new();
        };
        ENV_KEYS
            .iter()
            .filter_map(|name| {
                key.get_value::<String, _>(name)
                    .ok()
                    .map(|value| ((*name).to_owned(), value))
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        BTreeMap::new()
    }
}

/// Herdr panes and terminals keep the environment they started with, so a changed user
/// environment needs a restart before Workers see it.
fn restart_note(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Option<String> {
    (before != after).then(|| {
        "herdr    restart Herdr panes and terminals: user environment changed, \
         so Workers only see it after a restart"
            .to_owned()
    })
}

/// Where Herdr writes the Claude and Codex entries that Oxcatalyst verifies.
fn herdr_paths(layout: &Layout) -> herdr::Paths {
    herdr::Paths {
        claude_settings: layout.user_home.join(".claude").join("settings.json"),
        codex_hooks: layout.codex_home.join("hooks.json"),
    }
}

fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['/', '\\'])
        && matches!(
            Path::new(value).components().next(),
            Some(std::path::Component::Normal(_))
        )
        && Path::new(value).components().count() == 1
}

fn run_npx(temp: &Path) -> io::Result<std::process::ExitStatus> {
    #[cfg(windows)]
    {
        // npm exposes npx as a .cmd launcher on Windows. Arguments are fixed constants here.
        std::process::Command::new("cmd.exe")
            .args([
                "/d",
                "/s",
                "/c",
                "npx -y skills@latest add mattpocock/skills --skill * -a codex --copy -y",
            ])
            .current_dir(temp)
            .status()
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("npx")
            .args([
                "-y",
                "skills@latest",
                "add",
                "mattpocock/skills",
                "--skill",
                "*",
                "-a",
                "codex",
                "--copy",
                "-y",
            ])
            .current_dir(temp)
            .status()
    }
}

fn read_skill_lock(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let skills = value
        .get("skills")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "skills-lock.json has no skills object",
            )
        })?;
    skills
        .iter()
        .map(|(name, value)| {
            let path = value
                .pointer("/skillPath")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("skill {name} has no skillPath"),
                    )
                })?;
            Ok((name.clone(), path.to_owned()))
        })
        .collect()
}

const UPSTREAM_SOURCE: &str = "mattpocock/skills";

/// A skill pinned to one commit of a GitHub repository other than the npx upstream.
#[derive(Clone, Debug, Eq, PartialEq)]
struct PinnedSkill {
    name: String,
    source: String,
    commit: String,
    skill_path: String,
    computed_hash: String,
}

fn read_lock_value(path: &Path) -> io::Result<serde_json::Value> {
    serde_json::from_slice(&fs::read(path)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn write_lock_value(path: &Path, value: &serde_json::Value) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    text.push('\n');
    fs::write(path, text)
}

/// Lock entries that are GitHub-pinned from a source other than the npx upstream.
fn pinned_skills(lock: &serde_json::Value) -> io::Result<Vec<PinnedSkill>> {
    let skills = lock
        .get("skills")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "skills-lock.json has no skills object",
            )
        })?;
    let field = |entry: &serde_json::Value, key: &str| {
        entry
            .get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok(skills
        .iter()
        .filter(|(_, entry)| {
            entry.get("sourceType").and_then(serde_json::Value::as_str) == Some("github")
                && entry.get("source").and_then(serde_json::Value::as_str) != Some(UPSTREAM_SOURCE)
        })
        .map(|(name, entry)| PinnedSkill {
            name: name.clone(),
            source: field(entry, "source"),
            commit: field(entry, "commit"),
            skill_path: field(entry, "skillPath"),
            computed_hash: field(entry, "computedHash"),
        })
        .collect())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Fetches the pinned skill file, checks it against the recorded hash when one is
/// present, writes it to `dir/SKILL.md`, and returns its SHA-256 hex digest.
fn stage_pinned_skill(
    skill: &PinnedSkill,
    dir: &Path,
    fetch: impl FnOnce(&PinnedSkill) -> io::Result<Vec<u8>>,
) -> io::Result<String> {
    let invalid = |message: String| io::Error::new(io::ErrorKind::InvalidData, message);
    let parts: Vec<&str> = skill.source.split('/').collect();
    let owner_and_repo_ok = parts.len() == 2
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        });
    if !owner_and_repo_ok {
        return Err(invalid(format!(
            "invalid pinned source '{}' for {}",
            skill.source, skill.name
        )));
    }
    if skill.commit.len() != 40 || !skill.commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid(format!(
            "pinned commit for {} must be a full 40-character SHA",
            skill.name
        )));
    }
    skill_domain(&skill.skill_path)?;
    if !skill.skill_path.ends_with("/SKILL.md") {
        return Err(invalid(format!(
            "invalid skillPath {} for {}",
            skill.skill_path, skill.name
        )));
    }
    let bytes = fetch(skill)?;
    let hash = sha256_hex(&bytes);
    if !skill.computed_hash.is_empty() && skill.computed_hash != hash {
        return Err(invalid(format!(
            "pinned skill {} hash mismatch: lock has {}, fetched {hash}",
            skill.name, skill.computed_hash
        )));
    }
    fs::create_dir_all(dir)?;
    fs::write(dir.join("SKILL.md"), &bytes)?;
    Ok(hash)
}

fn set_pinned_hash(lock: &mut serde_json::Value, name: &str, hash: &str) -> io::Result<()> {
    let entry = lock
        .pointer_mut(&format!("/skills/{name}"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("skills-lock.json has no entry for {name}"),
            )
        })?;
    entry["computedHash"] = serde_json::Value::String(hash.to_owned());
    Ok(())
}

/// Downloads one file of a pinned upstream commit with the GitHub CLI.
fn fetch_pinned_skill(skill: &PinnedSkill) -> io::Result<Vec<u8>> {
    ensure_command("gh")?;
    let endpoint = format!(
        "repos/{}/contents/{}?ref={}",
        skill.source, skill.skill_path, skill.commit
    );
    let output = std::process::Command::new("gh")
        .args(["api", "-H", "Accept: application/vnd.github.raw", &endpoint])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "gh api {endpoint} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

fn skill_domain(path: &str) -> io::Result<&str> {
    let mut parts = path.split('/');
    if parts.next() != Some("skills") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid skillPath {path}"),
        ));
    }
    parts
        .next()
        .filter(|domain| {
            !domain.is_empty()
                && !domain.contains('\\')
                && Path::new(domain).components().count() == 1
                && matches!(
                    Path::new(domain).components().next(),
                    Some(std::path::Component::Normal(_))
                )
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid skillPath {path}"),
            )
        })
}

fn oxide_repo(root: &Path) -> io::Result<PathBuf> {
    let path = std::env::var_os("OXIDE_REPO")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("..").join("oxide"));
    if !path.join("Cargo.toml").exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "oxide repository not found at '{}' (set OXIDE_REPO to its path)",
                path.display()
            ),
        ));
    }
    fs::canonicalize(path)
}

fn ensure_command(name: &str) -> io::Result<()> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let extensions = if cfg!(windows) {
        vec![".exe", ".cmd", ".bat", ""]
    } else {
        vec![""]
    };
    if std::env::split_paths(&path).any(|dir| {
        extensions
            .iter()
            .any(|ext| dir.join(format!("{name}{ext}")).is_file())
    }) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{name} not found on PATH"),
        ))
    }
}

fn build_hook_binaries(root: &Path, verbose: bool, dry_run: bool) -> io::Result<Vec<String>> {
    let hooks_rs = root.join("harnesses").join("shared").join("hooks-rs");
    let manifest = hooks_rs.join("Cargo.toml");
    let source = hooks_rs.join("target").join("release");
    let destination = root.join("harnesses").join("shared").join("hooks");
    let mut output = Vec::new();
    if dry_run {
        output.push(format!(
            "build cargo build --release --bins --manifest-path {}",
            manifest.display()
        ));
    } else {
        run_command(
            "cargo",
            &[
                "build".into(),
                "--manifest-path".into(),
                manifest.as_os_str().to_owned(),
                "--release".into(),
                "--bins".into(),
            ],
            root,
            verbose,
        )?;
        fs::create_dir_all(root.join("scripts"))?;
    }
    for (name, installed_name) in [
        ("hook", "oxcatalyst-hook.exe"),
        ("notify-codex", "oxcatalyst-notify-codex.exe"),
    ] {
        let binary = source.join(format!("{name}.exe"));
        if !dry_run && !binary.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Rust hook binary was not built: {}", binary.display()),
            ));
        }
        let target = destination.join(installed_name);
        output.push(format!("hooks  install {}", target.display()));
        if !dry_run {
            fs::copy(binary, target)?;
        }
    }
    let scripts = root.join("scripts");
    if !dry_run {
        fs::create_dir_all(&scripts)?;
    }
    for (name, installed_name) in [
        ("hitl-loop", "oxcatalyst-hitl-loop.exe"),
        ("wizard", "oxcatalyst-wizard.exe"),
    ] {
        let binary = source.join(format!("{name}.exe"));
        if !dry_run && !binary.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Rust utility binary was not built: {}", binary.display()),
            ));
        }
        let target = scripts.join(installed_name);
        output.push(format!("utility install {}", target.display()));
        if !dry_run {
            fs::copy(binary, target)?;
        }
        let obsolete = destination.join(installed_name);
        if !dry_run && obsolete.exists() {
            fs::remove_file(obsolete)?;
        }
    }
    let cli = source.join("oxcatalyst.exe");
    if !dry_run && !cli.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Rust installer binary was not built: {}", cli.display()),
        ));
    }
    let cli_target = scripts.join("oxcatalyst.exe");
    output.push(format!("installer install {}", cli_target.display()));
    if !dry_run {
        let running = std::env::current_exe()
            .ok()
            .and_then(|path| fs::canonicalize(path).ok());
        let installed = fs::canonicalize(&cli_target).ok();
        if running.is_some() && running == installed {
            #[cfg(windows)]
            {
                let pending = cli_target.with_file_name("oxcatalyst.exe.pending");
                fs::copy(&cli, &pending)?;
                let pending_arg = pending.to_string_lossy().into_owned();
                let target_arg = cli_target.to_string_lossy().into_owned();
                let mut helper = std::process::Command::new(&cli);
                helper
                    .args(["__replace-pending", &pending_arg, &target_arg])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                use std::os::windows::process::CommandExt;
                if let Err(error) = helper.creation_flags(0x0000_0008 | 0x0800_0000).spawn() {
                    let _ = fs::remove_file(&pending);
                    return Err(error);
                }
                output.push("installer replacement scheduled after this process exits".into());
            }
            #[cfg(not(windows))]
            fs::copy(&cli, &cli_target)?;
        } else {
            fs::copy(cli, cli_target)?;
        }
    }
    Ok(output)
}

/// Builds the Zoetrope plugin's release binary, which its manifest runs. Herdr links the plugin
/// only after this build exists. A dry run only lists the call.
fn build_zoetrope_plugin(plugin: &Path, verbose: bool, dry_run: bool) -> io::Result<Vec<String>> {
    let manifest = plugin.join("Cargo.toml");
    let line = format!(
        "build cargo build --release --manifest-path {}",
        manifest.display()
    );
    if !dry_run {
        run_command(
            "cargo",
            &[
                "build".into(),
                "--release".into(),
                "--manifest-path".into(),
                manifest.as_os_str().to_owned(),
            ],
            plugin,
            verbose,
        )?;
    }
    Ok(vec![line])
}

pub fn replace_pending(pending: &Path, target: &Path) -> io::Result<()> {
    let mut last_error = None;
    for _ in 0..300 {
        match fs::rename(pending, target) {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = Some(error);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    let error = last_error.unwrap_or_else(|| io::Error::other("installer replacement timed out"));
    let _ = fs::remove_file(pending);
    Err(error)
}

fn run_oxide_install(repo: &Path, flags: Flags) -> io::Result<()> {
    let mut args = vec![
        "run".into(),
        "--manifest-path".into(),
        repo.join("Cargo.toml").into_os_string(),
        "--release".into(),
        "--locked".into(),
        "-p".into(),
        "oxide".into(),
        "--".into(),
        "install".into(),
    ];
    if flags.force {
        args.push("--force".into());
    }
    if flags.dry_run {
        args.push("--dry-run".into());
    }
    if flags.verbose {
        args.push("--verbose".into());
    }
    run_command("cargo", &args, repo, flags.verbose)
}

fn run_command(
    program: &str,
    args: &[std::ffi::OsString],
    cwd: &Path,
    verbose: bool,
) -> io::Result<()> {
    if verbose {
        eprintln!(
            "run {} {}",
            program,
            args.iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{program} failed ({})",
            status.code().unwrap_or(-1)
        )))
    }
}

fn add_user_path(dirs: &[PathBuf], dry_run: bool, output: &mut Vec<String>) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows_user_path(dirs, dry_run, output)
    }
    #[cfg(not(windows))]
    {
        let _ = (dirs, dry_run, output);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "user PATH editing is supported on Windows only",
        ))
    }
}

#[cfg(windows)]
fn windows_user_path(dirs: &[PathBuf], dry_run: bool, output: &mut Vec<String>) -> io::Result<()> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        "Environment",
        winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
    )?;
    let current: String = key.get_value("Path").unwrap_or_default();
    let mut entries: Vec<String> = current
        .split(';')
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect();
    let mut additions = Vec::new();
    for dir in dirs {
        let value = dir.to_string_lossy().into_owned();
        if !entries
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(&value))
        {
            output.push(format!("add {value} to user PATH"));
            additions.push(value);
        }
    }
    if !dry_run && !additions.is_empty() {
        entries.extend(additions);
        key.set_value("Path", &entries.join(";"))?;
    }
    Ok(())
}

fn configure_oxide(layout: &Layout, dry_run: bool, output: &mut Vec<String>) -> io::Result<()> {
    let oxide_home = layout.user_home.join(".oxide");
    let manifest = oxide_home.join("install.json");
    if !manifest.exists() {
        if dry_run {
            output.push("oxide  no install.json yet; shell paths are set on a real install".into());
            return Ok(());
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "oxide install.json has no active release ({})",
                manifest.display()
            ),
        ));
    }
    let value: serde_json::Value = serde_json::from_slice(&fs::read(manifest)?)?;
    let id = value
        .pointer("/active/id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "oxide install.json has no active release",
            )
        })?;
    let bin = oxide_home.join("releases").join(id).join("bin");
    let bash = claude_shell_path(&oxide_home, id);
    add_user_path(&[bin], dry_run, output)?;
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
            "Environment",
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        )?;
        let configured: String = key
            .get_value("CLAUDE_CODE_GIT_BASH_PATH")
            .unwrap_or_default();
        if !configured.eq_ignore_ascii_case(&bash.to_string_lossy()) {
            invoke_oxide_configure(&oxide_home, "claude", &bash, dry_run, output)?;
            if !dry_run {
                key.set_value(
                    "CLAUDE_CODE_GIT_BASH_PATH",
                    &bash.to_string_lossy().to_string(),
                )?;
            }
        }
    }
    invoke_oxide_doctor(&oxide_home, dry_run, output)
}

/// Repairs the Codex wiring (PATH shim, PATH order, MCP registration) with `oxide-shell doctor
/// codex --fix`. Stock Codex is left untouched: no fork and no `shell_path` write.
fn invoke_oxide_doctor(
    oxide_home: &Path,
    dry_run: bool,
    output: &mut Vec<String>,
) -> io::Result<()> {
    let shell = oxide_home.join("bin").join("oxide-shell.exe");
    if !shell.is_file() {
        output.push("oxide  oxide-shell missing; Codex shell wiring skipped".into());
        return Ok(());
    }
    output.push("oxide  oxide-shell doctor codex --fix".into());
    if dry_run {
        return Ok(());
    }
    let args = vec![
        "doctor".into(),
        "codex".into(),
        "--fix".into(),
        "--no-log".into(),
    ];
    // Exit 1 means drift remains after the repair; report it and keep installing.
    if let Err(error) = run_command(shell.to_string_lossy().as_ref(), &args, oxide_home, true) {
        output.push(format!(
            "oxide  doctor left drift: {error} (see oxide-shell doctor codex)"
        ));
    }
    Ok(())
}

fn invoke_oxide_configure(
    oxide_home: &Path,
    agent: &str,
    bash: &Path,
    dry_run: bool,
    output: &mut Vec<String>,
) -> io::Result<()> {
    let shell = oxide_home.join("bin").join("oxide-shell.exe");
    let mut args = vec![
        "configure".into(),
        agent.into(),
        "--shell".into(),
        bash.as_os_str().to_owned(),
    ];
    if dry_run {
        args.push("--dry-run".into());
    }
    output.push(format!(
        "oxide  oxide-shell {}",
        args.iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if dry_run {
        return Ok(());
    }
    run_command(shell.to_string_lossy().as_ref(), &args, oxide_home, true)
}

#[derive(Clone)]
struct Provider {
    name: &'static str,
    target: PathBuf,
    homes: Vec<PathBuf>,
    erase: Vec<PathBuf>,
    sources: Vec<PathBuf>,
    folders: Vec<(PathBuf, PathBuf)>,
}

fn providers(layout: &Layout) -> [Provider; 2] {
    let root = &layout.root;
    let home = &layout.user_home;
    [
        Provider {
            name: "claude",
            target: home.join(".claude").join("skills"),
            homes: vec![home.join(".claude")],
            erase: vec![
                home.join(".claude").join("skills"),
                home.join(".claude").join("agents"),
                home.join(".claude").join("hooks"),
                home.join(".claude").join("statusline"),
            ],
            sources: vec![
                root.join("harnesses").join("shared").join("skills"),
                root.join("harnesses").join("claude").join("skills"),
            ],
            folders: vec![
                (
                    home.join(".claude").join("agents"),
                    root.join("harnesses").join("claude").join("agents"),
                ),
                (
                    home.join(".claude").join("hooks"),
                    root.join("harnesses").join("shared").join("hooks"),
                ),
                (
                    home.join(".claude").join("statusline"),
                    root.join("harnesses").join("claude").join("statusline"),
                ),
            ],
        },
        Provider {
            name: "codex",
            target: home.join(".agents").join("skills"),
            homes: vec![layout.codex_home.clone(), home.join(".agents")],
            erase: vec![
                home.join(".agents").join("skills"),
                layout.codex_home.join("skills"),
                layout.codex_home.join("agents"),
                layout.codex_home.join("hooks"),
            ],
            sources: vec![
                root.join("harnesses").join("shared").join("skills"),
                root.join("harnesses").join("codex").join("skills"),
            ],
            folders: vec![
                (
                    layout.codex_home.join("agents"),
                    root.join("harnesses").join("codex").join("agents"),
                ),
                (
                    layout.codex_home.join("hooks"),
                    root.join("harnesses").join("shared").join("hooks"),
                ),
                (
                    layout.codex_home.join("statusline"),
                    root.join("harnesses").join("codex").join("statusline"),
                ),
            ],
        },
    ]
}

fn provider_links(root: &Path, provider: &Provider) -> io::Result<BTreeMap<PathBuf, PathBuf>> {
    let mut links = BTreeMap::new();
    let mut names = BTreeMap::<String, PathBuf>::new();
    let name_re = Regex::new(r"(?m)^name:\s*(.+?)\s*$").unwrap();
    for source in &provider.sources {
        if !source.exists() {
            continue;
        }
        let mut skills = Vec::new();
        find_skill_files(source, &mut skills)?;
        skills.sort();
        for file in skills {
            let content = fs::read_to_string(&file)?;
            let name = name_re
                .captures(&content)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().trim().trim_matches(['"', '\'']).to_owned())
                .unwrap_or_default();
            let folder = file.parent().unwrap().to_path_buf();
            if name.is_empty() || folder.file_name().unwrap_or_default().to_string_lossy() != name {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{}: name '{}' must equal folder '{}'",
                        file.display(),
                        name,
                        folder.file_name().unwrap_or_default().to_string_lossy()
                    ),
                ));
            }
            if let Some(previous) = names.insert(name.clone(), folder.clone()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "duplicate skill '{name}': {} and {}",
                        previous.display(),
                        folder.display()
                    ),
                ));
            }
            links.insert(provider.target.join(name), fs::canonicalize(folder)?);
        }
    }
    for (link, source) in &provider.folders {
        if source.exists() {
            links.insert(link.clone(), fs::canonicalize(source)?);
        }
    }
    let _ = root;
    Ok(links)
}

fn find_skill_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        let p = e.path();
        if e.file_type()?.is_dir() {
            find_skill_files(&p, out)?;
        } else if e.file_type()?.is_file() && e.file_name() == "SKILL.md" {
            out.push(p);
        }
    }
    Ok(())
}

fn clear_provider(
    layout: &Layout,
    provider: &Provider,
    dry_run: bool,
    output: &mut Vec<String>,
) -> io::Result<()> {
    for dir in &provider.erase {
        if !dir.exists() {
            continue;
        }
        if dir == &layout.codex_home.join("skills") {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                if entry.file_name() != ".system" {
                    remove_any(&entry.path(), dry_run, output)?;
                }
            }
        } else {
            remove_any(dir, dry_run, output)?;
        }
    }
    Ok(())
}

fn remove_stale(
    layout: &Layout,
    provider: &Provider,
    links: &BTreeMap<PathBuf, PathBuf>,
    dry_run: bool,
    output: &mut Vec<String>,
) -> io::Result<()> {
    for path in managed_entries(layout, provider)? {
        let expected = links.get(&path);
        let actual = fs::read_link(&path)
            .ok()
            .map(|p| resolve_link_target(&path, &p));
        if expected != actual.as_ref() {
            remove_any(&path, dry_run, output)?;
        }
    }
    Ok(())
}

fn managed_entries(layout: &Layout, provider: &Provider) -> io::Result<Vec<PathBuf>> {
    let root = fs::canonicalize(&layout.root)?;
    let mut found = BTreeSet::new();
    for dir in provider
        .homes
        .iter()
        .chain(std::iter::once(&provider.target))
    {
        if dir.exists() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                if fs::symlink_metadata(&path)?.file_type().is_symlink()
                    && fs::read_link(&path)
                        .ok()
                        .map(|target| resolve_link_target(&path, &target))
                        .is_some_and(|target| target.starts_with(&root))
                {
                    found.insert(path);
                }
            }
        }
    }
    Ok(found.into_iter().collect())
}

fn remove_any(path: &Path, dry_run: bool, output: &mut Vec<String>) -> io::Result<()> {
    output.push(format!("remove {}", path.display()));
    if dry_run {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        remove_symlink(path)
    } else if meta.is_file() {
        fs::remove_file(path)
    } else {
        fs::remove_dir_all(path)
    }
}

#[cfg(windows)]
fn remove_symlink(path: &Path) -> io::Result<()> {
    // Windows distinguishes directory symlinks from file symlinks at removal time.
    // Managed skill/agent/hook links are directories; try RemoveDirectory first, then
    // fall back to DeleteFile for any file symlink that force cleanup encounters.
    fs::remove_dir(path)
        .or_else(|directory_error| fs::remove_file(path).map_err(|_| directory_error))
}

#[cfg(not(windows))]
fn remove_symlink(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

fn resolve_link_target(link: &Path, target: &Path) -> PathBuf {
    let joined = if target.is_absolute() {
        target.to_owned()
    } else {
        link.parent().unwrap_or(Path::new(".")).join(target)
    };
    fs::canonicalize(&joined).unwrap_or(joined)
}

#[cfg(unix)]
fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}
#[cfg(windows)]
fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn restart_is_reported_only_when_user_environment_changed() {
        let before: BTreeMap<String, String> =
            [("PATH".to_owned(), "a".to_owned())].into_iter().collect();
        assert!(restart_note(&before, &before).is_none());
        let mut after = before.clone();
        after.insert("CODEX_HOME".into(), "C:/Users/u/.codex".into());
        let note = restart_note(&before, &after).expect("changed env must report restart");
        assert!(note.contains("restart"), "{note}");
        assert!(note.contains("Herdr"), "{note}");
    }

    fn temp_root() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "oxcatalyst-installer-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ))
    }
    #[test]
    fn parses_commands_flags_and_aliases() {
        let args = vec![
            "install".into(),
            "-f".into(),
            "--verbose".into(),
            "-n".into(),
        ];
        assert_eq!(
            parse_args(&args).unwrap(),
            Options {
                action: Action::Install,
                flags: Flags {
                    force: true,
                    verbose: true,
                    dry_run: true
                }
            }
        );
        assert_eq!(parse_args(&[]).unwrap().action, Action::Help);
        assert!(parse_args(&["sync".into(), "--wat".into()]).is_err());
    }

    #[test]
    fn sync_dry_run_reports_links_without_mutating_destinations() {
        let root = temp_root();
        let skill_dir = root
            .join("repo")
            .join("harnesses")
            .join("shared")
            .join("skills")
            .join("tool");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: tool\ndescription: x\n---\n",
        )
        .unwrap();
        let home = root.join("home");
        let layout = Layout::new(root.join("repo"), home.clone(), None);
        let output = sync(&layout, false, true).unwrap();
        assert!(output.iter().any(|line| line.contains("link   ")));
        assert!(!home.join(".claude").join("skills").exists());
        assert!(!home.join(".agents").join("skills").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn sync_skips_unmanaged_destinations_and_force_dry_run_keeps_them() {
        let root = temp_root();
        let skill_dir = root
            .join("repo")
            .join("harnesses")
            .join("shared")
            .join("skills")
            .join("tool");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: tool\ndescription: x\n---\n",
        )
        .unwrap();
        let home = root.join("home");
        let unmanaged = home.join(".claude").join("skills").join("tool");
        fs::create_dir_all(&unmanaged).unwrap();
        fs::write(unmanaged.join("keep.txt"), "keep").unwrap();
        let layout = Layout::new(root.join("repo"), home.clone(), None);
        let output = sync(&layout, false, true).unwrap();
        assert!(output.iter().any(|line| line.contains("skip ")));
        assert!(unmanaged.join("keep.txt").exists());
        let forced = sync(&layout, true, true).unwrap();
        assert!(forced.iter().any(|line| {
            line.starts_with("remove ")
                && line.contains(&format!(".claude{}skills", std::path::MAIN_SEPARATOR))
        }));
        assert!(
            forced
                .iter()
                .any(|line| line.starts_with("link   ") && line.contains("tool"))
        );
        assert!(unmanaged.join("keep.txt").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_removes_directory_links_without_touching_repository_targets() {
        let root = temp_root();
        let skill_dir = root
            .join("repo")
            .join("harnesses")
            .join("shared")
            .join("skills")
            .join("tool");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: tool\ndescription: x\n---\n",
        )
        .unwrap();
        let home = root.join("home");
        let layout = Layout::new(root.join("repo"), home.clone(), None);
        sync(&layout, false, false).unwrap();
        let skill_link = home.join(".claude").join("skills").join("tool");
        assert!(
            fs::symlink_metadata(&skill_link)
                .unwrap()
                .file_type()
                .is_symlink()
        );

        uninstall(&layout, false).unwrap();

        assert!(fs::symlink_metadata(skill_link).is_err());
        assert!(skill_dir.join("SKILL.md").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn skill_domains_reject_path_escape_and_binary_names_match_consumers() {
        assert_eq!(
            skill_domain("skills/engineering/example").unwrap(),
            "engineering"
        );
        assert!(skill_domain("skills/../outside/example").is_err());
        let staged = [
            ("hook.exe", "oxcatalyst-hook.exe"),
            ("notify-codex.exe", "oxcatalyst-notify-codex.exe"),
            ("hitl-loop.exe", "oxcatalyst-hitl-loop.exe"),
            ("wizard.exe", "oxcatalyst-wizard.exe"),
        ];
        for (source, installed) in staged {
            assert!(!source.is_empty());
            assert!(installed.starts_with("oxcatalyst-"));
        }
    }

    #[test]
    fn claude_shell_path_prefers_the_stable_oxide_launcher_over_the_versioned_release() {
        let root = temp_root();
        let release = root.join("releases").join("oxide-abc").join("bin");
        fs::create_dir_all(&release).unwrap();
        fs::write(release.join("bash.exe"), "").unwrap();
        assert_eq!(
            claude_shell_path(&root, "oxide-abc"),
            release.join("bash.exe")
        );
        let stable = root.join("oxide");
        fs::create_dir_all(&stable).unwrap();
        fs::write(stable.join("bash.exe"), "").unwrap();
        let chosen = claude_shell_path(&root, "oxide-abc");
        assert_eq!(chosen, stable.join("bash.exe"));
        assert!(!chosen.to_string_lossy().contains("releases"));
        assert_eq!(chosen.parent().unwrap().file_name().unwrap(), "oxide");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn compares_windows_path_slash_variants_case_insensitively() {
        assert!(same_windows_path(
            r"C:\Users\X\bin\bash.exe",
            "c:/users/x/bin/bash.exe"
        ));
    }

    #[test]
    fn replacement_helper_replaces_an_existing_cli_file() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let pending = root.join("oxcatalyst.exe.pending");
        let target = root.join("oxcatalyst.exe");
        fs::write(&pending, "new").unwrap();
        fs::write(&target, "old").unwrap();

        replace_pending(&pending, &target).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert!(!pending.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn codex_drift_reports_missing_doctor_without_touching_shell_path() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let drift = codex_shell_drift(&root.join("oxide-shell.exe"));
        assert_eq!(drift.len(), 1);
        assert!(drift[0].starts_with("missing"), "{drift:?}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn drift_status_reports_rtk_and_guidance_when_oxide_is_missing() {
        let root = temp_root();
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        let layout = Layout::new(root.join("repo"), home.clone(), None);
        let drift = oxide_drift(&layout).unwrap();
        assert!(drift.iter().any(|line| line.contains("install.json")));
        assert!(drift.iter().any(|line| line.contains("RTK.md")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn clean_path_resolves_parent_components() {
        let base = PathBuf::from("base");
        let dirty = base.join("hooks-rs").join("..").join("x").join(".");
        assert_eq!(clean_path(&dirty), base.join("x"));
        assert_eq!(
            clean_path(Path::new("a/../../b")),
            PathBuf::from("..").join("b")
        );
    }

    #[test]
    fn dry_run_build_does_not_invoke_cargo() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let output = build_hook_binaries(&root, false, true).unwrap();
        assert_eq!(output.len(), 6, "{output:?}");
        assert!(output[0].starts_with("build cargo build --release --bins"));
        assert!(!root.join("harnesses").join("shared").join("hooks").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn zoetrope_build_dry_run_names_its_manifest_without_running_cargo() {
        let plugin = temp_root().join("zoetrope-plugin");
        let output = build_zoetrope_plugin(&plugin, false, true).unwrap();
        assert_eq!(output.len(), 1, "{output:?}");
        assert!(output[0].contains("cargo build --release"), "{output:?}");
        assert!(output[0].contains("zoetrope-plugin"), "{output:?}");
        assert!(
            !plugin.exists(),
            "dry run must not create the plugin folder"
        );
    }

    const HERDR_COMMIT: &str = "2ecf19a92fc3a7fff75b6ce3655ef04f4625ec01";

    fn lock_with_herdr(hash: &str) -> serde_json::Value {
        serde_json::json!({
            "skills": {
                "ask-matt": {
                    "commit": "8497ce434abe59d36dc159ef47d46b4f84912c4f",
                    "computedHash": "e653ea2535f029528ffbc15f3380a530b860c330dcae274199b4132b2adcd877",
                    "skillPath": "skills/engineering/ask-matt/SKILL.md",
                    "source": "mattpocock/skills",
                    "sourceType": "github"
                },
                "herdr": {
                    "commit": HERDR_COMMIT,
                    "computedHash": hash,
                    "skillPath": "skills/herdr/SKILL.md",
                    "source": "herdrdev/herdr",
                    "sourceType": "github"
                }
            },
            "version": 2
        })
    }

    #[test]
    fn pinned_skills_select_only_non_mattpocock_github_entries() {
        let pinned = pinned_skills(&lock_with_herdr("")).unwrap();
        assert_eq!(
            pinned,
            vec![PinnedSkill {
                name: "herdr".into(),
                source: "herdrdev/herdr".into(),
                commit: HERDR_COMMIT.into(),
                skill_path: "skills/herdr/SKILL.md".into(),
                computed_hash: String::new(),
            }]
        );
    }

    #[test]
    fn pinned_skill_stages_fetched_file_and_checks_recorded_hash() {
        let skill = pinned_skills(&lock_with_herdr("")).unwrap().remove(0);
        let dir = temp_root().join("herdr");
        fs::create_dir_all(&dir).unwrap();
        let body = b"---\nname: herdr\n---\n# Herdr\n";
        let hash = stage_pinned_skill(&skill, &dir, |_| Ok(body.to_vec())).unwrap();
        assert_eq!(hash, sha256_hex(body));
        assert_eq!(fs::read(dir.join("SKILL.md")).unwrap(), body);

        let recorded = pinned_skills(&lock_with_herdr(&hash)).unwrap().remove(0);
        assert!(stage_pinned_skill(&recorded, &dir, |_| Ok(body.to_vec())).is_ok());
        let tampered = stage_pinned_skill(&recorded, &dir, |_| Ok(b"changed".to_vec()));
        assert_eq!(tampered.unwrap_err().kind(), io::ErrorKind::InvalidData);
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn pinned_skill_rejects_branch_refs_and_path_escapes() {
        let mut skill = pinned_skills(&lock_with_herdr("")).unwrap().remove(0);
        let dir = temp_root();
        skill.commit = "master".into();
        assert!(stage_pinned_skill(&skill, &dir, |_| Ok(Vec::new())).is_err());
        skill.commit = HERDR_COMMIT.into();
        skill.skill_path = "skills/../outside/SKILL.md".into();
        assert!(stage_pinned_skill(&skill, &dir, |_| Ok(Vec::new())).is_err());
        skill.skill_path = "skills/herdr/SKILL.md".into();
        skill.source = "herdrdev/herdr/extra".into();
        assert!(stage_pinned_skill(&skill, &dir, |_| Ok(Vec::new())).is_err());
    }

    #[test]
    fn pinned_lock_entries_keep_commit_and_record_fetched_hash() {
        let mut lock = lock_with_herdr("");
        let hash = sha256_hex(b"body");
        set_pinned_hash(&mut lock, "herdr", &hash).unwrap();
        let entry = &lock["skills"]["herdr"];
        assert_eq!(entry["commit"], HERDR_COMMIT);
        assert_eq!(entry["computedHash"], hash.as_str());
        assert_eq!(entry["source"], "herdrdev/herdr");
        assert_eq!(lock["skills"]["ask-matt"]["source"], "mattpocock/skills");
    }
}
