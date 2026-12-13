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
`scripts/oxcatalyst.ps1` builds both binaries and places them in the shared hooks directory, which
Claude and Codex discover through the managed hook-directory symlinks.

The Bash rewrite and RTK integration are owned by Oxide. Claude Code and Codex Bash are configured
to use Oxide's Bash; Oxide's Claude PreToolUse hook runs `rtk rewrite`. RTK's Codex notify and
lifecycle hooks are separate from the Oxcatalyst hook inventory.

## Lifecycle hooks

- PreToolUse: `uv-preference`, `npm-script-preference`, `no-poll-loops`.
- SessionStart: `harness-session-start`, `compact-restore`.
- PostToolUse: `python-format`, `python-docstrings`.
- Notification: `desktop-notify`.
- PreCompact: `compact-snapshot`.
- Stop: `okf-docs`, `desktop-notify-stop`.

Focused behavior and response-contract tests live in `harnesses/shared/hooks-rs/tests` and run
with `cargo test --manifest-path harnesses/shared/hooks-rs/Cargo.toml`.
