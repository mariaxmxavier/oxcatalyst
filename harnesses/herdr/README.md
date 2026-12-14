---
okf_version: "0.3"
type: guide
title: How to run Herdr with everything set
description: Install, open and use Herdr with Claude and Codex Workers on native Windows, with the Oxide shell, RTK, the crew profile and the Zoetrope graph.
resource: /harnesses/herdr/README.md
---
# How to run Herdr with everything set

Herdr orchestrates Claude and Codex **Workers** in panes. This page gets the whole stack running on native Windows: Herdr, Zoetrope, Oxide (the shell), RTK, the crew profile and the Zoetrope graph key. Every command below was checked against its `--help` or its source.

## 1. Prerequisites

Run these once, in PowerShell 7 (`pwsh`), then open a new terminal so the new PATH entries apply.

```powershell
dotfiles install --force --verbose      # dot-cli: links config, installs Herdr and Zoetrope into %LOCALAPPDATA%\dotfiles\tools\bin
oxide install --force --verbose         # Oxide shell, RTK and the Claude and Codex shell wiring
oxcatalyst install --force --verbose    # skills, hooks, Herdr integrations, the Zoetrope plugin link, the statusline
oxcatalyst update                       # refresh upstream skills and the herdr-crew research clone
```

`dotfiles` is dot-cli's `bin\dotfiles.ps1` (`dotfiles install --help` lists `--force`, `--verbose` and `--links-only`). `oxcatalyst install` runs `herdr integration install` for Claude and Codex, links the plugin with `herdr plugin link`, and fails with a clear message when Herdr's hook entries do not match what it expects. Check them by hand with `herdr integration status`.

## 2. Open Herdr

```powershell
herdr                    # launch or attach to the persistent session
herdr status             # local client and running server status
```

Panes keep PowerShell as their shell. That is intended: the agents, not the pane, use Oxide.

## 3. Crew roles and profile

The project declares **Roles** in `.herdr/crew.toml` (format and tiers: [Crew config and flags](../../docs/crew.md)).

```toml
profile = "balanced"          # default, inherit, economy, balanced or quality

[[roles]]
name = "dev"
kind = "developer"

[[roles]]
name = "reviewer"
```

`oxcatalyst crew flags <role> --agent <claude|codex> [--config <path>]` prints the flags a Role starts with. With the file above:

```powershell
oxcatalyst crew flags dev --agent claude        # --model sonnet --effort high
oxcatalyst crew flags dev --agent codex         # -c model=gpt-6.2-sol -c model_reasoning_effort=high
oxcatalyst crew flags reviewer --agent claude   # --model opus --effort high
```

To change the profile or one Role's model and effort, ask for it; the `workflow-effort` skill edits `.herdr/crew.toml` and re-checks the result.

## 4. Start Claude and Codex panes

Split a pane without focusing it, then start the agent in it. The agent's own flags go after `--`.

```powershell
herdr pane split --current --direction right --cwd "$PWD" --no-focus
$claude = (oxcatalyst crew flags dev --agent claude) -split " "
$codex  = (oxcatalyst crew flags dev --agent codex) -split " "
herdr agent start dev-claude --kind claude --pane <pane-id> -- @claude
herdr agent start dev-codex  --kind codex  --pane <pane-id> -- @codex
herdr agent list
herdr agent read dev-claude                                     # recent output
herdr agent prompt dev-claude "..."                             # send a prompt
```

`herdr agent start` returns once the agent is ready, or reports that it is blocked. Names for `agent get`, `read`, `prompt`, `wait` and `focus` are the names you gave at start.

## 5. Trust the Codex hooks once

Codex stores a trusted hash for each hook. The first time Codex starts after `oxcatalyst install` (and again after a hook command changes), open Codex's hook review and press `t` to trust them. Until then the Codex hooks do not run, so RTK and the guards are off for Codex.

## 6. The Zoetrope graph key

With the focused pane running a Claude or Codex session, press `prefix` then `y`. The plugin `oxcatalyst.zoetrope` (action `open`) opens `zoe --provider <agent> --follow <session id>` as an overlay; press the key again to close it. The binding comes from the dotfiles Herdr `config.toml`. Details and the split and tab actions: [Windows Zoetrope plugin](zoetrope-plugin/README.md).

## 7. The Oxide shell and RTK

- Claude's Bash tool is Oxide, wired by `CLAUDE_CODE_GIT_BASH_PATH` to `%USERPROFILE%\.oxide\oxide\bash.exe`. A PreToolUse hook denies the PowerShell tool and tells the agent to use Bash, so every command goes through Oxide and RTK. If the Oxide path is missing, PowerShell is allowed with a warning so you are never locked out.
- Codex reaches Oxide through the PATH shim `%USERPROFILE%\.oxide\bin\codex.exe` and the `oxide` MCP tool.
- Check the wiring: `oxide-shell doctor claude` and `oxide-shell doctor codex` (add `--fix` to repair). `oxide status` shows Oxide's install steps.
- Claude's status line shows the shell: green `sh oxide <release>` is healthy, yellow `sh oxide stale · restart` means the session holds a deleted release path (restart it), red `sh MISSING` means no Oxide shell is installed.
- `rtk gain` reports RTK savings. For raw output use `rtk bypass <cmd>`.

## 8. Live check

With Herdr running and two Worker panes open, `harnesses\herdr\live-check\herdr-live-check.ps1` proves Herdr, Zoetrope, Oxide and RTK work together:

```powershell
pwsh -File harnesses\herdr\live-check\herdr-live-check.ps1 -ClaudePane <claude-pane-id> -CodexPane <codex-pane-id>
```

It ends with `RESULT: PASS` or `RESULT: FAIL [step] reason`. See [Herdr live check](live-check/README.md).

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `sh oxide stale · restart` in Claude, or Bash fails with ENOENT | A reinstall deleted the release folder the running session inherited. Restart Claude Code (and Herdr panes that hold old environment). `oxide-shell doctor claude --fix` repairs the path for new sessions. |
| Codex hooks or RTK do nothing | The hooks are not trusted. Start Codex, open the hook review and press `t`. |
| `herdr`, `zoe` or `dotfiles` not found | The tools folder was added to PATH by `dotfiles install` and only new terminals see it. Open a new terminal. |
| `prefix+y` shows a message instead of a graph | Read it: no agent session yet, a pane running another agent, `zoe` missing, or `CODEX_HOME` unset (run `oxide-shell doctor codex --fix` and restart the terminal). |
| `oxcatalyst install` fails on Herdr hook entries | Run `herdr integration status`, then `herdr integration install claude` or `codex`, and install again. |
| Agent drifted to PowerShell | Expected only when the Oxide path is missing; see the first row. |
