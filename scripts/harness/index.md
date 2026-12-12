# harness

Render, check, sync and scaffold scripts for the agent harnesses.

* [agents.ts](agents.ts.md) - Pure logic for the shared agent catalog (agents/<name>.md): parse one agent file, decide which harnesses install it, render the Codex custom-agent TOML, and plan how the checked-in agents/ directory must change.
* [lib.ts](lib.ts.md) - Shared helpers for the harness scripts and tests: repository paths, JSON I/O, and the pure functions that turn shared intent (hooks/inventory.yaml, policies/ permissions.yaml) into Claude Code settings.
* [new.ts](new.ts.md) - Scaffold a harness item from the harness-authoring templates and wire it into both harnesses.
* [render-claude-settings.ts](render-claude-settings.ts.md) - Render the generated keys of config/claude.settings.json: `hooks` from hooks/inventory.yaml and `permissions` from policies/permissions.yaml.
* [render-codex-agents.ts](render-codex-agents.ts.md) - Renders agents/<name>.toml from the shared agents in agents/*.md.
* [render-codex-hooks.ts](render-codex-hooks.ts.md) - Render hooks/codex.hooks.json from the `codex` matchers in hooks/inventory.yaml.
* [sync-claude-schemas.ts](sync-claude-schemas.ts.md) - Vendor the Claude Code schemas this harness is written against.
* [sync-codex-hook-schemas.ts](sync-codex-hook-schemas.ts.md) - Vendors the Codex hook JSON schemas for a pinned openai/codex tag; --check compares.
* [schema-sync-files.ts](schema-sync-files.ts.md) - Stages generated Codex hook schemas while preserving companion documents.
