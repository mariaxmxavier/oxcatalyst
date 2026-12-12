---
type: Guide
title: "Generated Codex agents"
description: "Codex custom agents rendered from shared/agents, installed as $CODEX_HOME/agents/oxcatalyst/."
resource: /harnesses/codex/agents/README.md
---

# Generated Codex agents

Installed as `$CODEX_HOME/agents/oxcatalyst/` (see [`../harness.toml`](../harness.toml)). Each
`<name>.toml` here is rendered from `shared/agents/<name>.md` by `bun run render:codex-agents`;
do not edit it. Agents whose `metadata.harnesses` leaves out `codex` get no file, so this folder may
hold only this README. Codex reads only `*.toml` files, so the README is not loaded as an agent.
