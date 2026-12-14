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
 * A configured path that does not exist is "stale" when an Oxide install is present (restart fixes it),
 * otherwise "missing".
 */
export function readShellFacts(env = process.env, exists = existsSync, home = homedir()) {
  const path = env.CLAUDE_CODE_GIT_BASH_PATH;
  if (typeof path !== "string" || !path.trim()) return undefined;
  if (!exists(path)) return { kind: installPresent(home, exists) ? "stale" : "missing" };
  if (/[\\/]\.oxide[\\/]oxide[\\/](bash|sh)\.exe$/i.test(path)) return { kind: "oxide" };
  const match = /[\\/]\.oxide[\\/]releases[\\/]([^\\/]+)[\\/]/i.exec(path);
  return match ? { kind: "oxide", release: match[1] } : { kind: "other" };
}

/** Path of the Oxide install record: ~\.oxide\install.json. */
export function installFile(home = homedir()) {
  return join(home, ".oxide", "install.json");
}

function installPresent(home, exists) {
  try {
    return exists(installFile(home));
  } catch {
    return false;
  }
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
