/**
 * Shell facts: which bash Claude Code runs (from CLAUDE_CODE_GIT_BASH_PATH) and how many Bash
 * versus PowerShell tool calls this session made (a state file the shell-usage hook writes).
 * Never throws: a missing fact is undefined.
 */
import { existsSync, readFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { isNumber } from "./format.mjs";

/**
 * { kind: "oxide", release } for a path under .oxide\releases\<release>\, { kind: "other" } for any other path.
 * A configured path that no longer exists is { kind: "stale" } when an Oxide install is present (the
 * running Claude Code inherited a deleted release folder; a restart fixes it) and { kind: "missing" }
 * when there is no Oxide shell at all.
 */
export function readShellFacts(env = process.env, exists = existsSync, { home = homedir(), readText = (p) => readFileSync(p, "utf8") } = {}) {
  const path = env.CLAUDE_CODE_GIT_BASH_PATH;
  if (typeof path !== "string" || !path.trim()) return undefined;
  if (!exists(path)) return oxideInstalled(home, exists, readText) ? { kind: "stale" } : { kind: "missing" };
  if (/[\\/]\.oxide[\\/]oxide[\\/](bash|sh)\.exe$/i.test(path)) return { kind: "oxide" };
  const match = /[\\/]\.oxide[\\/]releases[\\/]([^\\/]+)[\\/]/i.exec(path);
  return match ? { kind: "oxide", release: match[1] } : { kind: "other" };
}

/** True when ~/.oxide/oxide/bash.exe or the active release in ~/.oxide/install.json has a bin/bash.exe. */
function oxideInstalled(home, exists, readText) {
  try {
    if (exists(join(home, ".oxide", "oxide", "bash.exe"))) return true;
    const active = JSON.parse(readText(installFile(home)))?.active?.id;
    return typeof active === "string" && /^[\w.-]+$/.test(active) && exists(join(home, ".oxide", "releases", active, "bin", "bash.exe"));
  } catch {
    return false;
  }
}

/** Path of the Oxide install record: ~\\.oxide\\install.json. */
export function installFile(home = homedir()) {
  return join(home, ".oxide", "install.json");
}

/** The active Oxide release from install.json, shortened to 8 characters ("oxide-be9d8e64..." -> "be9d8e64"). */
export function readInstallRelease(home = homedir(), exists = existsSync) {
  try {
    if (!exists(installFile(home))) return undefined;
    const id = JSON.parse(readFileSync(installFile(home), "utf8"))?.active?.id;
    if (typeof id !== "string") return undefined;
    const release = id.replace(/^oxide-/, "").slice(0, 8);
    return release || undefined;
  } catch {
    return undefined;
  }
}

/** Same file name the shell-usage hook writes: oxcatalyst-shell-usage-<session>.json in the temp dir. */
export function toolUsageFile(sessionId, dir = tmpdir()) {
  const safe = String(sessionId).replace(/[^A-Za-z0-9_-]/g, "_");
  return join(dir, `oxcatalyst-shell-usage-${safe}.json`);
}

export function readToolFacts(sessionId, dir = tmpdir()) {
  if (typeof sessionId !== "string" || !sessionId) return undefined;
  try {
    const value = JSON.parse(readFileSync(toolUsageFile(sessionId, dir), "utf8"));
    const bash = isNumber(value?.bash) ? value.bash : 0;
    const powershell = isNumber(value?.powershell) ? value.powershell : 0;
    return { bash, powershell };
  } catch {
    return undefined;
  }
}
