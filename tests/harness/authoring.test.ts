/**
 * The authoring standard of the harness-authoring skill, as far as a test can hold it: scaffolded
 * placeholders are filled, workflows have the shape Claude Code requires, commands are explicit-only
 * in both harnesses, templates cannot be discovered as live items, and every scaffold kind renders.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { CLAUDE_DIR, ROOT } from "../../scripts/harness/lib.ts";

const SKILLS = join(ROOT, "ai/shared/skills");
const WORKFLOWS = join(CLAUDE_DIR, "workflows");
const AUTHORING = join(SKILLS, "harness-authoring");

function walk(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
}

function frontmatter(path: string) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]*)$/.exec(readFileSync(path, "utf8"));
  if (!match) throw new Error(`${path}: no frontmatter`);
  return { meta: Bun.YAML.parse(match[1]) as Record<string, any>, body: match[2] };
}

describe("scaffolded items", () => {
  test("no TODO(new) placeholder is left outside the templates", () => {
    const roots = ["ai/shared/agents", "ai/shared/skills", "ai/shared/hooks", "ai/harnesses/claude/workflows", "tests/ai/fixtures/hooks"];
    const left = roots
      .flatMap((root) => walk(join(ROOT, root)))
      .filter((path) => !path.startsWith(AUTHORING))
      .filter((path) => readFileSync(path, "utf8").includes("TODO(new)"))
      .map((path) => relative(ROOT, path));
    expect(left).toEqual([]);
  });

  test("SKILL.md exists only directly under a skill folder", () => {
    const nested = walk(SKILLS)
      .filter((path) => path.endsWith("SKILL.md"))
      .map((path) => relative(SKILLS, path).split(/[\\/]/))
      .filter((parts) => parts.length !== 2)
      .map((parts) => parts.join("/"));
    expect(nested).toEqual([]);
  });

  test("commands are explicit-only in Claude and Codex and use no argument placeholders", () => {
    for (const entry of readdirSync(SKILLS, { withFileTypes: true }).filter((e) => e.isDirectory() && !e.name.startsWith("."))) {
      const { meta, body } = frontmatter(join(SKILLS, entry.name, "SKILL.md"));
      if (meta["disable-model-invocation"] !== true) continue;
      const openai = join(SKILLS, entry.name, "agents/openai.yaml");
      expect(existsSync(openai)).toBe(true);
      expect((Bun.YAML.parse(readFileSync(openai, "utf8")) as any).policy.allow_implicit_invocation).toBe(false);
      expect(body).not.toMatch(/\$ARGUMENTS|\$\d\b/);
    }
  });
});

describe("workflows", () => {
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  for (const file of readdirSync(WORKFLOWS).filter((f) => f.endsWith(".js"))) {
    test(`${file} has a literal meta first and compiles`, () => {
      const src = readFileSync(join(WORKFLOWS, file), "utf8");
      const meta = /^export const meta = (\{[^}]*\})\n/.exec(src);
      expect(meta).not.toBeNull();
      const parsed = new Function(`return (${meta![1]})`)();
      expect(parsed.name).toBe(file.replace(/\.js$/, ""));
      expect(String(parsed.description).length).toBeGreaterThan(10);
      expect(src).not.toMatch(/\bimport\s*\(|^\s*import\s|Date\.now\(|Math\.random\(|new Date\(\)/m);
      expect(() => new AsyncFunction("agent", "pipeline", "parallel", "phase", "log", "args", src.replace(/^export /, ""))).not.toThrow();
    });
  }
});

describe("scaffolder", () => {
  const cases: [string, string[]][] = [
    ["skill", []],
    ["command", ["--argument-hint", "[version]"]],
    ["agent", ["--readonly"]],
    ["hook", ["--event", "PreToolUse"]],
    ["hook", ["--event", "SessionStart", "--claude", "startup", "--codex", "startup|resume"]],
    ["workflow", []],
  ];
  for (const [kind, extra] of cases) {
    test(`new ${kind} ${extra.join(" ")} renders in dry-run`, () => {
      const description = "Use this when testing the scaffolder: it renders every template.";
      const result = Bun.spawnSync(
        [process.execPath, join(ROOT, "scripts/harness/new.ts"), kind, "scaffold-probe", "--description", description, ...extra, "--dry-run"],
        { cwd: ROOT },
      );
      expect(result.stderr.toString()).toBe("");
      expect(result.exitCode).toBe(0);
      expect(result.stdout.toString()).toContain("would create");
    });
  }

  test("rejects an event the harness does not have", () => {
    const result = Bun.spawnSync(
      [process.execPath, join(ROOT, "scripts/harness/new.ts"), "hook", "scaffold-probe", "--description", "x".repeat(30), "--event", "Interrupt", "--claude", "", "--dry-run"],
      { cwd: ROOT },
    );
    expect(result.exitCode).not.toBe(0);
    expect(result.stderr.toString()).toContain("claude has no Interrupt event");
  });
});
