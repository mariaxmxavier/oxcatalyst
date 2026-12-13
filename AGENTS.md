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
  - PATH shim: `~/.oxide/bin/codex.exe` (built from the `oxide-codex` target of `oxide`'s `integrations/shell`) finds the real `codex` on PATH, puts the active Oxide release `bin` first, sets `OXIDE_CODEX_SHELL`, and runs real Codex. It prints one line on stderr: `oxide: codex shell -> <bash.exe> (PATH shim; MCP oxide-bash)` unless `OXIDE_QUIET=1`.
  - MCP server: `oxide-bash`, registered in Codex `config.toml` as `[mcp_servers.oxide-bash]` (`command = ~/.oxide/bin/oxide-shell.exe`, `args = ["mcp"]`, `tool_timeout_sec = 660`), exposes one `bash` tool.
- Model guidance: pass shell `"bash"` (Oxide bash is first on PATH) or use the `oxide-bash` MCP tool.
- Run `oxide-shell doctor codex [--fix]` to check the shim, the user PATH order, the MCP registration and stale Oxide `shell_path` values. The Codex SessionStart hook runs `--fix` and prints its line, so the wiring is re-checked after every Codex update.
- Run `oxide-shell doctor claude [--fix]` to check Claude's Bash wiring (`CLAUDE_CODE_GIT_BASH_PATH` names the active Oxide release's `bash.exe`). The Claude SessionStart hook runs `--fix` and prints its line.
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
