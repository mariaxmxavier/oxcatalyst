#!/usr/bin/env node
/**
 * Claude Code status line: composition root only.
 *
 * Herdr runs `statusline.mjs --facts` (no stdin): one plain line "oxide <release> │ rtk ⇣<saved> <pct>%",
 * within a second, exit 0.
 *
 * settings.json runs:
 *   statusLine:         node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs"
 *   subagentStatusLine: node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs" --subagent
 *
 * Reads the JSON on stdin, gathers facts (git, RTK) in parallel, renders and prints. Fail-soft:
 * the exit code is always 0, and a watchdog prints a plain fallback line if facts take too long.
 * Environment: COLUMNS limits the width, NO_COLOR disables color, CLAUDE_STATUSLINE_NOW pins the clock.
 */
import { gatherFacts } from "./facts.mjs";
import { fallbackLine, renderStatusLine, renderSubagentRows } from "./render.mjs";
import { readInput } from "./lib/stdin.mjs";
import { factsLine } from "./lib/oxide-status.mjs";
import { readRtkFacts } from "./lib/rtk.mjs";
import { readShellFacts } from "./lib/shell.mjs";

const GIT_TIMEOUT_MS = 1000;
const WATCHDOG_MS = 2500;
const FACTS_TIMEOUT_MS = 700;
const FACTS_WATCHDOG_MS = 900;

function write(text, done) {
  if (text) process.stdout.write(`${text}\n`, done);
  else if (done) done();
}

function options(env) {
  const now = Number(env.CLAUDE_STATUSLINE_NOW);
  const columns = Number(env.COLUMNS);
  return {
    now: Number.isFinite(now) && now > 0 ? now : Date.now(),
    columns: Number.isFinite(columns) && columns > 0 ? columns : undefined,
    color: !env.NO_COLOR,
  };
}

/** --facts: the Oxide and RTK line for Herdr. Never throws, never waits past FACTS_WATCHDOG_MS. */
async function printFacts(env) {
  const color = !env.NO_COLOR;
  const timer = (ms, value) => new Promise((resolve) => setTimeout(resolve, ms, value).unref());
  let line = factsLine({}, { color });
  try {
    const shell = readShellFacts(env);
    const rtk = await Promise.race([readRtkFacts({ env, timeoutMs: FACTS_TIMEOUT_MS }), timer(FACTS_WATCHDOG_MS, undefined)]);
    line = factsLine({ shell, rtk }, { color });
  } catch {
    // Keep the fallback line.
  }
  // Exit now: a slow RTK child may still be running, and it must not hold the process open.
  write(line, () => process.exit(0));
}

async function main(argv, env) {
  if (argv.includes("--facts")) {
    await printFacts(env);
    return;
  }
  const input = readInput();
  if (!input) return;
  const opts = options(env);

  if (argv.includes("--subagent")) {
    write(renderSubagentRows(input, opts));
    return;
  }

  const watchdog = setTimeout(() => {
    write(fallbackLine(input), () => process.exit(0));
  }, WATCHDOG_MS);
  watchdog.unref();

  try {
    const cwd = input.workspace?.current_dir ?? input.cwd;
    const facts = await gatherFacts(cwd, { timeoutMs: GIT_TIMEOUT_MS, env, sessionId: input.session_id });
    write(renderStatusLine(input, facts, opts));
  } catch (error) {
    process.stderr.write(`statusline: ${error?.message ?? error}\n`);
    write(fallbackLine(input));
  } finally {
    clearTimeout(watchdog);
  }
}

try {
  await main(process.argv.slice(2), process.env);
} catch {
  // Never fail the status line.
}
process.exitCode = 0;

