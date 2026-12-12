/**
 * Manifest tests for every harness image (ai/harnesses/<harness>/harness.toml): each [[entries]]
 * source exists in the checkout, entry names are unique per harness, and all harnesses install
 * AGENTS.md from the one shared operating manual.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { CLAUDE_DIR, CODEX_DIR, ROOT } from "../../scripts/harness/lib.ts";

type Entry = { name: string; source: string; mode: string; target?: string };

const SHARED_INSTRUCTIONS = "ai/shared/instructions/AGENTS.md";
const manifests: Record<string, Entry[]> = Object.fromEntries(
  Object.entries({ claude: CLAUDE_DIR, codex: CODEX_DIR }).map(([harness, dir]) => [
    harness,
    (Bun.TOML.parse(readFileSync(join(dir, "harness.toml"), "utf8")) as { entries: Entry[] }).entries,
  ]),
);

for (const [harness, entries] of Object.entries(manifests)) {
  describe(`${harness} harness.toml`, () => {
    test("every entry source exists in the repository", () => {
      const missing = entries.filter((entry) => !existsSync(join(ROOT, entry.source)));
      expect(missing.map((entry) => `${entry.name} <- ${entry.source}`)).toEqual([]);
    });

    test("entry names are unique", () => {
      const names = entries.map((entry) => entry.name);
      expect(names.filter((name, i) => names.indexOf(name) !== i)).toEqual([]);
    });
  });
}

describe("codex parity", () => {
  test("skills are child links into ~/.agents/skills, and the generated agents folder is linked", () => {
    expect(manifests.codex.find((entry) => entry.name === "skills")).toMatchObject({
      source: "ai/shared/skills",
      mode: "children",
      target: "${HOME}/.agents/skills",
    });
    expect(manifests.codex.find((entry) => entry.name === "agents/dotfiles")).toMatchObject({
      source: "ai/harnesses/codex/agents",
      mode: "link",
    });
  });

  test("every shared skill folder has a SKILL.md named after the folder, so the children link reaches it", () => {
    const skillsDir = join(ROOT, "ai/shared/skills");
    const folders = readdirSync(skillsDir, { withFileTypes: true }).filter((entry) => entry.isDirectory() && !entry.name.startsWith("."));
    expect(folders.length).toBeGreaterThan(0);
    const names: string[] = [];
    const problems: string[] = [];
    for (const folder of folders) {
      const skill = join(skillsDir, folder.name, "SKILL.md");
      if (!existsSync(skill)) {
        problems.push(`${folder.name}: no SKILL.md`);
        continue;
      }
      const match = /^name:\s*(\S+)\s*$/m.exec(readFileSync(skill, "utf8"));
      if (match?.[1] !== folder.name) problems.push(`${folder.name}: frontmatter name is ${match?.[1] ?? "missing"}`);
      names.push(folder.name);
    }
    expect(problems).toEqual([]);
    expect(names.filter((name, i) => names.indexOf(name) !== i)).toEqual([]);
  });
});

test("every harness links AGENTS.md to the shared operating manual", () => {
  for (const entries of Object.values(manifests)) {
    expect(entries.find((entry) => entry.name === "AGENTS.md")).toMatchObject({
      source: SHARED_INSTRUCTIONS,
      mode: "link",
    });
  }
  expect(existsSync(join(ROOT, SHARED_INSTRUCTIONS))).toBe(true);
});
