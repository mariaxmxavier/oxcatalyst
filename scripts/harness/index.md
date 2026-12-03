# harness

Render, check, sync and scaffold scripts for the agent harnesses.

* [agents.ts](agents.ts.md) - Pure logic for the shared agent catalog (ai/shared/agents/<name>.md): parse one agent file, decide which harnesses install it, render the Codex custom-agent TOML, and plan how the checked-in ai/harnesses/codex/agents/ directory must change.
* [lib.ts](lib.ts.md) - Shared helpers for the harness scripts and tests: repository paths, JSON I/O, and the pure functions that turn shared intent (ai/shared/hooks/inventory.yaml, ai/shared/policies/ permissions.yaml) into Claude Code settings.
* [new.ts](new.ts.md) - Scaffold a harness item from the harness-authoring templates and wire it into both harnesses.
* [render-claude-settings.ts](render-claude-settings.ts.md) - Render the generated keys of ai/harnesses/claude/settings.json: `hooks` from ai/shared/hooks/inventory.yaml and `permissions` from ai/shared/policies/permissions.yaml.
* [render-codex-agents.ts](render-codex-agents.ts.md) - Renders ai/harnesses/codex/agents/<name>.toml from the shared agents in ai/shared/agents/*.md.
* [render-codex-hooks.ts](render-codex-hooks.ts.md) - Render ai/harnesses/codex/hooks.json from the `codex` matchers in ai/shared/hooks/inventory.yaml.
* [sync-claude-schemas.ts](sync-claude-schemas.ts.md) - Vendor the Claude Code schemas this harness is written against.
* [sync-codex-hook-schemas.ts](sync-codex-hook-schemas.ts.md) - Vendors the Codex hook JSON schemas for a pinned openai/codex tag; --check compares.
* [sync-ruflo-assets.ts](sync-ruflo-assets.ts.md) - Vendors the Ruflo agents, commands, skills, helpers, plugin manifests and statusline from the pinned upstream checkout into ai/shared/ruflo, renames user-visible words to Xavier, writes manifest.json, and with --check fails on any drift.
* [schema-sync-files.ts](schema-sync-files.ts.md) - Stages generated Codex hook schemas while preserving companion documents.
