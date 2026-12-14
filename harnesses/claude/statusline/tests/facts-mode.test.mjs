/**
 * `statusline.mjs --facts`: one plain line for Herdr, no stdin, exit 0, well inside a second.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("../statusline.mjs", import.meta.url));

function runFacts(env) {
  const started = Date.now();
  const result = spawnSync(process.execPath, [SCRIPT, "--facts"], {
    input: "",
    env: { PATH: process.env.PATH, ...env },
    encoding: "utf8",
    timeout: 5000,
  });
  return { ...result, elapsed: Date.now() - started };
}

test("--facts prints one plain line when NO_COLOR is set, exits 0 and finishes within a second", () => {
  const result = runFacts({
    NO_COLOR: "1",
    CLAUDE_CODE_GIT_BASH_PATH: "C:\\definitely\\not\\here\\bash.exe",
    OXIDE_RTK_PATH: "C:\\definitely\\not\\here\\rtk.exe",
  });
  assert.equal(result.status, 0);
  assert.ok(result.elapsed < 1000, `took ${result.elapsed} ms`);
  const lines = result.stdout.split("\n").filter(Boolean);
  assert.equal(lines.length, 1);
  assert.match(lines[0], /^oxide /);
  assert.doesNotMatch(lines[0], /\x1b\[/);
  assert.doesNotMatch(lines[0], /rtk/, "a missing RTK fact is left out");
});

test("--facts colors the oxide part unless NO_COLOR is set", () => {
  const result = runFacts({ CLAUDE_CODE_GIT_BASH_PATH: "C:\\definitely\\not\\here\\bash.exe", OXIDE_RTK_PATH: "C:\\nope\\rtk.exe" });
  assert.equal(result.status, 0);
  assert.match(result.stdout, /\x1b\[\d+moxide/);
});

test("--facts with nothing configured still exits 0 with a line", () => {
  const result = runFacts({ NO_COLOR: "1", OXIDE_RTK_PATH: "C:\\nope\\rtk.exe" });
  assert.equal(result.status, 0);
  assert.match(result.stdout, /^oxide /);
});
