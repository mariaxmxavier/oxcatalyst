/**
 * Hook fixtures shared by the Claude and Codex conformance tests.
 *
 * A fixture is tests/ai/fixtures/hooks/<id>/<expect>-<case>.json:
 *   command    shortcut for tool_name "Bash" with tool_input.command
 *   input      other event fields, merged last (tool_name, tool_input, source, prompt, ...)
 *   files      files written into the temporary working directory before the hook runs
 *   expect     "allow" (no output), "deny" or "context"
 *   harnesses  optional subset of the harnesses the hook is bound to
 *
 * buildEvent fills every field the harness's input schema requires with a neutral value, keeps
 * only the fields that schema declares (Codex schemas reject unknown fields), then applies the
 * fixture's own fields.
 */
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { ROOT, readJson } from "../../scripts/harness/lib.ts";

export const FIXTURES = join(ROOT, "tests/ai/fixtures/hooks");
/**
 * The Ruflo CLI stand-in. Conformance runs set XAVIER_RUFLO_CLI to it, so the Ruflo hooks never
 * start the pinned npm release during tests.
 */
export const RUFLO_STUB = join(ROOT, "tests/ai/fixtures/ruflo/cli.mjs");
export const EXPECTATIONS = ["allow", "deny", "context"] as const;

export type Fixture = {
  command?: string;
  input?: Record<string, unknown>;
  files?: Record<string, string>;
  expect: (typeof EXPECTATIONS)[number];
  harnesses?: string[];
};

export function fixturesFor(id: string): { name: string; fixture: Fixture }[] {
  const dir = join(FIXTURES, id);
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((file) => file.endsWith(".json"))
    .sort()
    .map((file) => ({ name: file.replace(/\.json$/, ""), fixture: readJson(join(dir, file)) as Fixture }));
}

const NEUTRAL: Record<string, unknown> = {
  session_id: "00000000-0000-0000-0000-000000000000",
  permission_mode: "default",
  model: "test-model",
  turn_id: "turn-test",
  tool_use_id: "toolu_test",
  tool_response: {},
  source: "startup",
  prompt: "",
  stop_hook_active: false,
  last_assistant_message: "",
  agent_id: "agent-test",
  agent_type: "general-purpose",
  trigger: "manual",
  custom_instructions: null,
  reason: "other",
};

/** A schema-shaped event for one harness. `properties` is the input schema's property map. */
export function buildEvent(event: string, fixture: Fixture, cwd: string, properties: Record<string, unknown>) {
  const tool = fixture.command === undefined ? {} : { tool_name: "Bash", tool_input: { command: fixture.command } };
  const candidate: Record<string, unknown> = {
    ...NEUTRAL,
    transcript_path: join(cwd, "transcript.jsonl"),
    cwd,
    hook_event_name: event,
    ...tool,
  };
  const declared = Object.fromEntries(Object.entries(candidate).filter(([key]) => key in properties));
  return { ...declared, ...(fixture.input ?? {}) };
}

export function writeFiles(cwd: string, files: Record<string, string> = {}) {
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(dirname(join(cwd, name)), { recursive: true });
    writeFileSync(join(cwd, name), content);
  }
}

export const tempDir = (prefix: string) => mkdtempSync(join(tmpdir(), prefix));

/**
 * Git Bash on Windows, as Claude Code uses for hook commands. A bare `bash` there may be WSL, which
 * sees a different PATH (no Windows node). CLAUDE_CODE_GIT_BASH_PATH wins, as it does in Claude.
 */
function posixShell() {
  if (process.platform !== "win32") return "bash";
  const override = process.env.CLAUDE_CODE_GIT_BASH_PATH;
  if (override && existsSync(override)) return override;
  const git = Bun.which("git");
  for (const candidate of git ? [join(dirname(git), "..", "bin", "bash.exe"), join(dirname(git), "bash.exe")] : []) {
    if (existsSync(candidate)) return candidate;
  }
  return "bash";
}

/**
 * Run a registered hook handler the way its harness does on this platform: Claude runs `command`
 * in Git Bash (bash elsewhere); Codex runs `commandWindows` in cmd.exe on Windows and `command` in
 * a POSIX shell elsewhere.
 */
export function runHook(
  handler: { command: string; commandWindows?: string },
  options: { cwd: string; env: Record<string, string | undefined>; stdin: string },
) {
  const windowsCmd = process.platform === "win32" && handler.commandWindows;
  const argv = windowsCmd ? ["cmd.exe", "/d", "/s", "/c", `"${handler.commandWindows}"`] : [posixShell(), "-c", handler.command];
  const result = Bun.spawnSync(argv, {
    cwd: options.cwd,
    env: options.env,
    stdin: new TextEncoder().encode(options.stdin),
    ...(windowsCmd ? { windowsVerbatimArguments: true } : {}),
  } as any);
  return { stdout: result.stdout.toString().trim(), stderr: result.stderr.toString(), exitCode: result.exitCode };
}

/**
 * Remove a temporary directory. On Windows a just-exited Git Bash can hold its cwd for a moment
 * (EBUSY); the directory is left for the OS temp cleanup rather than failing the test.
 */
export function cleanup(dir: string) {
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  } catch (error: any) {
    if (process.platform !== "win32" || !["EBUSY", "EPERM"].includes(error?.code)) throw error;
  }
}
