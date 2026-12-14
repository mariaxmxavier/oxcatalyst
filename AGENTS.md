# Skills

- Skills listed in `skills-lock.json` are upstream copies; never edit them by hand.
- Update them only with `oxcatalyst update`, which places each skill in its upstream domain folder.
- Skills with `sourceType: github` from another repo (for example `herdr`, pinned to a full commit of `herdrdev/herdr`) are fetched with `gh api` at that commit and checked against `computedHash`; to re-pin, set `computedHash` to `""` and run `oxcatalyst update`.
- Deploy with `cargo run --manifest-path harnesses/shared/hooks-rs/Cargo.toml --bin oxcatalyst -- install` (then `oxcatalyst sync`); never copy skills into global folders.

## Shell (Oxide) and RTK

- Claude Code Bash uses Oxide's Bash, configured by `oxcatalyst install`.
- Oxide's Claude PreToolUse hook runs the pinned RTK `rewrite` command and reports `RTK: <orig> -> <rewritten>` when it changes a command.
- RTK is configured globally for Claude Code and Codex by Oxide; telemetry is enabled.
- Codex uses stock, latest Codex. There is no Codex fork and no `[windows] shell_path`; stock Codex keeps PowerShell as its default shell.
- Codex runs Oxide Bash in two ways, both without patching Codex:
  - PATH shim: `~/.oxide/bin/codex.exe` (built from the `oxide-codex` target of `oxide`'s `integrations/shell`) finds the real `codex` on PATH, puts the active Oxide release `bin` first, sets `OXIDE_CODEX_SHELL`, and runs real Codex. It prints one line on stderr: `oxide: codex shell -> <oxide shell> (PATH shim; MCP oxide)` unless `OXIDE_QUIET=1`.
  - MCP server: `oxide`, registered in Codex `config.toml` as `[mcp_servers.oxide]` (`command = ~/.oxide/bin/oxide-shell.exe`, `args = ["mcp"]`, `tool_timeout_sec = 660`), exposes one `oxide` tool.
- Model guidance (added by the SessionStart hook when the shell is healthy): the shell is named Oxide, never Git Bash or WSL; `C:/x` and `/c/x` paths work; check `type -t <cmd>` for grep/sed/awk/xargs/which; never fall back to PowerShell or WSL bash. Codex uses the `oxide` MCP tool.
- Run `oxide-shell doctor codex [--fix]` to check the shim, the user PATH order, the MCP registration and stale Oxide `shell_path` values. The Codex SessionStart hook runs `--fix` and prints its line, so the wiring is re-checked after every Codex update.
- Run `oxide-shell doctor claude [--fix]` to check Claude's Bash wiring (`CLAUDE_CODE_GIT_BASH_PATH` names the stable launcher `~/.oxide/oxide/bash.exe`; Claude requires the file name bash.exe or sh.exe, so the Oxide name is the folder, and the path survives reinstalls). The Claude SessionStart hook runs `--fix` and prints its line.
- Codex's RTK PreToolUse hook runs the pinned executable named by `OXIDE_RTK_PATH`.
- Agents read condensed output. When a hint asks, run `rtk recall <hash>`.
- For raw output, use `rtk bypass <cmd>` or `RTK_DISABLED=1`.
- `rtk gain` reports savings.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `mariaxmxavier/oxcatalyst` (via `gh`). See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
