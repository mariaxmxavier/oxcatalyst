import { afterEach, describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { check, PASS } from "../../ai/shared/hooks/checks/mermaid-validate.mjs";

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function workspace(files: Record<string, string>) {
  const cwd = mkdtempSync(join(tmpdir(), "mermaid-validate-"));
  dirs.push(cwd);
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(dirname(join(cwd, name)), { recursive: true });
    writeFileSync(join(cwd, name), content);
  }
  return cwd;
}

function write(cwd: string, file: string) {
  return { hook_event_name: "PostToolUse", tool_name: "Write", tool_input: { file_path: file, content: "" }, tool_response: {}, cwd };
}

/** Every file under dir with its size and mtime, to prove a check writes nothing. */
function snapshot(dir: string): string {
  const entries: string[] = [];
  const walk = (current: string) => {
    for (const name of readdirSync(current)) {
      const path = join(current, name);
      const info = statSync(path);
      entries.push(`${path}:${info.isDirectory() ? "d" : info.size}:${info.mtimeMs}`);
      if (info.isDirectory()) walk(path);
    }
  };
  walk(dir);
  return entries.sort().join("\n");
}

const BROKEN_MD = ["# Flow", "", "```mermaid", "flowchart LR", "  A[unclosed --> B", "```", ""].join("\n");

describe("mermaid-validate check", () => {
  test("denies a broken diagram in Markdown at the fence line plus the offset", async () => {
    const cwd = workspace({ "docs/x.md": BROKEN_MD });
    const result = await check(write(cwd, "docs/x.md"), { renderer: null });
    // The fence opens on line 3; the bad statement is the second line of the diagram: line 5.
    expect(result?.message).toBe("mermaid-validate: 1 Mermaid problem(s) found");
    expect(result?.deny).toContain(`${join("docs", "x.md")}:5: `);
    expect(result?.deny).toContain("`]` never closed");
    expect(result?.deny).toContain("%% mermaid-skip");
  });

  test("denies an unknown diagram type in a whole .mmd file", async () => {
    const cwd = workspace({ "flow.mmd": "flowchrt LR\n A-->B\n" });
    const result = await check(write(cwd, "flow.mmd"), { renderer: null });
    expect(result?.deny).toContain(`${"flow.mmd"}:1: unknown diagram type`);
  });

  test("reports each problem in each block and counts them", async () => {
    const md = ["```mermaid", "sequenceDiagram", "  loop Retry", "  A->>B: hi", "```", "", "```mermaid", "flowchrt LR", "```", ""].join("\n");
    const cwd = workspace({ "a.md": md });
    const result = await check(write(cwd, "a.md"), { renderer: null });
    expect(result?.message).toBe("mermaid-validate: 2 Mermaid problem(s) found");
    expect(result?.deny).toContain("a.md:3: block without a closing `end`");
    expect(result?.deny).toContain("a.md:8: unknown diagram type");
  });

  test("allows a valid diagram", async () => {
    const cwd = workspace({ "ok.md": "```mermaid\nflowchart LR\n  A[Start] --> B[End]\n```\n" });
    expect(await check(write(cwd, "ok.md"), { renderer: null })).toBeNull();
  });

  test("allows a diagram carrying the skip marker", async () => {
    const cwd = workspace({ "skip.md": "```mermaid\n%% mermaid-skip\nflowchrt LR\n  A[unclosed --> B\n```\n" });
    expect(await check(write(cwd, "skip.md"), { renderer: null })).toBeNull();
  });

  test("allows a non-Mermaid file even when its content is broken", async () => {
    const cwd = workspace({ "src/app.ts": "const x = [1, 2;\n" });
    expect(await check(write(cwd, "src/app.ts"), { renderer: null })).toBeNull();
  });

  test("allows a valid Mermaid type the renderer does not draw, even when the renderer fails", async () => {
    const failing = { renderMermaid: async () => { throw new Error("should not be called"); } };
    const cwd = workspace({ "pie.md": "```mermaid\npie title Pets\n  \"Dogs\" : 3\n```\n" });
    expect(await check(write(cwd, "pie.md"), { renderer: failing })).toBeNull();
  });

  test("reports a renderer error for a renderable type", async () => {
    const failing = { renderMermaid: async () => { throw new Error("Parse error on line 2\nmore detail"); } };
    const cwd = workspace({ "ok.md": "```mermaid\nflowchart LR\n  A --> B\n```\n" });
    const result = await check(write(cwd, "ok.md"), { renderer: failing });
    // A renderer error has no line of its own: it points at the diagram's first line (after the fence).
    expect(result?.deny).toContain("ok.md:2: renderer error: Parse error on line 2");
    expect(result?.deny).not.toContain("more detail");
  });

  test("fails open on a missing file and on an unrelated event", async () => {
    const cwd = workspace({});
    expect(await check(write(cwd, "missing.md"), { renderer: null })).toBeNull();
    expect(await check({ hook_event_name: "PostToolUse", tool_name: "Write", cwd }, { renderer: null })).toBeNull();
    expect(await check({} as any, { renderer: null })).toBeNull();
  });

  test("fails open on a file outside the working directory", async () => {
    const cwd = workspace({});
    const outside = workspace({ "x.md": BROKEN_MD });
    expect(await check(write(cwd, join(outside, "x.md")), { renderer: null })).toBeNull();
  });

  test("writes no files", async () => {
    const cwd = workspace({ "docs/x.md": BROKEN_MD, "ok.mmd": "flowchart LR\n  A-->B\n" });
    const before = snapshot(cwd);
    const original = readFileSync(join(cwd, "docs/x.md"), "utf8");
    await check(write(cwd, "docs/x.md"), { renderer: null });
    await check(write(cwd, "ok.mmd"), { renderer: null });
    expect(snapshot(cwd)).toBe(before);
    expect(readFileSync(join(cwd, "docs/x.md"), "utf8")).toBe(original);
  });

  test("exports the house PASS message", () => {
    expect(PASS).toBe("mermaid-validate: no invalid Mermaid diagram written");
  });
});
