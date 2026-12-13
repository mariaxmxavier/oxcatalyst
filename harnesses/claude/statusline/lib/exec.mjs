/**
 * Process adapter: runs one executable with a timeout and resolves to its stdout.
 *
 * This is the only place that spawns processes. Callers inject a different `exec` in tests.
 * Rejects on any failure (missing binary, non-zero exit, timeout); never prints.
 */
import { execFile } from "node:child_process";

export function execFileText(file, args, { timeout = 1000, env = process.env, cwd } = {}) {
  return new Promise((resolve, reject) => {
    try {
      execFile(
        file,
        args,
        { encoding: "utf8", timeout, env, cwd, windowsHide: true, maxBuffer: 4 * 1024 * 1024 },
        (error, stdout) => (error ? reject(error) : resolve(String(stdout))),
      );
    } catch (error) {
      reject(error);
    }
  });
}
