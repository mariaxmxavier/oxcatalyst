import { describe, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import Ajv from "ajv";
import {
  CLAUDE_DIR,
  CLAUDE_SCHEMAS,
  CLAUDE_SETTINGS,
  ROOT,
  readInventory,
  readJson,
  renderClaudeSettings,
} from "../../scripts/harness/lib.ts";

const ajv = new Ajv({ strict: false, allErrors: true });
const hooksSchema = readJson(join(CLAUDE_SCHEMAS, "claude-code-hooks.schema.json"));
ajv.addSchema(hooksSchema, "hooks");
const settings = readJson(CLAUDE_SETTINGS);
const inventory = readInventory();
const FIXTURES = join(ROOT, "tests/ai/fixtures/hooks");

function validator(ref: string) {
  const validate = ajv.getSchema(`hooks#/$defs/${ref}`);
  if (!validate) throw new Error(`missing schema definition ${ref}`);
  return validate;
}

function frontmatter(path: string) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---/.exec(readFileSync(path, "utf8"));
  if (!match) throw new Error(`${path}: no frontmatter`);
  return Bun.YAML.parse(match[1]) as Record<string, unknown>;
}

describe("settings.json", () => {
  test("validates against the vendored settings schema", () => {
    const schema = readJson(join(CLAUDE_SCHEMAS, "claude-code-settings.schema.json"));
    const validate = new Ajv({ strict: false, allErrors: true, validateFormats: false }).compile(schema);
    expect(validate(settings) ? [] : validate.errors).toEqual([]);
  });

  test("hooks block matches the inventory render", () => {
    expect(settings).toEqual(renderClaudeSettings(settings, inventory));
  });
});

describe("hooks", () => {
  const configDir = mkdtempSync(join(tmpdir(), "claude-harness-"));
  symlinkSync(join(CLAUDE_DIR, "hooks"), join(configDir, "hooks"), process.platform === "win32" ? "junction" : "dir");

  const registered = new Map<string, string>();
  for (const [event, groups] of Object.entries(settings.hooks as Record<string, any[]>)) {
    for (const group of groups) for (const hook of group.hooks) registered.set(hook.command, event);
  }

  for (const intent of inventory) {
    const command = [...registered.keys()].find((c) => c.endsWith(` ${intent.id}`));

    test(`${intent.id} is registered and has fixtures`, () => {
      expect(command).toBeDefined();
      expect(readdirSync(join(FIXTURES, intent.id)).length).toBeGreaterThan(0);
    });

    for (const file of readdirSync(join(FIXTURES, intent.id))) {
      test(`${intent.id}: ${basename(file, ".json")}`, () => {
        const fixture = readJson(join(FIXTURES, intent.id, file));
        const cwd = mkdtempSync(join(tmpdir(), "claude-hook-cwd-"));
        try {
          for (const [name, content] of Object.entries(fixture.files as Record<string, string>)) {
            writeFileSync(join(cwd, name), content);
          }
          const input = {
            session_id: "00000000-0000-0000-0000-000000000000",
            transcript_path: join(cwd, "transcript.jsonl"),
            cwd,
            permission_mode: "default",
            hook_event_name: intent.event,
            tool_name: "Bash",
            tool_input: { command: fixture.command },
            tool_use_id: "toolu_test",
          };
          const validateInput = validator(`${intent.event}Input`);
          expect(validateInput(input) ? [] : validateInput.errors).toEqual([]);

          const result = Bun.spawnSync(["bash", "-c", command!], {
            cwd,
            env: { ...process.env, CLAUDE_CONFIG_DIR: configDir },
            stdin: new TextEncoder().encode(JSON.stringify(input)),
          });
          const stdout = result.stdout.toString().trim();
          expect(result.stderr.toString()).toBe("");
          expect(result.exitCode).toBe(0);

          if (fixture.expect === "allow") {
            expect(stdout).toBe("");
            return;
          }
          const output = JSON.parse(stdout);
          const validateOutput = validator(`${intent.event}Output`);
          expect(validateOutput(output) ? [] : validateOutput.errors).toEqual([]);
          expect(output.hookSpecificOutput.permissionDecision).toBe("deny");
          expect(output.hookSpecificOutput.permissionDecisionReason.length).toBeGreaterThan(0);
        } finally {
          rmSync(cwd, { recursive: true, force: true });
        }
      });
    }
  }

  test("malformed input fails open", () => {
    const result = Bun.spawnSync(["node", join(CLAUDE_DIR, "hooks/run.mjs"), "uv-preference"], {
      stdin: new TextEncoder().encode("not json"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });

  test("unknown hook id fails open", () => {
    const result = Bun.spawnSync(["node", join(CLAUDE_DIR, "hooks/run.mjs"), "../escape"], {
      stdin: new TextEncoder().encode("{}"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });
});

describe("catalog", () => {
  const skillsDir = join(ROOT, "ai/shared/skills");
  const agentsDir = join(ROOT, "ai/shared/agents");

  test("every skill folder has SKILL.md whose name matches the folder", () => {
    for (const entry of readdirSync(skillsDir, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      const meta = frontmatter(join(skillsDir, entry.name, "SKILL.md"));
      expect(meta.name).toBe(entry.name);
      expect(String(meta.description ?? "").length).toBeGreaterThan(20);
      expect(["synced", "anthropic-skills"]).not.toContain(entry.name);
    }
  });

  test("every agent has a unique name and a description", () => {
    const names = new Set<string>();
    for (const file of readdirSync(agentsDir).filter((f) => f.endsWith(".md"))) {
      const meta = frontmatter(join(agentsDir, file));
      expect(typeof meta.name).toBe("string");
      expect(String(meta.name)).not.toContain(":");
      expect(names.has(String(meta.name))).toBe(false);
      names.add(String(meta.name));
      expect(String(meta.description ?? "").length).toBeGreaterThan(20);
    }
  });
});
