/**
 * End to end: spawn statusline.mjs with fixture JSON on stdin, as Claude Code does.
 */
import { test, describe, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawnSync, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ENTRY = join(HERE, "..", "statusline.mjs");
const NOW = "1764400000000";

let scratch;
let repo;

const fixture = (name) => JSON.parse(readFileSync(join(HERE, "fixtures", name), "utf8"));

function run(args, stdin, extraEnv = {}) {
  const env = {
    ...process.env,
    CLAUDE_CODE_GIT_BASH_PATH: "",
    CLAUDE_STATUSLINE_NOW: NOW,
    COLUMNS: "300",
    NO_COLOR: "1",
    OXIDE_RTK_PATH: join(scratch, "no-such-rtk.exe"),
    ...extraEnv,
  };
  // Point the temp dir at scratch so the live RTK cache in the real temp folder is never read or written.
  const isolated = { ...env, TMPDIR: scratch, TMP: scratch, TEMP: scratch };
  return spawnSync(process.execPath, [ENTRY, ...args], {
    input: stdin,
    env: isolated,
    encoding: "utf8",
    timeout: 10_000,
    windowsHide: true,
  });
}

before(() => {
  scratch = mkdtempSync(join(tmpdir(), "statusline-e2e-"));
  repo = join(scratch, "app");
  execFileSync("git", ["init", "-q", "-b", "feature", repo], { windowsHide: true });
  writeFileSync(join(repo, "main.txt"), "a\n");
  const author = ["-c", "user.name=test", "-c", "user.email=test@example.invalid"];
  execFileSync("git", ["-C", repo, "add", "main.txt"], { windowsHide: true });
  execFileSync("git", ["-C", repo, ...author, "commit", "-q", "-m", "init"], { windowsHide: true });
  execFileSync("git", ["-C", repo, "remote", "add", "origin", "https://github.com/acme/app.git"], { windowsHide: true });
  writeFileSync(join(repo, "main.txt"), "a\nb\n");
});

after(() => {
  rmSync(scratch, { recursive: true, force: true });
});

describe("statusline.mjs", () => {
  test("renders the main line for a stdin JSON object, exits 0", () => {
    const input = { ...fixture("full-rate-limits.json"), cwd: repo, workspace: { current_dir: repo } };
    const result = run([], JSON.stringify(input));
    assert.equal(result.status, 0);
    const lines = result.stdout.trimEnd().split("\n");
    assert.equal(lines.length, 1);
    const line = lines[0];
    assert.ok(line.startsWith("◆ Opus 4.5 │ ▸ app │ ⌂ acme/app │ ⎇ feature +1 -0"), line);
    assert.ok(line.includes("▣ ctx 72%"));
    assert.ok(line.includes("◔ 5h 62% ↺1h12m · 7d 88% ↺3d"));
    assert.ok(line.includes("rtk") === false, "a missing RTK executable is a missing fact");
    assert.equal(line.includes("\x1b"), false, "NO_COLOR is set");
  });

  test("a BOM-prefixed stdin still renders", () => {
    const input = { ...fixture("no-git.json") };
    const result = run([], "﻿" + JSON.stringify(input));
    assert.equal(result.status, 0);
    assert.equal(result.stdout.trim(), "◆ Opus 4.5 │ ▸ scratch │ $0.00 │ ⏱ 4s │ no-git-session");
  });

  test("garbage, arrays and empty stdin print nothing and exit 0", () => {
    for (const stdin of ["not json", "[1,2,3]", ""]) {
      const result = run([], stdin);
      assert.equal(result.status, 0);
      assert.equal(result.stdout, "");
    }
  });

  test("--subagent prints one JSON row per task", () => {
    const result = run(["--subagent"], JSON.stringify({ ...fixture("subagent.json"), columns: 120 }));
    assert.equal(result.status, 0);
    const rows = result.stdout.trimEnd().split("\n").map((line) => JSON.parse(line));
    assert.deepEqual(
      rows.map((row) => row.id),
      ["task-a1", "task-b2"],
    );
  });

  test("color is on when NO_COLOR is unset", () => {
    const input = { ...fixture("full-rate-limits.json"), cwd: repo, workspace: { current_dir: repo } };
    const env = { NO_COLOR: "" };
    const result = run([], JSON.stringify(input), env);
    assert.equal(result.status, 0);
    assert.ok(result.stdout.includes("\x1b["), "escape codes are printed");
  });

  test("COLUMNS narrows the line", () => {
    const input = { ...fixture("full-rate-limits.json"), cwd: repo, workspace: { current_dir: repo } };
    const result = run([], JSON.stringify(input), { COLUMNS: "60" });
    assert.equal(result.status, 0);
    assert.ok(result.stdout.trimEnd().length <= 60 - 4, result.stdout);
    assert.ok(result.stdout.includes("◆ Opus 4.5"), "model is the last to go");
  });
});
