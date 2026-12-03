/** Check the Ruflo hook runtime resolver, its fail-open runner, and the inventory wiring of the translated hooks. */
import { afterAll, describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { readInventory } from "../../scripts/harness/lib.ts";
import { RUFLO_VERSION } from "../../ai/shared/mcp/ruflo/start.mjs";
import { rufloHookCommand, runOnce, runRufloHooks } from "../../ai/shared/hooks/ruflo.mjs";

const dir = mkdtempSync(join(tmpdir(), "ruflo-hooks-test-"));
afterAll(() => rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }));

/** A stand-in for the Ruflo CLI: behaviour is chosen by STUB_MODE, the event arrives on stdin. */
const STUB = join(dir, "cli.mjs");
writeFileSync(
  STUB,
  [
    'import { readFileSync } from "node:fs";',
    'const [, , , sub] = process.argv;',
    'const event = JSON.parse(readFileSync(0, "utf8") || "{}");',
    'const modes = JSON.parse(process.env.STUB_MODES || "{}");',
    'const mode = sub in modes ? modes[sub] : process.env.STUB_MODE;',
    'if (mode === "deny") { process.stderr.write("blocked by rule\\n"); process.exit(2); }',
    'if (mode === "context") {',
    '  process.stdout.write(JSON.stringify({ hookSpecificOutput: { hookEventName: "PreToolUse", additionalContext: `${sub} saw ${event.tool_input?.command}` } }) + "\\n");',
    '  process.exit(0);',
    "}",
    'if (mode === "hang") setTimeout(() => {}, 10000);',
    'else if (mode === "fail") process.exit(1);',
    'else process.exit(0);',
    "",
  ].join("\n"),
);
const event = { hook_event_name: "PreToolUse", tool_name: "Bash", tool_input: { command: "ls" } };
const stub = (mode: string) => ({ XAVIER_RUFLO_CLI: STUB, STUB_MODE: mode });
/** A stub run where each subcommand gets its own mode, so one run can mix a deny with allows. */
const stubByCommand = (modes: Record<string, string>) => ({ XAVIER_RUFLO_CLI: STUB, STUB_MODES: JSON.stringify(modes) });

describe("Ruflo hook runtime resolver", () => {
  test("falls back to the pinned npx release when XAVIER_RUFLO_CLI is unset", () => {
    const args = ["-y", `ruflo@${RUFLO_VERSION}`, "hooks", "pre-bash"];
    // On Windows npx is a .cmd shim: the whole constant command goes to the shell as one string.
    expect(rufloHookCommand("pre-bash", {}, "win32")).toEqual({
      command: `npx -y ruflo@${RUFLO_VERSION} hooks pre-bash`,
      args: [],
      shell: true,
    });
    expect(rufloHookCommand("pre-bash", {}, "linux")).toEqual({ command: "npx", args, shell: false });
    expect(RUFLO_VERSION).toBe("3.80.12");
  });

  test("refuses a subcommand that is not a plain word", () => {
    expect(() => rufloHookCommand("pre-bash; rm -rf x", {}, "win32")).toThrow();
  });

  test("runs the Xavier-bundled CLI without a shell when it exists", () => {
    expect(rufloHookCommand("route", { XAVIER_RUFLO_CLI: STUB }, "win32")).toEqual({
      command: process.execPath,
      args: [STUB, "hooks", "route"],
      shell: false,
    });
  });

  test("is absent when XAVIER_RUFLO_CLI names a missing file", () => {
    expect(rufloHookCommand("route", { XAVIER_RUFLO_CLI: join(dir, "missing.mjs") }, "linux")).toBeNull();
  });
});

describe("Ruflo hook runner", () => {
  test("a runtime exit 2 denies with its stderr as the reason", async () => {
    expect(await runRufloHooks(["pre-bash"], event, { budgetMs: 5000, env: stub("deny") })).toEqual({
      deny: "blocked by rule",
    });
  });

  test("exit 0 with additionalContext JSON becomes model context", async () => {
    expect(await runRufloHooks(["pre-bash"], event, { budgetMs: 5000, env: stub("context") })).toEqual({
      context: "pre-bash saw ls",
    });
  });

  test("exit 0 with no output allows the call", async () => {
    expect(await runRufloHooks(["pre-bash"], event, { budgetMs: 5000, env: stub("") })).toBeNull();
  });

  test("fails open on a runtime error", async () => {
    expect(await runRufloHooks(["pre-bash"], event, { budgetMs: 5000, env: stub("fail") })).toBeNull();
  });

  test("fails open and returns within the budget when the runtime hangs", async () => {
    const started = Date.now();
    expect(await runRufloHooks(["pre-bash"], event, { budgetMs: 400, env: stub("hang") })).toBeNull();
    expect(Date.now() - started).toBeLessThan(4000);
  });

  test("fails open when Xavier is absent, without starting anything", async () => {
    const started = Date.now();
    const absent = { XAVIER_RUFLO_CLI: join(dir, "missing.mjs") };
    expect(await runRufloHooks(["route"], event, { budgetMs: 5000, env: absent })).toBeNull();
    expect(Date.now() - started).toBeLessThan(2000);
  });

  test("a multi-subcommand run joins the context of each subcommand in order", async () => {
    const modes = { "compact-auto": "context", "session-end": "context" };
    expect(await runRufloHooks(["compact-auto", "session-end"], event, { budgetMs: 5000, env: stubByCommand(modes) })).toEqual({
      context: "compact-auto saw ls\nsession-end saw ls",
    });
  });

  test("a deny in the first subcommand stops the run before the second subcommand", async () => {
    const modes = { "compact-auto": "deny", "session-end": "context" };
    expect(await runRufloHooks(["compact-auto", "session-end"], event, { budgetMs: 5000, env: stubByCommand(modes) })).toEqual({
      deny: "blocked by rule",
    });
  });

  test("a deny in the second subcommand is reported after the first subcommand ran", async () => {
    const modes = { "compact-auto": "context", "session-end": "deny" };
    expect(await runRufloHooks(["compact-auto", "session-end"], event, { budgetMs: 5000, env: stubByCommand(modes) })).toEqual({
      deny: "blocked by rule",
    });
  });

  test("the allow path of a multi-subcommand run is an allow when both subcommands exit 0 with no output", async () => {
    const modes = { "compact-auto": "", "session-end": "" };
    expect(await runRufloHooks(["compact-auto", "session-end"], event, { budgetMs: 5000, env: stubByCommand(modes) })).toBeNull();
  });

  test("subcommands share one budget: a hang in the first leaves nothing for the second", async () => {
    const started = Date.now();
    const modes = { "compact-auto": "hang", "session-end": "context" };
    expect(await runRufloHooks(["compact-auto", "session-end"], event, { budgetMs: 400, env: stubByCommand(modes) })).toBeNull();
    expect(Date.now() - started).toBeLessThan(4000);
  });
});

/** Whether a process id is still running. */
const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

describe.skipIf(process.platform !== "win32")("Ruflo hook runner on Windows", () => {
  test("a timed-out run ends the whole process tree, so no grandchild keeps the output pipes open", async () => {
    // The npx path runs through cmd.exe: cmd.exe -> node (this tree script) -> node (the grandchild).
    const tree = join(dir, "tree.mjs");
    const pids = join(dir, "tree-pids.json");
    writeFileSync(
      tree,
      [
        'import { spawn } from "node:child_process";',
        'import { writeFileSync } from "node:fs";',
        'const child = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "inherit" });',
        "writeFileSync(process.argv[2], JSON.stringify([process.pid, child.pid]));",
        "setInterval(() => {}, 1000);",
        "",
      ].join("\n"),
    );
    const spec = { command: `"${process.execPath}" "${tree}" "${pids}"`, args: [], shell: true };
    let found: number[] = [];
    try {
      expect(await runOnce(spec, event, dir, process.env, 4000)).toBeNull();
      for (let i = 0; i < 50 && found.length === 0; i++) {
        try {
          found = JSON.parse(readFileSync(pids, "utf8"));
        } catch {
          await Bun.sleep(100);
        }
      }
      expect(found.length).toBe(2);
      let stillRunning: number[] = [];
      for (let i = 0; i < 50; i++) {
        stillRunning = found.filter(alive);
        if (stillRunning.length === 0) break;
        await Bun.sleep(100);
      }
      expect(stillRunning).toEqual([]);
    } finally {
      for (const pid of found) {
        if (alive(pid)) process.kill(pid);
      }
    }
  }, 20000);
});

describe("translated Ruflo hooks in the inventory", () => {
  const hooks = readInventory().filter((hook) => hook.id.startsWith("ruflo-"));

  test("cover the upstream events the task names", () => {
    const events = new Set(hooks.map((hook) => hook.event));
    for (const event of ["PreToolUse", "PostToolUse", "PreCompact", "SessionStart", "Stop", "UserPromptSubmit"]) {
      expect(events.has(event), event).toBe(true);
    }
  });

  test("every translated hook has a check that names its PASS line and ignores other events", async () => {
    expect(hooks.length).toBe(8);
    for (const hook of hooks) {
      const mod = await import(`../../ai/shared/hooks/checks/${hook.id}.mjs`);
      expect(typeof mod.PASS, hook.id).toBe("string");
      expect(mod.PASS.startsWith(`${hook.id}:`), hook.id).toBe(true);
      const other = { hook_event_name: "NotARealEvent", tool_name: "Other", prompt: "x", cwd: dir };
      expect(await mod.check(other), hook.id).toBeNull();
    }
  });
});
