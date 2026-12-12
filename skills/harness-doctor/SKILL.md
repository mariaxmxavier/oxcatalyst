---
name: harness-doctor
description: Diagnose the workstation agent harnesses (Claude Code and Codex) managed by the oxcatalyst repository. Use when a skill, agent or hook from oxcatalyst is missing, a hook misbehaves, or ~/.claude, $CODEX_HOME (~/.codex) or ~/.agents/skills may have drifted from harnesses.
metadata:
  area: cross-cutting
type: Skill
title: "harness-doctor"
resource: /skills/harness-doctor/SKILL.md
---

# Harness doctor

The oxcatalyst checkout owns both agent harnesses. Each `manifests/<harness>.toml` lists
every entry that belongs in that harness's home; skills, agents and hook checks live in
`skills/`, `agents/` and `hooks/`. Work from the oxcatalyst root, and check the harness you are running in first (or both).

| Harness | Home | Skills | Agents |
|---|---|---|---|
| `claude` | `$CLAUDE_CONFIG_DIR`, else `~/.claude` | `~/.claude/skills/` | `~/.claude/agents/` |
| `codex` | `$CODEX_HOME` (absolute), else `~/.codex` | `~/.agents/skills/<name>/` | `$CODEX_HOME/agents/oxcatalyst/*.toml` |

An agent whose frontmatter `metadata.harnesses` leaves out a harness is meant to be absent there
(`repo-reviewer` is Claude-only), so a missing Codex TOML for it is not a fault.

## Steps

1. Run `oxcatalyst status claude` and `oxcatalyst status codex`. Each reports managed entries as `ok`,
   `missing`, `conflict` or `drifted`, lists `extra` entries (behavior-changing files that are not
   part of the harness) and `foreign` files (untracked files inside a linked source; commit or
   delete them). Runtime state in `[runtime].keep` (auth, sessions, history, databases) is fine.
2. A `drifted` copy (Claude `settings.json` or `keybindings.json`, Codex `config.toml` or
   `hooks.json`) means the harness or a person edited the installed file. Move the change you want
   to keep into its source in `config/<harness>.<file>` (or `hooks/inventory.yaml` and
   `policies/permissions.yaml` for hooks and permissions), run `bun run render`, then `oxcatalyst apply <harness>`.
3. For `missing`, `conflict` or `extra` entries, preview with `oxcatalyst apply <harness> -n` or
   `oxcatalyst clean <harness> -n`, then run it without the flag. Anything moved goes to
   `<home>-backups/<timestamp>/` beside the home: `~/.claude-backups/` or `$CODEX_HOME-backups/`.
4. For a hook problem, find its id and harness binding in `hooks/inventory.yaml` (a
   `matcher` key per harness), then feed a sample event to that harness's adapter,
   `hooks/run-claude.mjs <id>` or `hooks/run-codex.mjs <id>`:
   `echo '{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"pip install x"},"cwd":"."}' | node hooks/run-claude.mjs uv-preference`
   `echo '{"hook_event_name":"SessionStart","source":"startup","cwd":"."}' | node hooks/run-codex.mjs harness-session-start`
   No output means the call is allowed. Errors go to stderr and always allow the call.
5. Codex runs a new or changed hook only after it is trusted. If a Codex hook is registered in
   `$CODEX_HOME/hooks.json` but never fires, ask the user to review and trust it in Codex's
   `/hooks` view; do not edit trust state yourself.
6. Run `bun run check` to confirm that the Claude settings, Codex hooks and Codex agents render
   without drift and the conformance tests pass. After a fix, confirm discovery in the harness
   (`/skills`, `/agents`, `/hooks`).

Report what was wrong, the command that fixed it, and anything left for the user to decide.
