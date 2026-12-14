# Claude Code status line

Status line for Claude Code (`statusLine` and `subagentStatusLine` in `~/.claude/settings.json`).
Plain ESM, zero npm dependencies, Node 20 or newer.

## Files

- `statusline.mjs`: composition root. Reads stdin, gathers facts, renders, prints. Exit code is always 0.
- `render.mjs`: the deep module. `renderStatusLine`, `renderSubagentRows`, `fallbackLine`. Pure, no I/O.
- `facts.mjs`: `gatherFacts(cwd, { timeoutMs, env })`, git and RTK in parallel, plus shell facts (`CLAUDE_CODE_GIT_BASH_PATH` and the per-session Bash/PowerShell counts written by the `shell-usage` hook), never throws.
- `lib/`: private helpers (segments and fitting, formatting, ANSI, git, RTK cache, stdin, exec).
- `tests/`: `node:test` suites and `tests/fixtures/*.json` inputs.

## Test

From the repository root:

```sh
node --test harnesses/claude/statusline/tests/
```

## Install

`oxcatalyst install` links this folder to `~/.claude/statusline`.

## Environment

- `COLUMNS` limits the width (the line keeps 4 columns of margin).
- `NO_COLOR` disables color.
- `OXIDE_RTK_PATH` points at the RTK executable (falls back to `rtk` on PATH). RTK output is cached for 10 seconds in the temp folder, keyed by executable path.
- `CLAUDE_CODE_GIT_BASH_PATH` decides the `sh oxide <release>` / `sh other` segment. When the path no longer exists but an Oxide install does (`~/.oxide/oxide/bash.exe`, or the active release in `~/.oxide/install.json`), the segment is a yellow `sh oxide stale · restart` (restart Claude Code); red `sh MISSING` means no Oxide shell exists at all. `bash N / ps M` turns red when PowerShell calls outnumber Bash calls.
- `CLAUDE_STATUSLINE_NOW` pins the clock (epoch milliseconds), used by tests.
