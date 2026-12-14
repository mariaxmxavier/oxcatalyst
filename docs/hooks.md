---
type: reference
title: Hooks
description: Rust lifecycle hooks shared by Claude Code and Codex.
resource: harnesses/shared/hooks-rs/
---
# Hooks

Hook behavior, adapters, and notification delivery are implemented in Rust under
`harnesses/shared/hooks-rs`. The `hook` binary accepts `<hook-id> <claude|codex>`, reads one event
JSON document from stdin, and writes the harness response. `notify-codex` accepts Codex's event as
its final JSON argument. Both binaries fail open so a hook failure does not interrupt the agent.

`hooks/inventory.yaml` remains the lifecycle registration inventory. `hooks/codex.hooks.json` is
the Codex registration file. The Claude settings register the same Rust `hook` binary. On install,
the Rust `oxcatalyst install` command builds the hook and notification binaries and places them in
the shared hooks directory, which Claude and Codex discover through the managed hook-directory
symlinks.

The Bash rewrite and RTK integration are owned by Oxide. Install configures Claude's Bash to use
Oxide. Codex uses stock, latest Codex (no fork, no `windows.shell_path`): a PATH shim
(`~/.oxide/bin/codex.exe`) and the `oxide` MCP server provide Oxide Bash. The SessionStart
hook re-checks that wiring with `oxide-shell doctor codex --fix`. The Claude SessionStart hook
(`harness-session-start claude`) runs `oxide-shell doctor claude --fix` and shows its line as the
system message. Oxide's Claude PreToolUse hook
runs `rtk rewrite`. RTK's Codex notify and lifecycle hooks are separate from the
Oxcatalyst hook inventory.

## Codex hooks on Windows

Codex on Windows runs a hook's `commandWindows` through its session shell, PowerShell 7
(`pwsh -NoProfile -Command`), not Oxide bash and not cmd. `hooks/codex.hooks.json` therefore
uses a PowerShell form that calls the executable with `&` and resolves it with `$env:`:
`& $(if($env:CODEX_HOME){Join-Path $env:CODEX_HOME 'hooks\oxcatalyst-hook.exe'}else{Join-Path $env:USERPROFILE '.codex\hooks\oxcatalyst-hook.exe'}) <id> codex`.
It works with `CODEX_HOME` unset. Do not use `cmd /c`, `if defined`, `%VAR%` or bash expansions
there (`tests/codex_windows_hooks.rs` enforces this). The POSIX `command` key is unchanged.
Oxide's RTK entry should use the same form
(`& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex`); the Herdr check
counts it as the RTK entry. oxcatalyst install deploys the template into `~/.codex/hooks.json` (`src/codex_hooks.rs`): it replaces its own `oxcatalyst-hook` entries (including the old `cmd /c if defined` form), keeps Herdr's and unrelated entries, and leaves exactly one RTK entry in Oxide's form (`rtk init -g --codex` adds a plain `rtk hook codex` entry next to it). Codex stores a trusted hash per hook in `config.toml`
(`[hooks.state]`); after a hook command changes, re-trust the hooks once in Codex.

## Herdr integration check

`oxcatalyst install` and `oxcatalyst update` run Herdr's own integration installer for Claude and
Codex (`herdr integration install <agent>`, binary from `HERDR_BIN_PATH` or `herdr` on PATH). They
then compare Herdr's `herdr integration status` and the declared entries in Claude `settings.json`
and Codex `hooks.json` (`src/herdr.rs`): a Herdr-tagged SessionStart entry per agent with the
declared matcher, the declared integration version (Claude v11, Codex v10), and exactly one RTK
hook entry per agent. Any mismatch fails the command. `oxcatalyst status` reports the same drift
without installing. Herdr's hook scripts (`herdr-agent-state.*`) are gitignored in `hooks/`.

## Zoetrope plugin link

`oxcatalyst install` registers the Windows Zoetrope plugin in `harnesses/herdr/zoetrope-plugin`
with `herdr plugin link <folder>`, after the Herdr hook check. The folder must hold
`herdr-plugin.toml`. A real install also reports a restart line when the user `PATH`, `CODEX_HOME`
or `CLAUDE_CODE_GIT_BASH_PATH` changed, because Herdr panes and terminals keep the environment they
started with. `update` does not link the plugin again.

## Lifecycle hooks

- PreToolUse: `uv-preference`, `npm-script-preference`, `no-poll-loops`, `prefer-oxide` (Claude only, matcher PowerShell; denies the PowerShell tool in favour of the Bash tool (Oxide shell), and allows it with a warning when the Oxide shell is missing).
- SessionStart: `harness-session-start` (Claude and Codex; runs the Oxide doctor for each), `compact-restore`.
- PostToolUse: `python-format`, `python-docstrings`, `shell-usage` (Claude only; counts Bash and PowerShell calls per session for the status line, silently).
- Notification: `desktop-notify`.
- PreCompact: `compact-snapshot`.
- Stop: `okf-docs`, `desktop-notify-stop`.

Focused behavior and response-contract tests live in `harnesses/shared/hooks-rs/tests` and run
with `cargo test --manifest-path harnesses/shared/hooks-rs/Cargo.toml`.
