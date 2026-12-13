# Skills

- Skills listed in `skills-lock.json` are upstream copies; never edit them by hand.
- Update them only with `oxcatalyst update`, which places each skill in its upstream domain folder.
- Deploy with `cargo run --manifest-path harnesses/shared/hooks-rs/Cargo.toml --bin oxcatalyst -- install` (then `oxcatalyst sync`); never copy skills into global folders.

## Shell (Oxide) and RTK

- Claude Code Bash uses Oxide's Bash, configured by `oxcatalyst install`.
- Oxide's Claude PreToolUse hook runs the pinned RTK `rewrite` command and reports `RTK: <orig> -> <rewritten>` when it changes a command.
- RTK is configured globally for Claude Code and Codex by Oxide; telemetry is enabled.
- Codex's installed CLI must support `[windows] shell_path` before it can use Oxide Bash. The installed Codex 0.177.4 currently reports that setting as unsupported, so do not assume Codex uses Oxide Bash on this workstation.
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
