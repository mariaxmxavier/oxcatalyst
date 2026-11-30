/**
 * Start the Xavier UI in its own window when an agent session starts, at most once.
 *
 * The UI is launched by scripts/xavier/start-xavier-ui.ps1 in the xavier-cli checkout. This module
 * never runs that script in the foreground: it asks PowerShell to open it in a new console window
 * and returns. Detection is by the console window title the script sets ("Xavier UI"), so a UI
 * started by hand is found too. A short-lived lock file covers the gap between a launch and its
 * window appearing, so two sessions starting together open one window.
 *
 * Environment:
 *   XAVIER_UI_AUTOSTART=0   opt out (also 'false', 'off', 'no')
 *   XAVIER_CLI_HOME         xavier-cli checkout; default: the sibling folder xavier-cli next to the dotfiles checkout
 *
 * ensureXavierUi never throws. Its status is one of: disabled, unsupported, missing, running,
 * pending, launching, failed.
 */
import { spawn as nodeSpawn, spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

export const WINDOW_TITLE = "Xavier UI";
export const LOCK_TTL_MS = 60_000;
const OPT_OUT = new Set(["0", "false", "off", "no"]);

// Sessions started inside an Orca terminal (Xavier workers included) already
// run under the UI host, so they never launch another UI.
export function insideOrcaTerminal(env = process.env) {
  return Boolean(env?.ORCA_TERMINAL_HANDLE || env?.ORCA_AGENT_SESSION_SPAWN_TOKEN);
}

export function autostartEnabled(env = process.env) {
  if (insideOrcaTerminal(env)) return false;
  return !OPT_OUT.has(String(env?.XAVIER_UI_AUTOSTART ?? "").trim().toLowerCase());
}

export function xavierHome(env = process.env, dotfilesRoot) {
  const configured = String(env?.XAVIER_CLI_HOME ?? "").trim();
  return configured || resolve(dotfilesRoot, "..", "xavier-cli");
}

export function launcherPath(home) {
  return join(home, "scripts", "xavier", "start-xavier-ui.ps1");
}

const psQuote = (text) => `'${String(text).replace(/'/g, "''")}'`;

/** The command that opens the launcher in a new console window and returns at once. */
export function launchSpec(script, home) {
  const fileArgument = `"${script}"`;
  const inner = `Start-Process -FilePath powershell.exe -WorkingDirectory ${psQuote(home)} -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',${psQuote(fileArgument)})`;
  return { command: "powershell.exe", args: ["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", inner] };
}

/** Runs tasklist filtered to a console window with the Xavier UI title; returns its CSV output. */
export function defaultTasklist() {
  const result = spawnSync("tasklist.exe", ["/FI", `WINDOWTITLE eq ${WINDOW_TITLE}`, "/FO", "CSV", "/NH"], {
    encoding: "utf8",
    timeout: 2000,
    windowsHide: true,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`tasklist exited ${result.status}`);
  return result.stdout ?? "";
}

/** tasklist prints one quoted CSV row per matching process and an INFO line when none match. */
export function rowsMatch(output) {
  return String(output).split(/\r?\n/).some((line) => line.trim().startsWith('"'));
}

export function defaultLockPath() {
  return join(tmpdir(), "dotfiles-xavier-ui-autostart.lock");
}

/** Takes the launch lock unless a fresh one exists. A lock older than LOCK_TTL_MS is stale. */
export function claimLock(lockPath, now) {
  try {
    writeFileSync(lockPath, String(now), { flag: "wx" });
    return true;
  } catch (error) {
    if (error?.code !== "EEXIST") throw error;
  }
  const since = Number(readFileSync(lockPath, "utf8"));
  if (Number.isFinite(since) && now - since < LOCK_TTL_MS) return false;
  writeFileSync(lockPath, String(now));
  return true;
}

export function ensureXavierUi({
  env = process.env,
  dotfilesRoot,
  platform = process.platform,
  runTasklist = defaultTasklist,
  spawnProcess = nodeSpawn,
  lockPath = defaultLockPath(),
  now = Date.now(),
  fileExists = existsSync,
} = {}) {
  try {
    if (!autostartEnabled(env)) return { status: "disabled" };
    if (platform !== "win32") return { status: "unsupported" };
    const home = xavierHome(env, dotfilesRoot);
    const script = launcherPath(home);
    if (!fileExists(script)) return { status: "missing", script };
    if (rowsMatch(runTasklist())) return { status: "running" };
    if (!claimLock(lockPath, now)) return { status: "pending" };
    try {
      const spec = launchSpec(script, home);
      const child = spawnProcess(spec.command, spec.args, { detached: true, stdio: "ignore", windowsHide: true });
      child?.on?.("error", () => {});
      child?.unref?.();
    } catch (error) {
      rmSync(lockPath, { force: true });
      throw error;
    }
    return { status: "launching", script };
  } catch (error) {
    return { status: "failed", message: error?.message ?? String(error) };
  }
}
