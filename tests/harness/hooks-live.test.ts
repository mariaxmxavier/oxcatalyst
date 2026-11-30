/**
 * End-to-end hook test: creates a real file in a throwaway git repository and runs every hook
 * registered in ai/harnesses/claude/settings.json through the exact registered command, the way
 * Claude Code does (Git Bash on Windows), to check each is called and answers correctly.
 */
import { afterAll, describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cleanup, RUFLO_STUB, runHook, tempDir } from "./hook-fixtures.ts";

const ROOT = join(import.meta.dir, "../..");
const CLAUDE_DIR = join(ROOT, "ai/harnesses/claude");
const settings = JSON.parse(readFileSync(join(CLAUDE_DIR, "settings.json"), "utf8"));

const configDir = mkdtempSync(join(tmpdir(), "hooks-live-config-"));
symlinkSync(join(CLAUDE_DIR, "hooks"), join(configDir, "hooks"), process.platform === "win32" ? "junction" : "dir");
const cwd = tempDir("hooks-live-cwd-");
Bun.spawnSync(["git", "init", "-q"], { cwd });
afterAll(() => {
  cleanup(cwd);
  cleanup(configDir);
});

const file = join(cwd, "demo.py");
const transcript = join(cwd, "transcript.jsonl");
writeFileSync(file, "x=1\ndef f( a ):\n  return a\n");
writeFileSync(
  transcript,
  `${JSON.stringify({ type: "assistant", message: { content: [{ type: "tool_use", name: "Write", input: { file_path: file, content: "x" } }] } })}\n`,
);

function handler(event: string, id: string) {
  for (const group of settings.hooks[event] ?? []) {
    for (const hook of group.hooks) if (hook.command.endsWith(` ${id}`)) return hook;
  }
  throw new Error(`${id} is not registered for ${event}`);
}

function call(event: string, id: string, fields: Record<string, unknown> = {}) {
  const hook = handler(event, id);
  const started = Date.now();
  const result = runHook(hook, {
    cwd,
    env: { ...process.env, CLAUDE_CONFIG_DIR: configDir, XAVIER_RUFLO_CLI: RUFLO_STUB },
    stdin: JSON.stringify({ session_id: "live", transcript_path: transcript, cwd, hook_event_name: event, ...fields }),
  });
  expect(result.exitCode).toBe(0);
  expect(result.stderr).toBe("");
  expect(Date.now() - started).toBeLessThan(hook.timeout * 1000);
  return result.stdout ? JSON.parse(result.stdout) : null;
}

const write = { tool_name: "Write", tool_input: { file_path: file, content: "x" }, tool_response: {} };

describe("hooks on a created file", () => {
  test("every registered hook runs and answers", () => {
    const sample: Record<string, Record<string, unknown>> = {
      PreToolUse: { tool_name: "Bash", tool_input: { command: "ls" } },
      PostToolUse: write,
      SessionStart: { source: "compact" },
      PreCompact: { trigger: "manual", custom_instructions: "" },
      Notification: { message: "done", notification_type: "idle_prompt" },
      Stop: { stop_hook_active: true },
    };
    for (const [event, groups] of Object.entries(settings.hooks as Record<string, any[]>)) {
      for (const group of groups) {
        for (const hook of group.hooks) {
          const id = hook.command.split(" ").pop();
          const output = call(event, id, sample[event]);
          // PreCompact stdout becomes compaction instructions, so that hook stays silent.
          if (event === "PreCompact") expect(output).toBeNull();
          else expect(output?.systemMessage?.trim().length, `${event} ${id}`).toBeGreaterThan(0);
        }
      }
    }
  }, 60000);

  test("python-format formats the created file and says so", () => {
    if (!Bun.which("black")) return;
    writeFileSync(file, "x=1\ndef f( a ):\n  return a\n");
    const output = call("PostToolUse", "python-format", write);
    expect(readFileSync(file, "utf8")).toBe("x = 1\n\n\ndef f(a):\n    return a\n");
    expect(output.hookSpecificOutput.additionalContext).toContain("Black formatted demo.py");
    expect(output.systemMessage).toBe("python-format: Black formatted demo.py.");
  }, 30000);

  test("python-docstrings reports the missing docstrings", () => {
    const output = call("PostToolUse", "python-docstrings", write);
    if (!output.hookSpecificOutput) return; // no Python interpreter on PATH
    expect(output.hookSpecificOutput.additionalContext).toContain("missing module docstring");
    expect(output.systemMessage).toBe("python-docstrings: Python docstring findings");
  }, 30000);

  test("okf-docs blocks until the created file is documented, then allows", () => {
    const blocked = call("Stop", "okf-docs", { stop_hook_active: false });
    expect(blocked.decision).toBe("block");
    expect(blocked.reason).toContain("demo.py.md (missing)");
    expect(blocked.reason).toContain("index.md (missing)");

    writeFileSync(join(cwd, "demo.py.md"), "---\ntype: Source File\ntitle: demo.py\ndescription: Demo.\nresource: /demo.py\n---\n");
    writeFileSync(join(cwd, "index.md"), '---\nokf_version: "0.3"\n---\n\n# demo\n\n* [demo.py](demo.py.md) - Demo.\n');
    const allowed = call("Stop", "okf-docs", { stop_hook_active: false });
    expect(allowed).toEqual({ systemMessage: "okf-docs: every written file is documented" });
  });

  test("compact-snapshot saves state that compact-restore brings back", () => {
    expect(call("PreCompact", "compact-snapshot", { trigger: "manual", custom_instructions: "" })).toBeNull();
    const restored = call("SessionStart", "compact-restore", { source: "compact" });
    expect(restored.hookSpecificOutput.additionalContext).toContain("Pre-compaction Git snapshot");
    expect(restored.hookSpecificOutput.additionalContext).toContain("demo.py");
  });

  test("Bash hooks deny a sleep loop with a reason and a message", () => {
    const output = call("PreToolUse", "no-poll-loops", { tool_name: "Bash", tool_input: { command: "while true; do sleep 5; done" } });
    expect(output.hookSpecificOutput.permissionDecision).toBe("deny");
    expect(output.systemMessage).toBe("no-poll-loops: sleep loop denied");
  });
});
