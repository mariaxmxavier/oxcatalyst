---
name: harness-doctor
description: Diagnose the workstation agent harness managed by the dotfiles repository. Use when a skill, agent or hook from dotfiles is missing, a hook misbehaves, or ~/.claude may have drifted from ai/harnesses/claude.
metadata:
  area: cross-cutting
---

# Harness doctor

The dotfiles checkout owns the agent harness. `ai/harnesses/claude/harness.toml` lists every entry
that belongs in `~/.claude`. Shared skills, agents and hook checks live in `ai/shared/`.

## Steps

1. Run `dot claude status`. It reports, for each managed entry, `ok`, `missing`, `conflict` or
   `drifted`. It also lists `extra` entries (behavior-changing files that are not part of the
   harness) and `foreign` files (untracked files inside a linked source).
2. A `drifted` `settings.json` means Claude Code or a person edited the installed copy. Move the
   change you want to keep into `ai/harnesses/claude/settings.json`, then run `dot claude apply`.
3. For `extra` entries, run `dot claude clean --dry-run` to preview, then `dot claude clean`.
   Moved entries go to `~/.claude-backups/<timestamp>/`.
4. For a hook problem, feed a sample event to the adapter from the dotfiles root:
   `echo '{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"pip install x"},"cwd":"."}' | node ai/harnesses/claude/hooks/run.mjs uv-preference`
   No output means the call is allowed. Errors go to stderr and always allow the call.
5. Run `bun run check` in the dotfiles root to confirm that the settings render, the vendored
   schemas and the hook conformance tests pass.

Report what was wrong, the command that fixed it, and anything left for the user to decide.
