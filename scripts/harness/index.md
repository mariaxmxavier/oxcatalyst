# harness

Render, check, sync and scaffold scripts for the agent harnesses.

* [agents.ts](agents.ts.md) - Pure logic for the shared agent catalog (ai/shared/agents/<name>.md): parse one agent file, decide.
* [lib.ts](lib.ts.md) - Shared helpers for the harness scripts and tests: repository paths, JSON I/O, and the pure.
* [new.ts](new.ts.md) - Scaffold a harness item from the harness-authoring templates and wire it into both harnesses.
* [render-claude-settings.ts](render-claude-settings.ts.md) - Render the generated keys of ai/harnesses/claude/settings.json: `hooks` from.
* [render-codex-agents.ts](render-codex-agents.ts.md) - Renders ai/harnesses/codex/agents/<name>.toml from the shared agents in ai/shared/agents/*.md.
* [render-codex-hooks.ts](render-codex-hooks.ts.md) - Render ai/harnesses/codex/hooks.json from the `codex` matchers in ai/shared/hooks/inventory.yaml.
* [sync-claude-schemas.ts](sync-claude-schemas.ts.md) - Vendor the Claude Code schemas this harness is written against.
* [sync-codex-hook-schemas.ts](sync-codex-hook-schemas.ts.md) - Vendors the Codex hook JSON schemas for a pinned openai/codex tag; --check compares.
