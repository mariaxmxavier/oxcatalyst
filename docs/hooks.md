---
type: reference
title: Hooks
description: Layout and interface of the shared Claude Code and Codex hooks.
resource: harnesses/shared/hooks/
---
# hooks

Interface: `run-claude.mjs <id>`, `run-codex.mjs <id>` and `notify-codex.mjs`, with every id declared in
`inventory.yaml`. Implementation: one folder per hook at `<event>/<action>/<id>/hook.mjs`, found by
`runtime/message.mjs` `hookUrl(id)`; shared helpers live in `runtime/`.

* `run-claude.mjs` - Claude Code adapter.
* `run-codex.mjs` - Codex adapter.
* `notify-codex.mjs` - Codex notify program.
* `notify-codex.config` - Codex notify configuration.
* `inventory.yaml` - Hook ids, events, matchers and timeouts.
* `codex.hooks.json` - Codex hook registrations.
* `runtime` - Shared helpers (messages, notifications, edited files, compact state).
* `pre-tool-use` - guard: uv-preference, npm-script-preference, no-poll-loops.
* `post-tool-use` - format: python-format; lint: python-docstrings, mermaid-validate.
* `session-start` - context: harness-session-start; restore: compact-restore.
* `pre-compact` - snapshot: compact-snapshot.
* `stop` - verify: okf-docs; notify: desktop-notify-stop.
* `notification` - notify: desktop-notify.
* `user-prompt-submit` - context: mermaid-prompt.

## Codex notify configuration



Portable Codex settings for the hook adapter folder.
