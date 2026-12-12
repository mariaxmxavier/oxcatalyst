/**
 * Conformance tests for the Claude Code harness: settings.json against the vendored schema and the
 * shared renders (hooks, permissions), every hook through run-claude.mjs with its fixtures, and the
 * shared skill and agent catalog.
 */
import { describe, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, readFileSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import Ajv from "ajv";
import { buildEvent, cleanup, fixturesFor, runHook, tempDir, writeFiles } from "./hook-fixtures.ts";
import {
  boundTo,
  HOOKS_DIR,
  CLAUDE_SCHEMAS,
  CLAUDE_SETTINGS,
  ROOT,
  readInventory,
  readJson,
  readPermissions,
  renderClaudePermissions,
  renderClaudeSettings,
} from "../../scripts/harness/lib.ts";

const ajv = new Ajv({ strict: false, allErrors: true });
const hooksSchema = readJson(join(CLAUDE_SCHEMAS, "claude-code-hooks.schema.json"));
ajv.addSchema(hooksSchema, "hooks");
const settings = readJson(CLAUDE_SETTINGS);
const inventory = readInventory();
const permissions = readPermissions();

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
    expect(settings.hooks).toEqual(renderClaudeSettings(settings, inventory, permissions).hooks);
  });

  test("permissions block matches the policy render", () => {
    expect(settings.permissions).toEqual(renderClaudePermissions(permissions));
  });

  test("render keeps every other key as written", () => {
    expect(settings).toEqual(renderClaudeSettings(settings, inventory, permissions));
  });
});

describe("permissions render", () => {
  test("binds only rules with a claude rule, grouped by decision", () => {
    const rendered = renderClaudePermissions({
      defaultMode: { claude: "auto", codex: "on-request" },
      rules: [
        { id: "a", decision: "allow", description: "", rule: { claude: "Bash(a:*)" } },
        { id: "b", decision: "deny", description: "", rule: { claude: "Read(./b)" } },
        { id: "c", decision: "allow", description: "", rule: { codex: "c" } },
        { id: "d", decision: "allow", description: "", rule: {} },
      ],
    });
    expect(rendered).toEqual({ defaultMode: "auto", allow: ["Bash(a:*)"], deny: ["Read(./b)"] });
  });

  test("rejects a duplicate claude rule", () => {
    const rule = { decision: "allow" as const, description: "", rule: { claude: "Read(**)" } };
    expect(() => renderClaudePermissions({ rules: [{ id: "a", ...rule }, { id: "b", ...rule }] })).toThrow(
      "duplicate claude allow rule",
    );
  });

  test("every policy rule has a description", () => {
    for (const rule of permissions.rules) expect(rule.description.length).toBeGreaterThan(10);
  });

  test("binds SendMessage once the vendored settings schema accepts it", () => {
    const schema = readJson(join(CLAUDE_SCHEMAS, "claude-code-settings.schema.json"));
    const accepts = new Ajv({ strict: false }).compile(schema.$defs.permissionRule)("SendMessage");
    const rule = permissions.rules.find((entry) => entry.id === "send-message");
    expect(rule).toBeDefined();
    if (accepts) expect(rule!.rule.claude).toBe("SendMessage");
    else expect(rule!.rule.claude).toBeUndefined();
  });
});

describe("hooks", () => {
  const configDir = mkdtempSync(join(tmpdir(), "claude-harness-"));
  symlinkSync(HOOKS_DIR, join(configDir, "hooks"), process.platform === "win32" ? "junction" : "dir");

  const registered = new Map<string, string>();
  for (const [event, groups] of Object.entries(settings.hooks as Record<string, any[]>)) {
    for (const group of groups) for (const hook of group.hooks) registered.set(hook.command, event);
  }

  for (const intent of boundTo(inventory, "claude")) {
    const command = [...registered.keys()].find((c) => c.endsWith(` ${intent.id}`));
    const fixtures = fixturesFor(intent.id).filter(({ fixture }) => fixture.harnesses?.includes("claude") ?? true);

    test(`${intent.id} is registered and has fixtures`, () => {
      expect(command).toBeDefined();
      if (!["PreCompact", "Notification"].includes(intent.event) && !["compact-restore", "desktop-notify-stop"].includes(intent.id)) expect(fixtures.some(({ fixture }) => fixture.expect !== "allow")).toBe(true);
    });

    for (const { name, fixture } of fixtures) {
      test.skipIf(intent.id === 'python-format' && fixture.expect === 'context' && !Bun.which('black'))(intent.id + ": " + name, () => {
        const cwd = tempDir("claude-hook-cwd-");
        try {
          writeFiles(cwd, fixture.files);
          const validateInput = validator(`${intent.event}Input`);
          const input = buildEvent(intent.event, fixture, cwd, (validateInput.schema as any).properties ?? {});
          expect(validateInput(input) ? [] : validateInput.errors).toEqual([]);

          const result = runHook(
            { command: command! },
            { cwd, env: { ...process.env, CLAUDE_CONFIG_DIR: configDir }, stdin: JSON.stringify(input) },
          );
          const stdout = result.stdout;
          expect(result.stderr).toBe("");
          expect(result.exitCode).toBe(0);

          if (intent.event === "PreCompact") {
            expect(stdout).toBe("");
            return;
          }
          const output = JSON.parse(stdout);
          const validateOutput = validator(`${intent.event}Output`);
          expect(validateOutput(output) ? [] : validateOutput.errors).toEqual([]);
          expect(output.systemMessage.trim().length).toBeGreaterThan(0);
          if (fixture.expect === "allow") {
            expect(Object.keys(output)).toEqual(["systemMessage"]);
            return;
          }
          if (fixture.expect === "context") {
            expect(output.hookSpecificOutput.additionalContext.trim().length).toBeGreaterThan(0);
          } else if (intent.event === "PreToolUse") {
            expect(output.hookSpecificOutput.permissionDecision).toBe("deny");
            expect(output.hookSpecificOutput.permissionDecisionReason.length).toBeGreaterThan(0);
          } else {
            expect(output.decision).toBe("block");
            expect(output.reason.length).toBeGreaterThan(0);
          }
        } finally {
          cleanup(cwd);
        }
      }, 30000); // python-format runs Black, which can take seconds on a cold start
    }
  }

  test("malformed input fails open", () => {
    const result = Bun.spawnSync(["node", join(HOOKS_DIR, "run-claude.mjs"), "uv-preference"], {
      stdin: new TextEncoder().encode("not json"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });

  test("unknown hook id fails open", () => {
    const result = Bun.spawnSync(["node", join(HOOKS_DIR, "run-claude.mjs"), "../escape"], {
      stdin: new TextEncoder().encode("{}"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });

  test("helper modules beside the checks are not runnable as hook ids", () => {
    for (const id of ["message", "notification", "run-codex", "notify-codex"]) {
      const result = Bun.spawnSync(["node", join(HOOKS_DIR, "run-claude.mjs"), id], {
        stdin: new TextEncoder().encode('{"hook_event_name":"Stop"}'),
      });
      expect(result.exitCode).toBe(0);
      expect(result.stdout.toString()).toBe("");
      expect(result.stderr.toString()).toContain("invalid hook id");
    }
  });
});

describe("catalog", () => {
  const skillsDir = join(ROOT, "skills");
  const agentsDir = join(ROOT, "agents");

  test("every skill folder has SKILL.md whose name matches the folder", () => {
    for (const entry of readdirSync(skillsDir, { withFileTypes: true })) {
      if (!entry.isDirectory() || entry.name.startsWith(".")) continue;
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


