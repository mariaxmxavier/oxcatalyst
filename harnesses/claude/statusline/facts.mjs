/**
 * Facts gathering: the only module that reads the outside world for the status line.
 *
 * gatherFacts(cwd, { timeoutMs, env }) runs the git and RTK adapters in parallel and resolves to
 * { git?, rtk?, shell?, tools? }. Every adapter failure becomes a missing fact; this never rejects.
 */
import { readGitFacts } from "./lib/git.mjs";
import { readRtkFacts } from "./lib/rtk.mjs";
import { readInstallRelease, readShellFacts, readToolFacts } from "./lib/shell.mjs";

const DEFAULT_TIMEOUT_MS = 1000;

/**
 * Options: timeoutMs (per git query), env (for OXIDE_RTK_PATH), exec and cacheFile and now, which
 * tests inject to avoid real processes and the real temp cache.
 */
export async function gatherFacts(cwd, { timeoutMs = DEFAULT_TIMEOUT_MS, env = process.env, exec, cacheFile, now, sessionId, stateDir, exists, home, readText } = {}) {
  const [git, rtk] = await Promise.all([
    settle(() => readGitFacts(cwd, { timeoutMs, exec })),
    settle(() => readRtkFacts({ env, timeoutMs, exec, cacheFile, now })),
  ]);
  const facts = {};
  if (git) facts.git = git;
  if (rtk) facts.rtk = rtk;
  const shell = readShellFacts(env, exists, { home, readText });
  if (shell) facts.shell = shell;
  // The stable launcher path does not name the release, so it comes from install.json.
  if (shell?.kind === "oxide" && !shell.release) {
    const release = readInstallRelease(home, exists);
    if (release) facts.shell = { ...shell, release };
  }
  const tools = readToolFacts(sessionId, stateDir);
  if (tools) facts.tools = tools;
  return facts;
}

async function settle(load) {
  try {
    return await load();
  } catch {
    return undefined;
  }
}

