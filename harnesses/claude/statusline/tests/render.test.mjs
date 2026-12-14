/**
 * Renderer tests: the public interface of render.mjs, driven by fixtures.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { stripAnsi, partsWidth } from "../lib/ansi.mjs";
import { fallbackLine, renderStatusLine, renderSubagentRows } from "../render.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const fixture = (name) => JSON.parse(readFileSync(join(HERE, "fixtures", name), "utf8"));

const NOW = 1764400000000;
const SESSION = "3f2a9c1e-0000-4000-8000-000000000001";
const FULL_FACTS = {
  git: { branch: "main", remoteUrl: "git@github.com:acme/widgets.git", diff: { added: 2, removed: 1 } },
  rtk: { saved: 241000, pct: 23.4 },
};

describe("renderStatusLine", () => {
  test("full input shows every segment in order, glyphs and separators included", () => {
    const line = renderStatusLine(fixture("full-rate-limits.json"), FULL_FACTS, { now: NOW, color: false });
    assert.equal(
      line,
      [
        "◆ Opus 4.5",
        "▸ widgets",
        "⌂ acme/widgets",
        "⎇ main +2 -1",
        "▣ ctx 72% ▰▰▰▰▰▰▰▱▱▱",
        "◔ 5h 62% ↺1h12m · 7d 88% ↺3d",
        "$0.42",
        "⏱ 12m",
        "rtk ⇣241k 23%",
        SESSION,
      ].join(" │ "),
    );
  });

  test("high usage shows low remaining values, the bar and the reset countdowns", () => {
    const line = renderStatusLine(fixture("high-usage.json"), {}, { now: NOW, color: false });
    assert.equal(
      line,
      "◆ Sonnet 4.5 │ ▸ api │ ▣ ctx 7% ▰▱▱▱▱▱▱▱▱▱ │ ◔ 5h 9% ↺34m · 7d 40% ↺23h54m │ $12.50 │ ⏱ 2h30m │ 9d0e7b22-0000-4000-8000-000000000002",
    );
  });

  test("no git facts drops the branch and repo segments but keeps the rest", () => {
    const line = renderStatusLine(fixture("no-git.json"), {}, { now: NOW, color: false });
    assert.equal(line, "◆ Opus 4.5 │ ▸ scratch │ $0.00 │ ⏱ 4s │ no-git-session");
  });

  test("no rate limits omits the usage segment", () => {
    const line = renderStatusLine(fixture("no-rate-limits.json"), { git: { branch: "dev" } }, { now: NOW, color: false });
    assert.equal(
      line,
      "◆ Haiku 4.5 │ ▸ widgets │ ⎇ dev │ ▣ ctx 60% ▰▰▰▰▰▰▱▱▱▱ │ $0.05 │ ⏱ 1m │ 4b1c0d55-0000-4000-8000-000000000003",
    );
  });

  test("repo slug comes from the input when present, otherwise from the remote URL", () => {
    const input = { workspace: { current_dir: "/x/app", repo: { owner: "o", name: "r" } } };
    assert.match(renderStatusLine(input, {}, { now: NOW, color: false }), /⌂ o\/r/);
    const fromRemote = { workspace: { current_dir: "/x/app" } };
    const facts = { git: { branch: "main", remoteUrl: "https://github.com/acme/app.git" } };
    assert.match(renderStatusLine(fromRemote, facts, { now: NOW, color: false }), /⌂ acme\/app/);
  });

  test("an empty input still renders without throwing", () => {
    assert.equal(renderStatusLine({}, {}, { now: NOW, color: false }), "");
  });

  test("color is on by default and levels pick the right styles", () => {
    const line = renderStatusLine(fixture("full-rate-limits.json"), FULL_FACTS, { now: NOW });
    assert.ok(line.includes("\x1b[36m"), "model is cyan");
    assert.ok(line.includes("\x1b[32m"), "healthy levels are green");
    assert.ok(line.includes("\x1b[35m"), "branch is magenta");
    assert.ok(line.includes("\x1b[90m"), "separators are gray");
  });

  test("high usage uses red for low remaining values and yellow for the middle", () => {
    const line = renderStatusLine(fixture("high-usage.json"), {}, { now: NOW });
    assert.ok(line.includes("\x1b[31m▣ ctx 7% "), "context below 20 percent is red");
    assert.ok(line.includes("\x1b[31m5h 9%"), "five hour at 9 percent is red");
    assert.ok(line.includes("\x1b[33m7d 40%"), "seven day at 40 percent is yellow");
  });

  test("NO_COLOR (color: false) produces plain text", () => {
    const line = renderStatusLine(fixture("full-rate-limits.json"), FULL_FACTS, { now: NOW, color: false });
    assert.equal(line.includes("\x1b"), false);
  });

  test("width fitting drops the lowest priority segments first", () => {
    const input = fixture("full-rate-limits.json");
    const wide = renderStatusLine(input, FULL_FACTS, { now: NOW, color: false, columns: 400 });
    assert.ok(wide.includes(SESSION), "session shows when there is room");

    const narrow = renderStatusLine(input, FULL_FACTS, { now: NOW, color: false, columns: 100 });
    assert.equal(narrow.includes(SESSION), false, "session is the first to go");
    assert.ok(narrow.includes("◆ Opus 4.5"), "model stays");
    assert.ok(narrow.includes("▣ ctx 72%"), "context stays");
    assert.ok(narrow.includes("◔ 5h 62%"), "usage stays");
    assert.ok(narrow.includes("⎇ main"), "branch stays");
    assert.ok(stripAnsi(narrow).length <= 100 - 4, "fits COLUMNS minus 4");
  });

  test("width fitting keeps one segment, truncated to fit when nothing else does", () => {
    const line = renderStatusLine(fixture("full-rate-limits.json"), FULL_FACTS, { now: NOW, color: false, columns: 8 });
    assert.ok(line.length > 0);
    assert.equal(line.includes(" │ "), false, "only one segment is left");
    assert.equal(line.includes("rtk"), false);
    assert.ok(Array.from(line).length <= 8 - 4, "the surviving segment is cut to COLUMNS minus 4");
    assert.ok(line.endsWith("…"), "a cut segment ends with an ellipsis");
  });

  test("a very narrow COLUMNS never overflows, for any fixture", () => {
    for (const name of ["full-rate-limits.json", "high-usage.json", "no-git.json", "no-rate-limits.json"]) {
      for (const columns of [5, 12, 15, 20, 30]) {
        const line = renderStatusLine(fixture(name), FULL_FACTS, { now: NOW, color: false, columns });
        assert.ok(Array.from(line).length <= columns - 4, `${name} at ${columns} columns: ${line}`);
      }
    }
  });

  test("width is measured in code points, not UTF-16 units", () => {
    const line = renderStatusLine(fixture("no-git.json"), {}, { now: NOW, color: false, columns: 1000 });
    assert.equal(partsWidth([{ text: line }]), Array.from(line).length);
  });
});

describe("renderSubagentRows", () => {
  test("one JSON row per task with an id; orphan tasks are skipped", () => {
    const rows = renderSubagentRows(fixture("subagent.json"), { now: NOW, color: false })
      .split("\n")
      .map((row) => JSON.parse(row));
    assert.deepEqual(rows, [
      { id: "task-a1", content: "reviewer (code-reviewer) · sonnet-4-5 · ctx 85% · 2m · Reading files" },
      { id: "task-b2", content: "Explore · 45s · done · Find the config loader" },
    ]);
  });

  test("rows are truncated to the given columns", () => {
    const [first] = renderSubagentRows(fixture("subagent.json"), { now: NOW, color: false, columns: 20 })
      .split("\n")
      .map((row) => JSON.parse(row));
    assert.equal(Array.from(first.content).length, 20);
    assert.ok(first.content.endsWith("…"));
  });

  test("color option adds escape codes to row content", () => {
    const row = JSON.parse(renderSubagentRows(fixture("subagent.json"), { now: NOW }).split("\n")[0]);
    assert.ok(row.content.includes("\x1b["));
  });

  test("no tasks gives an empty string", () => {
    assert.equal(renderSubagentRows({ tasks: [] }, { now: NOW }), "");
    assert.equal(renderSubagentRows({}, { now: NOW }), "");
  });
});

describe("fallbackLine", () => {
  test("model and directory, plain text", () => {
    assert.equal(fallbackLine(fixture("full-rate-limits.json")), "Opus 4.5 │ widgets");
  });

  test("falls back to the cwd field when the workspace is missing", () => {
    assert.equal(fallbackLine({ cwd: "/work/api" }), "api");
  });

  test("a bare input still produces a line", () => {
    assert.equal(fallbackLine({}), "Claude");
  });
});

describe("shell and tool segments", () => {
  test("oxide shell shows its release, other shell and missing shell show differently or not at all", () => {
    const input = fixture("no-rate-limits.json");
    const oxide = renderStatusLine(input, { shell: { kind: "oxide", release: "oxide-90e8382eb625a141" } }, { now: NOW, color: false });
    assert.match(oxide, /sh oxide 90e8382e/);
    const other = renderStatusLine(input, { shell: { kind: "other" } }, { now: NOW, color: false });
    assert.match(other, /sh other/);
    assert.match(renderStatusLine(input, { shell: { kind: "missing" } }, { now: NOW, color: false }), /sh MISSING/);
    assert.match(renderStatusLine(input, { shell: { kind: "oxide" } }, { now: NOW, color: false }), /sh oxide/);
    assert.doesNotMatch(renderStatusLine(input, {}, { now: NOW, color: false }), /sh /);
  });

  test("a stale oxide shell is a yellow restart hint, not a red MISSING", () => {
    const input = fixture("no-rate-limits.json");
    const plain = renderStatusLine(input, { shell: { kind: "stale" } }, { now: NOW, color: false });
    assert.match(plain, /sh oxide stale · restart/);
    assert.doesNotMatch(plain, /MISSING/);
    const colored = renderStatusLine(input, { shell: { kind: "stale" } }, { now: NOW, color: true });
    assert.match(colored, /\u001b\[33msh oxide stale · restart/);
  });

  test("regression: a real Claude Code payload with a stale shell still shows branch, 5h, 7d and the shell", () => {
    const input = {
      session_id: "real-0001",
      cwd: "C:\\repos\\config\\oxcatalyst",
      model: { id: "claude-sonnet-5-5", display_name: "Sonnet 5.5" },
      workspace: { current_dir: "C:\\repos\\config\\oxcatalyst", project_dir: "C:\\repos\\config" },
      context_window: { context_window_size: 200000, used_percentage: 31, remaining_percentage: 69 },
      cost: { total_cost_usd: 1.23, total_duration_ms: 600000 },
      rate_limits: {
        five_hour: { used_percentage: 41, resets_at: NOW / 1000 + 4320 },
        seven_day: { used_percentage: 17, resets_at: NOW / 1000 + 259200 },
      },
    };
    const line = renderStatusLine(input, { git: { branch: "herdr-integration" }, shell: { kind: "stale" } }, { now: NOW, color: false });
    assert.match(line, /⎇ herdr-integration/);
    assert.match(line, /5h 59%/);
    assert.match(line, /7d 83%/);
    assert.match(line, /sh oxide stale · restart/);
    assert.match(line, /ctx 69%/);
    assert.match(line, /\$1\.23/);
  });

  test("tool counts show bash against powershell", () => {
    const line = renderStatusLine(fixture("no-rate-limits.json"), { tools: { bash: 12, powershell: 3 } }, { now: NOW, color: false });
    assert.match(line, /bash 12 \/ ps 3/);
  });

  test("powershell outnumbering bash is red", () => {
    const line = renderStatusLine(fixture("no-rate-limits.json"), { tools: { bash: 1, powershell: 5 } }, { now: NOW, color: true });
    assert.match(line, /\u001b\[31mbash 1 \/ ps 5/);
  });

  test("rtk savings keep one decimal below a million", () => {
    const line = renderStatusLine(fixture("no-rate-limits.json"), { rtk: { saved: 241436, pct: 23.4 } }, { now: NOW, color: false });
    assert.match(line, /rtk ⇣241\.4k 23%/);
  });
});
