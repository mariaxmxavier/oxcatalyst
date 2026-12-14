#!/usr/bin/env node
/**
 * Claude Code status line: composition root only.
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

const GIT_TIMEOUT_MS = 1000;
const WATCHDOG_MS = 2500;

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

async function main(argv, env) {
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

