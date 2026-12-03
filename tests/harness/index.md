# ai

Bun tests for the agent harnesses.

* [fixtures/](fixtures/index.md) - Test fixtures.
* [agents.test.ts](agents.test.ts.md) - Shared agent catalog: the `metadata.harnesses` opt-out (an agent that leaves out Codex gets no Codex TOML, one without the field goes to every harness), its validation, and that the checked-in ai/harnesses/codex/agents/ directory equals the render of ai/shared/agents/.
* [authoring.test.ts](authoring.test.ts.md) - The authoring standard of the harness-authoring skill, as far as a test can hold it: scaffolded placeholders are filled, workflows have the shape Claude Code requires, commands are explicit-only in both harnesses, templates cannot be discovered as live items, and every scaffold kind renders.
* [claude-harness.test.ts](claude-harness.test.ts.md) - Conformance tests for the Claude Code harness: settings.json against the vendored schema and the shared renders (hooks, permissions), every hook through run.mjs with its fixtures, and the shared skill and agent catalog.
* [codex-config.test.ts](codex-config.test.ts.md) - Validate the portable Codex configuration against its pinned upstream schema.
* [codex-harness.test.ts](codex-harness.test.ts.md) - Conformance tests for the Codex harness: hooks.json against the inventory render, every Codex-bound hook through the exact registered command with its fixtures (input and output validated against the vendored Codex hook schemas).
* [compact-state.test.ts](compact-state.test.ts.md) - Verify compaction snapshots survive the event boundary and are scoped by session and harness.
* [harness-manifests.test.ts](harness-manifests.test.ts.md) - Manifest tests for every harness image (ai/harnesses/<harness>/harness.toml): each [[entries]] source exists in the checkout, entry names are unique per harness, and all harnesses install AGENTS.md from the one shared operating manual.
* [hook-fixtures.ts](hook-fixtures.ts.md) - Hook fixtures shared by the Claude and Codex conformance tests.
* [hooks-live.test.ts](hooks-live.test.ts.md) - End-to-end hook test: creates a real file in a throwaway git repository and runs every registered Claude Code hook through its exact command.
* [keybindings.test.ts](keybindings.test.ts.md) - Conformance test for ai/harnesses/claude/keybindings.json (installed as ~/.claude/keybindings.json).
* [no-poll-loops.test.ts](no-poll-loops.test.ts.md) - Bun tests for no poll loops.
* [notification.test.ts](notification.test.ts.md) - Bun tests for notification.
<<<<<<< HEAD
=======
* [ruflo-hooks.test.ts](ruflo-hooks.test.ts.md) - Bun tests for the Ruflo hook runtime resolver (npx fallback and XAVIER_RUFLO_CLI), the fail-open runner (deny, context, timeout, absent CLI, and the Windows process-tree kill on timeout) and the translated Ruflo hooks in the inventory.
>>>>>>> xavier/a-assets
* [ruflo-mcp.test.ts](ruflo-mcp.test.ts.md) - Shared Ruflo MCP launcher and its Claude and Codex wiring.
* [python-hooks.test.ts](python-hooks.test.ts.md) - Bun tests for python hooks.
* [sparc-tdd-workflow.test.ts](sparc-tdd-workflow.test.ts.md) - Runs the sparc-tdd workflow with scripted agents: each stop point (red, green, the refactor gate) and the next behavior running only after a green refactor.
* [statusline.test.ts](statusline.test.ts.md) - Tests for the Claude Code status line (ai/harnesses/claude/statusline).
* [schema-sync.test.ts](schema-sync.test.ts.md) - Tests schema staging and preservation of non-generated files.
* [sync-ruflo-assets.test.ts](sync-ruflo-assets.test.ts.md) - Tests the Ruflo asset sync: the Xavier rename of display words only, machine path and secret guards, OKF frontmatter for vendored Markdown, --check passing on the committed output and failing on modified or unexpected files, refusing an upstream checkout with untracked, modified or ignored vendored files, and the manifest with no timestamps.
