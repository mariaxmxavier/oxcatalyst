/**
 * Conformance tests for the Codex harness: hooks.json against the inventory render, every
 * Codex-bound hook through the exact registered command with its fixtures (input and output
 * validated against the vendored Codex hook schemas).
 */
import { describe, expect, test } from "bun:test";
import { mkdirSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import Ajv from "ajv";
import { buildEvent, cleanup, fixturesFor, runHook, tempDir, writeFiles } from "./hook-fixtures.ts";
import {
  boundTo,
  CODEX_DIR,
  CODEX_HOOKS,
  CODEX_SCHEMAS,
  readInventory,
  readJson,
  renderCodexHooks,
} from "../../scripts/harness/lib.ts";

const inventory = readInventory();
const hooksJson = readJson(CODEX_HOOKS);
const ajv = new Ajv({ strict: false, allErrors: true, validateFormats: false });

/** PreToolUse -> pre-tool-use, matching codex-rs/hooks/schema/generated file names. */
const kebab = (event: string) => event.replace(/[A-Z]/g, (c, i) => `${i ? "-" : ""}${c.toLowerCase()}`);
const schema = (event: string, side: "input" | "output") =>
  readJson(join(CODEX_SCHEMAS, `${kebab(event)}.command.${side}.schema.json`));

describe("hooks.json", () => {
  test("matches the inventory render", () => {
    expect(hooksJson).toEqual(renderCodexHooks(inventory));
  });

  test("every event has a vendored Codex schema", () => {
    for (const event of Object.keys(hooksJson.hooks)) expect(() => schema(event, "input")).not.toThrow();
  });
});

describe("hooks", () => {
  const codexHome = tempDir("codex-harness-");
  mkdirSync(join(codexHome, "hook-adapters"), { recursive: true });
  const kind = process.platform === "win32" ? "junction" : "dir";
  symlinkSync(join(CODEX_DIR, "hooks"), join(codexHome, "hook-adapters", "dotfiles"), kind);

  const registered = new Map<string, { command: string; commandWindows?: string }>();
  for (const groups of Object.values(hooksJson.hooks as Record<string, any[]>)) {
    for (const group of groups) for (const hook of group.hooks) registered.set(hook.command, hook);
  }

  for (const intent of boundTo(inventory, "codex")) {
    const command = [...registered.keys()].find((c) => c.includes(`'${intent.id}'`));
    const fixtures = fixturesFor(intent.id).filter(({ fixture }) => fixture.harnesses?.includes("codex") ?? true);

    test(`${intent.id} is registered and has fixtures`, () => {
      expect(command).toBeDefined();
      if (intent.event !== "PreCompact" && intent.id !== "compact-restore" && intent.id !== "xavier-ui-autostart") expect(fixtures.some(({ fixture }) => fixture.expect !== "allow")).toBe(true);
    });

    for (const { name, fixture } of fixtures) {
      test.skipIf(intent.id === 'python-format' && fixture.expect === 'context' && !Bun.which('black'))(intent.id + ": " + name, () => {
        const cwd = tempDir("codex-hook-cwd-");
        try {
          writeFiles(cwd, fixture.files);
          const inputSchema = schema(intent.event, "input");
          const validateInput = ajv.compile(inputSchema);
          const input = buildEvent(intent.event, fixture, cwd, inputSchema.properties ?? {});
          expect(validateInput(input) ? [] : validateInput.errors).toEqual([]);

          const result = runHook(registered.get(command!)!, {
            cwd,
            env: { ...process.env, CODEX_HOME: codexHome, XAVIER_UI_AUTOSTART: "0" },
            stdin: JSON.stringify(input),
          });
          const stdout = result.stdout;
          expect(result.stderr).toBe("");
          expect(result.exitCode).toBe(0);

          const output = JSON.parse(stdout);
          const validateOutput = ajv.compile(schema(intent.event, "output"));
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
    const result = Bun.spawnSync(["node", join(CODEX_DIR, "hooks/run.mjs"), "harness-session-start"], {
      stdin: new TextEncoder().encode("not json"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });

  test("unknown hook id fails open", () => {
    const result = Bun.spawnSync(["node", join(CODEX_DIR, "hooks/run.mjs"), "../escape"], {
      stdin: new TextEncoder().encode("{}"),
    });
    expect(result.exitCode).toBe(0);
    expect(result.stdout.toString()).toBe("");
  });

  test("never emits blank context or a non-deny permission decision", async () => {
    const { respond } = await import(join(CODEX_DIR, "hooks/run.mjs"));
    expect(respond({ hook_event_name: "SessionStart" }, { context: "  " }, { id: "x" })).toEqual({ systemMessage: "x: ok" });
    expect(respond({ hook_event_name: "PreCompact" }, { deny: "x" }, { id: "x" })).toEqual({ systemMessage: "x: blocked" });
    expect(respond({ hook_event_name: "Stop" }, { deny: "keep going" }, { id: "x" })).toEqual({
      systemMessage: "x: blocked",
      decision: "block",
      reason: "keep going",
    });
  });
});


