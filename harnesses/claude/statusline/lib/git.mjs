/**
 * Git adapter: branch, origin URL and working-tree diff totals for one directory.
 *
 * Queries run in parallel as `git -C <cwd> ...` with optional locks off, prompts off and a
 * timeout. Any failure becomes a missing field; outside a repository the result is undefined.
 */
import { execFileText } from "./exec.mjs";
import { sumNumstat } from "./format.mjs";

const GIT_ENV = { ...process.env, GIT_OPTIONAL_LOCKS: "0", GIT_TERMINAL_PROMPT: "0" };

/**
 * Resolves to { branch?, remoteUrl?, diff?: { added, removed } }, or undefined when `cwd` is not
 * inside a git repository. `exec` is injectable for tests.
 */
export async function readGitFacts(cwd, { timeoutMs = 1000, exec = execFileText } = {}) {
  if (typeof cwd !== "string" || !cwd) return undefined;
  const run = (args) =>
    exec("git", ["-C", cwd, ...args], { timeout: timeoutMs, env: GIT_ENV }).then(
      (out) => String(out).trim(),
      () => undefined,
    );

  const [branch, sha, remoteUrl, numstat] = await Promise.all([
    run(["branch", "--show-current"]),
    run(["rev-parse", "--short", "HEAD"]),
    run(["remote", "get-url", "origin"]),
    run(["diff", "--numstat", "HEAD"]),
  ]);
  if (branch === undefined && sha === undefined) return undefined;
  return {
    branch: branch || (sha ? `@${sha}` : undefined),
    remoteUrl: remoteUrl || undefined,
    diff: numstat === undefined ? undefined : sumNumstat(numstat),
  };
}
