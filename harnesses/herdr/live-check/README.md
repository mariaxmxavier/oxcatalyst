---
okf_version: "0.3"
type: guide
title: Herdr live check
description: Run by hand on native Windows to prove Herdr, Zoetrope and Oxide work together in one real session.
resource: harnesses/herdr/live-check/
---
# Herdr live check

`herdr-live-check.ps1` drives a real Herdr session. It is run by hand and not in CI. Compatibility of the Herdr, Zoetrope and Oxide stack is claimed only after it passes.

## What it checks

1. Starts one Claude **Worker** and one Codex **Worker** in the two panes you give it (`herdr agent start <name> --kind <agent> --pane <id>`).
2. Sends each Worker a prompt that runs a bash command through Oxide and prints a marker (`oxcatalyst-42`), then reads the recent output to confirm the marker printed.
3. Checks that RTK compressed an eligible command (`git status`) in each Worker's output. It reads `rtk gain` (`-Rtk` names the executable, default `rtk`) before and after the prompt and requires the savings report to change. An `RTK: <orig> -> <rewritten>` line only shows a rewrite, so it is not used as proof.
4. Checks that Herdr's JSON is raw: `agent get` and `pane get` print one JSON object, and the Worker's pane reports an agent session of kind `id` for the expected agent.
5. Launches the Zoetrope plugin pane for the focused Claude Worker, with `HERDR_PLUGIN_CONTEXT_JSON` naming that pane, and waits for a `zoe.exe` process that follows the Claude session.

It prints one `ok` line per step and ends with `RESULT: PASS` or `RESULT: FAIL [step] reason`. A failed step stops the run.

## Before you run it

- Herdr is running and reachable as `herdr` on PATH, or set `HERDR_BIN_PATH`.
- Build the Zoetrope plugin: `cargo build --release --manifest-path harnesses/herdr/zoetrope-plugin/Cargo.toml`.
- Install `zoe` (Zoetrope) on PATH.
- Oxide and RTK are installed (`oxcatalyst install`), and Herdr's Claude and Codex integrations are installed.
- Create two Worker panes, for example `herdr pane split --current --direction right --cwd "$PWD" --no-focus`, and note their pane ids.
- Focus the Claude Worker's pane before the zoe step, because the plugin opens the graph for the focused pane.

## Run it

The script needs PowerShell 7 (`pwsh`) and declares `#Requires -Version 7.0`. Windows PowerShell 5.1 (`powershell.exe`) is not supported.

```powershell
pwsh -File harnesses\herdr\live-check\herdr-live-check.ps1 -ClaudePane <claude-pane-id> -CodexPane <codex-pane-id>
```

Optional: `-ClaudeFlags "--model haiku --effort medium"` and `-CodexFlags "-c model=gpt-6-luna -c model_reasoning_effort=medium"` pass extra flags after `--` when the Workers start. `-ZoeWaitSeconds` sets how long to wait for zoe, and `-PromptTimeoutMs` sets how long each prompt may run.

The zoe graph window stays open after the run so you can look at it. Close it yourself.

## Tests

The script's behaviour is covered by stub-driven tests in `harnesses/shared/hooks-rs/tests/herdr_live_check.rs`. They replace Herdr and the Zoetrope plugin with stub executables, so they do not need a real Herdr session:

```powershell
cargo test --manifest-path harnesses/shared/hooks-rs/Cargo.toml --test herdr_live_check
```
