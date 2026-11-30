/**
 * Tests for the Claude Code status line (ai/harnesses/claude/statusline).
 *
 * Unit tests cover the pure formatters and renderers. Fixture tests pipe each
 * tests/ai/fixtures/statusline/*.json input into the real entrypoint, inside a throwaway git
 * repository (or a plain folder), and compare the output with ANSI stripped. The last block runs
 * the exact commands settings.json registers, through bash (Git Bash on Windows), as Claude Code does.
 */
import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { mkdirSync, readdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { CLAUDE_DIR, CLAUDE_SETTINGS, ROOT, readJson } from "../../scripts/harness/lib.ts";
import { cleanup, runHook, tempDir } from "./hook-fixtures.ts";
import { stripAnsi, truncateParts, renderParts } from "../../ai/harnesses/claude/statusline/lib/ansi.mjs";
import {
  formatCountdown,
  formatElapsed,
  formatUsd,
  levelColor,
  modelName,
  parseRepoSlug,
  remainingFromUsed,
  shortModelId,
  sumNumstat,
} from "../../ai/harnesses/claude/statusline/lib/format.mjs";
import { fallbackLine, renderMainLine, usageParts } from "../../ai/harnesses/claude/statusline/lib/main-line.mjs";
import { renderSubagentRows } from "../../ai/harnesses/claude/statusline/lib/subagent-rows.mjs";
import { parseInput } from "../../ai/harnesses/claude/statusline/lib/stdin.mjs";

const STATUSLINE_DIR = join(CLAUDE_DIR, "statusline");
const ENTRY = join(STATUSLINE_DIR, "statusline.mjs");
const FIXTURES = join(ROOT, "tests/ai/fixtures/statusline");
const NOW = 1764400000000; // 2025-11-29T07:06:40Z; fixture resets_at values are relative to this
const NOW_S = NOW / 1000;

describe("format", () => {
  test("levelColor thresholds on remaining percent", () => {
    expect(levelColor(100)).toBe("green");
    expect(levelColor(30)).toBe("green");
    expect(levelColor(29)).toBe("yellow");
    expect(levelColor(10)).toBe("yellow");
    expect(levelColor(9)).toBe("red");
    expect(levelColor(0)).toBe("red");
  });

  test("remainingFromUsed clamps, rounds and ignores non-numbers", () => {
    expect(remainingFromUsed(28)).toBe(72);
    expect(remainingFromUsed(93.4)).toBe(7);
    expect(remainingFromUsed(130)).toBe(0);
    expect(remainingFromUsed(-5)).toBe(100);
    expect(remainingFromUsed(null)).toBeUndefined();
    expect(remainingFromUsed("10")).toBeUndefined();
  });

  test("modelName strips a trailing context suffix", () => {
    expect(modelName("Opus 4.5 (1M context)")).toBe("Opus 4.5");
    expect(modelName("Sonnet (200K Context)")).toBe("Sonnet");
    expect(modelName("Haiku (fast)")).toBe("Haiku (fast)");
    expect(modelName(undefined)).toBeUndefined();
  });

  test("shortModelId drops vendor prefix, date and context tag", () => {
    expect(shortModelId("claude-sonnet-4-5-20250929")).toBe("sonnet-4-5");
    expect(shortModelId("claude-opus-5-5[1m]")).toBe("opus-5-5");
    expect(shortModelId("us.anthropic.claude-haiku-4-5-20251001-v1:0")).toBe("haiku-4-5");
    expect(shortModelId("sonnet")).toBe("sonnet");
    expect(shortModelId("")).toBeUndefined();
  });

  test("formatCountdown rounds up to the minute", () => {
    expect(formatCountdown(4_320_000)).toBe("1h12m");
    expect(formatCountdown(7_200_000)).toBe("2h");
    expect(formatCountdown(30_000)).toBe("1m");
    expect(formatCountdown(259_200_000)).toBe("3d");
    expect(formatCountdown(108_000_000)).toBe("1d6h");
    expect(formatCountdown(0)).toBe("now");
    expect(formatCountdown(-1)).toBe("now");
  });

  test("formatElapsed rounds down", () => {
    expect(formatElapsed(4_000)).toBe("4s");
    expect(formatElapsed(720_000)).toBe("12m");
    expect(formatElapsed(3_725_000)).toBe("1h2m");
    expect(formatElapsed(9_000_000)).toBe("2h30m");
    expect(formatElapsed(97_200_000)).toBe("1d3h");
    expect(formatElapsed(undefined)).toBeUndefined();
  });

  test("formatUsd", () => {
    expect(formatUsd(0.4213)).toBe("$0.42");
    expect(formatUsd(0)).toBe("$0.00");
    expect(formatUsd(undefined)).toBeUndefined();
  });

  test("parseRepoSlug handles ssh, scp, https and nested groups", () => {
    expect(parseRepoSlug("git@github.com:acme/widgets.git")).toBe("acme/widgets");
    expect(parseRepoSlug("https://github.com/acme/widgets")).toBe("acme/widgets");
    expect(parseRepoSlug("https://user@github.com/acme/widgets.git/")).toBe("acme/widgets");
    expect(parseRepoSlug("ssh://git@gitlab.com:2222/group/sub/repo.git")).toBe("group/sub/repo");
    expect(parseRepoSlug("https://dev.azure.com/org/project/_git/repo")).toBe("org/project/repo");
    expect(parseRepoSlug("C:/repos/local")).toBeUndefined();
    expect(parseRepoSlug("file:///srv/git/repo.git")).toBeUndefined();
    expect(parseRepoSlug("/srv/git/repo.git")).toBeUndefined();
    expect(parseRepoSlug(undefined)).toBeUndefined();
  });

  test("sumNumstat skips binary entries", () => {
    expect(sumNumstat("3\t1\ta.txt\n-\t-\timage.png\r\n10\t0\tb.txt\n")).toEqual({ added: 13, removed: 1 });
    expect(sumNumstat("")).toEqual({ added: 0, removed: 0 });
  });

  test("truncateParts keeps colors whole and ends with an ellipsis", () => {
    const parts = [
      { text: "abcdef", color: "red" },
      { text: "ghij", color: "green" },
    ];
    expect(renderParts(truncateParts(parts, 8), false)).toBe("abcdefg…");
    expect(renderParts(truncateParts(parts, 20), false)).toBe("abcdefghij");
    expect(renderParts(truncateParts(parts, 8), true)).toBe("\x1b[31mabcdef\x1b[0m\x1b[32mg\x1b[0m\x1b[90m…\x1b[0m");
  });

  test("parseInput accepts objects only", () => {
    expect(parseInput('{"a":1}')).toEqual({ a: 1 });
    expect(parseInput("\uFEFF{}")).toEqual({});
    expect(parseInput("[1]")).toBeUndefined();
    expect(parseInput("not json")).toBeUndefined();
    expect(parseInput("")).toBeUndefined();
  });
});

describe("main line", () => {
  const base = {
    session_id: "s-1",
    model: { display_name: "Opus 4.5" },
    workspace: { current_dir: "/home/u/widgets", repo: { owner: "acme", name: "widgets" } },
    context_window: { used_percentage: 40 },
  };
  const git = { branch: "main", diff: { added: 3, removed: 0 } };

  test("renders segments in order", () => {
    expect(renderMainLine(base, git, { now: NOW, color: false })).toBe(
      "acme/widgets | widgets | main | +3 -0 | Opus 4.5 | Xavier | ctx 60% | s-1",
    );
  });

  test("omits missing data and an empty diff", () => {
    const line = renderMainLine({ model: { display_name: "Opus" } }, { diff: { added: 0, removed: 0 } }, { color: false });
    expect(line).toBe("Opus | Xavier");
    expect(renderMainLine({}, {}, { color: false })).toBe("Xavier");
  });

  test("falls back to remaining_percentage and the origin URL", () => {
    const input = { workspace: { current_dir: "C:\\repos\\widgets" }, context_window: { remaining_percentage: 8.6 } };
    const line = renderMainLine(input, { remoteUrl: "git@github.com:acme/widgets.git" }, { color: false });
    expect(line).toBe("acme/widgets | widgets | Xavier | ctx 9%");
    expect(renderMainLine(input, {}, { color: true })).toContain("\x1b[31mctx 9%");
    expect(renderMainLine(input, {}, { color: true })).toContain("\x1b[35mXavier");
  });

  test("usage shows each present window, including a gateway spend limit", () => {
    const parts = usageParts(
      {
        five_hour: { used_percentage: 50, resets_at: NOW_S + 600 },
        spend_limit: { used_percentage: 80, resets_at: NOW_S + 86_400 * 2 },
      },
      NOW,
    );
    expect(renderParts(parts, false)).toBe("5h 50% ↺10m · spend 20% ↺2d");
    expect(usageParts({ five_hour: { used_percentage: 20 } }, NOW).map((p: any) => p.text)).toEqual(["5h 80%"]);
    expect(usageParts(undefined, NOW)).toEqual([]);
  });

  test("drops the lowest-priority segments to fit COLUMNS", () => {
    const input = {
      ...base,
      session_id: "3f2a9c1e-0000-4000-8000-000000000001",
      cost: { total_cost_usd: 1, total_duration_ms: 60_000 },
      rate_limits: { five_hour: { used_percentage: 10, resets_at: NOW_S + 3600 } },
    };
    const full = renderMainLine(input, git, { now: NOW, color: false });
    expect(full).toEndWith("| $1.00 | 1m | 3f2a9c1e-0000-4000-8000-000000000001");
    const narrow = renderMainLine(input, git, { now: NOW, color: false, columns: 67 });
    expect(narrow).toBe("acme/widgets | widgets | main | Opus 4.5 | ctx 60% | 5h 90% ↺1h");
    expect(Array.from(narrow).length).toBeLessThanOrEqual(63);
    expect(renderMainLine(input, git, { now: NOW, color: false, columns: 10 })).toBe("ctx 60%");
  });

  test("fallbackLine", () => {
    expect(fallbackLine({ model: { display_name: "Opus (1M context)" }, cwd: "/a/b" })).toBe("Opus | Xavier | b");
    expect(fallbackLine(null)).toBe("Xavier");
  });
});

describe("subagent rows", () => {
  test("one JSON line per task with an id, truncated to columns", () => {
    const out = renderSubagentRows(
      {
        columns: 30,
        tasks: [
          { id: "t1", agentType: "Explore", status: "running", description: "A rather long description here" },
          { id: "t2", name: "fixer", agentType: "fixer", status: "failed", model: "opus" },
          { agentType: "no id" },
        ],
      },
      { now: NOW, color: false },
    );
    const rows = out.split("\n").map((line) => JSON.parse(line));
    expect(rows).toEqual([
      { id: "t1", content: "Explore · A rather long descr…" },
      { id: "t2", content: "fixer · opus · failed" },
    ]);
  });

  test("context remaining is colored by threshold", () => {
    const out = renderSubagentRows(
      { tasks: [{ id: "t", agentType: "a", contextWindowSize: 100_000, tokenCount: 95_000 }] },
      { now: NOW, color: true },
    );
    expect(JSON.parse(out).content).toContain("\x1b[31mctx 5%");
  });

  test("no tasks prints nothing", () => {
    expect(renderSubagentRows({}, { now: NOW })).toBe("");
    expect(renderSubagentRows({ tasks: "x" }, { now: NOW })).toBe("");
  });
});

describe("entrypoint", () => {
  let base: string;
  let repo: string;
  let plain: string;

  function git(...args: string[]) {
    const result = Bun.spawnSync(["git", "-C", repo, "-c", "core.autocrlf=false", ...args]);
    if (result.exitCode !== 0) throw new Error(`git ${args.join(" ")}: ${result.stderr.toString()}`);
  }

  function run(args: string[], stdin: string, extraEnv: Record<string, string> = {}) {
    const result = Bun.spawnSync(["node", ENTRY, ...args], {
      stdin: new TextEncoder().encode(stdin),
      env: {
        ...process.env,
        COLUMNS: "400",
        CLAUDE_STATUSLINE_NOW: String(NOW),
        GIT_CEILING_DIRECTORIES: base,
        NO_COLOR: "",
        ...extraEnv,
      },
    });
    return { stdout: result.stdout.toString(), stderr: result.stderr.toString(), exitCode: result.exitCode };
  }

  beforeAll(() => {
    base = tempDir("claude-statusline-");
    repo = join(base, "widgets");
    plain = join(base, "scratch");
    mkdirSync(repo);
    mkdirSync(plain);
    git("init", "-q", "-b", "main");
    git("config", "core.autocrlf", "false");
    git("remote", "add", "origin", "git@github.com:acme/widgets.git");
    writeFileSync(join(repo, "a.txt"), "one\ntwo\nthree\n");
    writeFileSync(join(repo, "blob.bin"), Buffer.from([0, 1, 2, 3]));
    git("add", ".");
    git("-c", "user.name=test", "-c", "user.email=test@example.com", "commit", "-q", "-m", "init");
    writeFileSync(join(repo, "a.txt"), "one\nTWO\nthree\nfour\n");
    writeFileSync(join(repo, "blob.bin"), Buffer.from([0, 9, 9, 9, 9]));
  });

  afterAll(() => {
    cleanup(base);
  });

  for (const file of readdirSync(FIXTURES).filter((f) => f.endsWith(".json"))) {
    test(`fixture: ${basename(file, ".json")}`, () => {
      const fixture = readJson(join(FIXTURES, file));
      const cwd = fixture.cwd === "repo" ? repo : plain;
      const stdin = JSON.stringify(fixture.input).replaceAll("{{cwd}}", JSON.stringify(cwd).slice(1, -1));
      const { stdout, stderr, exitCode } = run(fixture.args, stdin);
      expect(exitCode).toBe(0);
      expect(stderr).toBe("");

      const lines = stdout.replace(/\n$/, "").split("\n");
      if (fixture.expect.rows) {
        const rows = lines.map((line) => JSON.parse(line));
        expect(rows.map((row) => ({ id: row.id, content: stripAnsi(row.content) }))).toEqual(fixture.expect.rows);
      }
      if (fixture.expect.lines) expect(lines.map(stripAnsi)).toEqual(fixture.expect.lines);
      for (const code of fixture.expect.ansi ?? []) expect(stdout).toContain(code);
    });
  }

  test("NO_COLOR prints plain text", () => {
    const input = readJson(join(FIXTURES, "high-usage.json")).input;
    const { stdout } = run([], JSON.stringify(input).replaceAll("{{cwd}}", JSON.stringify(plain).slice(1, -1)), {
      NO_COLOR: "1",
    });
    expect(stdout).not.toContain("\x1b[");
    expect(stdout).toContain("ctx 5%");
  });

  for (const [name, stdin] of [
    ["malformed input", "not json"],
    ["empty input", ""],
    ["non-object input", "[1,2]"],
  ]) {
    for (const args of [[], ["--subagent"]]) {
      test(`${name}${args.length ? " (--subagent)" : ""} prints nothing and exits 0`, () => {
        const { stdout, exitCode } = run(args, stdin);
        expect(exitCode).toBe(0);
        expect(stdout).toBe("");
      });
    }
  }

  test("a missing working directory still renders without git", () => {
    const input = { model: { display_name: "Opus" }, workspace: { current_dir: join(base, "gone") }, session_id: "s" };
    const { stdout, exitCode } = run([], JSON.stringify(input));
    expect(exitCode).toBe(0);
    expect(stripAnsi(stdout)).toBe("gone | Opus | Xavier | s\n");
  });
});

describe("settings.json commands", () => {
  const settings = readJson(CLAUDE_SETTINGS);
  const configDir = tempDir("claude-statusline-config-");
  symlinkSync(STATUSLINE_DIR, join(configDir, "statusline"), process.platform === "win32" ? "junction" : "dir");
  const fixture = (name: string) =>
    JSON.stringify(readJson(join(FIXTURES, name)).input).replaceAll("{{cwd}}", JSON.stringify(configDir).slice(1, -1));

  for (const [key, file] of [
    ["statusLine", "no-rate-limits.json"],
    ["subagentStatusLine", "subagent.json"],
  ] as const) {
    test(`${key} command runs through bash`, () => {
      const command = settings[key]?.command;
      expect(typeof command).toBe("string");
      const result = runHook(
        { command },
        {
          cwd: configDir,
          stdin: fixture(file),
          env: { ...process.env, CLAUDE_CONFIG_DIR: configDir, CLAUDE_STATUSLINE_NOW: String(NOW), COLUMNS: "400" },
        },
      );
      expect(result.exitCode).toBe(0);
      expect(result.stderr).toBe("");
      const out = stripAnsi(result.stdout);
      if (key === "statusLine") expect(out).toContain("Sonnet 4.5 | Xavier | ctx 91% | $1.50 | 1h2m | api-key-session");
      else expect(JSON.parse(out.split("\n")[0]).id).toBe("task-a1");
    });
  }
  // configDir holds a junction into the checkout, so it is left in the temp folder (as the hooks
  // test does) rather than removed recursively.
});
