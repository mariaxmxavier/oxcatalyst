# ai

Bun tests for the agent harnesses.

* [fixtures/](fixtures/index.md) - Test fixtures.
* [agents.test.ts](agents.test.ts.md) - Shared agent catalog: the `metadata.harnesses` opt-out (an agent that leaves out Codex gets no.
* [authoring.test.ts](authoring.test.ts.md) - The authoring standard of the harness-authoring skill, as far as a test can hold it: scaffolded.
* [claude-harness.test.ts](claude-harness.test.ts.md) - Conformance tests for the Claude Code harness: settings.json against the vendored schema and the.
* [codex-harness.test.ts](codex-harness.test.ts.md) - Conformance tests for the Codex harness: hooks.json against the inventory render, every.
* [harness-manifests.test.ts](harness-manifests.test.ts.md) - Manifest tests for every harness image (ai/harnesses/<harness>/harness.toml): each [[entries]].
* [hook-fixtures.ts](hook-fixtures.ts.md) - Hook fixtures shared by the Claude and Codex conformance tests.
* [keybindings.test.ts](keybindings.test.ts.md) - Conformance test for ai/harnesses/claude/keybindings.json (installed as ~/.claude/keybindings.json).
* [statusline.test.ts](statusline.test.ts.md) - Tests for the Claude Code status line (ai/harnesses/claude/statusline).
