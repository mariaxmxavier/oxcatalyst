/**
 * Xavier UI autostart: the SessionStart check that opens the xavier-cli UI in its own window once.
 * Every test injects the process spawn and the tasklist probe, so no window is ever opened.
 */
import { afterAll, describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { check } from "../../ai/shared/hooks/checks/xavier-ui-autostart.mjs";
import {
  LOCK_TTL_MS,
  autostartEnabled,
  ensureXavierUi,
  launchSpec,
  launcherPath,
  rowsMatch,
  xavierHome,
} from "../../ai/shared/hooks/xavier-ui.mjs";

const made: string[] = [];
afterAll(() => {
  for (const dir of made) rmSync(dir, { recursive: true, force: true });
});

/** A dotfiles root beside a xavier-cli checkout that has the launcher script. */
function sandbox({ withLauncher = true } = {}) {
  const root = mkdtempSync(join(tmpdir(), "xavier-ui-test-"));
  made.push(root);
  const dotfilesRoot = join(root, "dotfiles");
  const home = join(root, "xavier-cli");
  if (withLauncher) {
    mkdirSync(join(home, "scripts", "xavier"), { recursive: true });
    writeFileSync(launcherPath(home), "# launcher\n");
  }
  return { dotfilesRoot, home, lockPath: join(root, "autostart.lock") };
}

type Spawned = { command: string; args: string[]; options: Record<string, unknown> };

function recorder() {
  const spawned: Spawned[] = [];
  let unrefs = 0;
  const spawnProcess = (command: string, args: string[], options: Record<string, unknown>) => {
    spawned.push({ command, args, options });
    return {
      on() {},
      unref() {
        unrefs += 1;
      },
    };
  };
  return { spawned, spawnProcess, unrefs: () => unrefs };
}

const NOT_RUNNING = 'INFO: No tasks are running which match the specified criteria.';
const RUNNING = '"powershell.exe","4242","Console","1","52,004 K"';

describe("opt-out", () => {
  test("the autostart is on unless XAVIER_UI_AUTOSTART is 0, false, off or no", () => {
    expect(autostartEnabled({})).toBe(true);
    expect(autostartEnabled({ XAVIER_UI_AUTOSTART: "1" })).toBe(true);
    for (const value of ["0", "false", "OFF", " no "]) {
      expect(autostartEnabled({ XAVIER_UI_AUTOSTART: value })).toBe(false);
    }
  });

  test("sessions inside an Orca terminal or Xavier worker never autostart", () => {
    expect(autostartEnabled({ ORCA_TERMINAL_HANDLE: "term_1" })).toBe(false);
    expect(autostartEnabled({ ORCA_AGENT_SESSION_SPAWN_TOKEN: "t" })).toBe(false);
  });

  test("a disabled autostart never probes or launches", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = ensureXavierUi({
      env: { XAVIER_UI_AUTOSTART: "0", XAVIER_CLI_HOME: home },
      dotfilesRoot,
      platform: "win32",
      runTasklist: () => {
        throw new Error("tasklist must not run");
      },
      spawnProcess,
      lockPath,
    });
    expect(result.status).toBe("disabled");
    expect(spawned).toEqual([]);
    expect(existsSync(lockPath)).toBe(false);
  });
});

describe("location", () => {
  test("XAVIER_CLI_HOME wins, trimmed; otherwise the sibling xavier-cli folder of the dotfiles checkout", () => {
    expect(xavierHome({ XAVIER_CLI_HOME: "  /opt/xavier  " }, "/repos/dotfiles")).toBe("/opt/xavier");
    expect(xavierHome({}, "/repos/config/dotfiles")).toBe(resolve("/repos/config/xavier-cli"));
  });

  test("the launcher is scripts/xavier/start-xavier-ui.ps1 under the checkout", () => {
    expect(launcherPath("/repos/xavier-cli")).toBe(join("/repos/xavier-cli", "scripts", "xavier", "start-xavier-ui.ps1"));
  });

  test("a missing launcher is reported without a probe or a launch", () => {
    const { dotfilesRoot, home, lockPath } = sandbox({ withLauncher: false });
    const { spawned, spawnProcess } = recorder();
    const result = ensureXavierUi({
      env: { XAVIER_CLI_HOME: home },
      dotfilesRoot,
      platform: "win32",
      runTasklist: () => {
        throw new Error("tasklist must not run");
      },
      spawnProcess,
      lockPath,
    });
    expect(result.status).toBe("missing");
    expect(spawned).toEqual([]);
  });

  test("off Windows the launcher (PowerShell) is not started", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = ensureXavierUi({ env: { XAVIER_CLI_HOME: home }, dotfilesRoot, platform: "linux", spawnProcess, lockPath });
    expect(result.status).toBe("unsupported");
    expect(spawned).toEqual([]);
  });
});

describe("detection", () => {
  test("a CSV row from tasklist means the window exists; the INFO line means it does not", () => {
    expect(rowsMatch(`${RUNNING}\r\n`)).toBe(true);
    expect(rowsMatch(`${NOT_RUNNING}\r\n`)).toBe(false);
    expect(rowsMatch("")).toBe(false);
  });

  test("an already running UI is detected and nothing is launched", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = ensureXavierUi({
      env: { XAVIER_CLI_HOME: home },
      dotfilesRoot,
      platform: "win32",
      runTasklist: () => RUNNING,
      spawnProcess,
      lockPath,
    });
    expect(result.status).toBe("running");
    expect(spawned).toEqual([]);
    expect(existsSync(lockPath)).toBe(false);
  });

  test("a failed probe is reported and never launches a possible duplicate", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = ensureXavierUi({
      env: { XAVIER_CLI_HOME: home },
      dotfilesRoot,
      platform: "win32",
      runTasklist: () => {
        throw new Error("tasklist exited 1");
      },
      spawnProcess,
      lockPath,
    });
    expect(result.status).toBe("failed");
    expect(result.message).toContain("tasklist exited 1");
    expect(spawned).toEqual([]);
  });
});

describe("launch", () => {
  test("launches once in a new console window, detached and unreferenced", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess, unrefs } = recorder();
    const result = ensureXavierUi({
      env: { XAVIER_CLI_HOME: home },
      dotfilesRoot,
      platform: "win32",
      runTasklist: () => NOT_RUNNING,
      spawnProcess,
      lockPath,
      now: 1_000,
    });
    expect(result.status).toBe("launching");
    expect(spawned).toHaveLength(1);
    expect(spawned[0].command).toBe("powershell.exe");
    expect(spawned[0].options).toMatchObject({ detached: true, stdio: "ignore", windowsHide: true });
    expect(spawned[0].args.join(" ")).toContain("start-xavier-ui.ps1");
    expect(unrefs()).toBe(1);
    expect(existsSync(lockPath)).toBe(true);
  });

  test("a second session starting while the first launch is pending does not open another window", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const env = { XAVIER_CLI_HOME: home };
    const common = { env, dotfilesRoot, platform: "win32", runTasklist: () => NOT_RUNNING, spawnProcess, lockPath };
    expect(ensureXavierUi({ ...common, now: 1_000 }).status).toBe("launching");
    expect(ensureXavierUi({ ...common, now: 2_000 }).status).toBe("pending");
    expect(spawned).toHaveLength(1);
  });

  test("a stale lock is taken over, so a launch that never showed a window is retried", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const common = { env: { XAVIER_CLI_HOME: home }, dotfilesRoot, platform: "win32", runTasklist: () => NOT_RUNNING, spawnProcess, lockPath };
    expect(ensureXavierUi({ ...common, now: 1_000 }).status).toBe("launching");
    expect(ensureXavierUi({ ...common, now: 1_000 + LOCK_TTL_MS + 1 }).status).toBe("launching");
    expect(spawned).toHaveLength(2);
  });

  test("a spawn failure is reported, releases the lock, and the next session retries", () => {
    const { dotfilesRoot, home, lockPath } = sandbox();
    const common = { env: { XAVIER_CLI_HOME: home }, dotfilesRoot, platform: "win32", runTasklist: () => NOT_RUNNING, lockPath, now: 1_000 };
    const failed = ensureXavierUi({
      ...common,
      spawnProcess: () => {
        throw new Error("spawn EPERM");
      },
    });
    expect(failed.status).toBe("failed");
    expect(failed.message).toBe("spawn EPERM");
    expect(existsSync(lockPath)).toBe(false);

    const { spawned, spawnProcess } = recorder();
    expect(ensureXavierUi({ ...common, spawnProcess }).status).toBe("launching");
    expect(spawned).toHaveLength(1);
  });

  test("the PowerShell command quotes a launcher path that contains an apostrophe", () => {
    const spec = launchSpec("C:\\Work\\Ann's Tools\\xavier-cli\\scripts\\xavier\\start-xavier-ui.ps1", "C:\\Work\\Ann's Tools\\xavier-cli");
    const command = spec.args[spec.args.length - 1];
    expect(spec.command).toBe("powershell.exe");
    expect(command).toContain("Start-Process -FilePath powershell.exe");
    expect(command).toContain("Ann''s Tools");
    expect(command).toContain("'-File'");
  });
});

describe("the SessionStart check", () => {
  const session = { hook_event_name: "SessionStart", source: "startup" };

  test("only SessionStart events are handled", () => {
    const { spawned, spawnProcess } = recorder();
    expect(check({ hook_event_name: "Stop" }, { env: { XAVIER_CLI_HOME: "/nowhere" }, platform: "win32", spawnProcess })).toBeNull();
    expect(spawned).toEqual([]);
  });

  test("a launch reports one message and allows the session", () => {
    const { home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = check(session, {
      env: { XAVIER_CLI_HOME: home },
      platform: "win32",
      runTasklist: () => NOT_RUNNING,
      spawnProcess,
      lockPath,
    });
    expect(result).toEqual({ message: "Xavier UI starting in its own window" });
    expect(spawned).toHaveLength(1);
  });

  test("an already running UI adds no message and launches nothing", () => {
    const { home, lockPath } = sandbox();
    const { spawned, spawnProcess } = recorder();
    const result = check(session, { env: { XAVIER_CLI_HOME: home }, platform: "win32", runTasklist: () => RUNNING, spawnProcess, lockPath });
    expect(result).toBeNull();
    expect(spawned).toEqual([]);
  });

  test("a missing launcher tells the user where to check", () => {
    expect(check(session, {
      env: { XAVIER_CLI_HOME: "/missing" },
      platform: "win32",
      fileExists: () => false,
    })).toEqual({ message: "Xavier UI launcher missing. Check the Xavier checkout or XAVIER_CLI_HOME." });
  });

  test("a failure becomes a message, never an error that would block the session", () => {
    const { home, lockPath } = sandbox();
    const result = check(session, {
      env: { XAVIER_CLI_HOME: home },
      platform: "win32",
      runTasklist: () => NOT_RUNNING,
      spawnProcess: () => {
        throw new Error("no powershell");
      },
      lockPath,
    });
    expect(result).toEqual({ message: "xavier-ui-autostart: could not start Xavier UI (no powershell)" });
  });
});
