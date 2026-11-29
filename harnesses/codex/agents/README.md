# Generated Codex agents

Installed as `$CODEX_HOME/agents/dotfiles/` (see [`../harness.toml`](../harness.toml)). Each
`<name>.toml` here is rendered from `ai/shared/agents/<name>.md` by `bun run render:codex-agents`;
do not edit it. Agents whose `metadata.harnesses` leaves out `codex` get no file, so this folder may
hold only this README. Codex reads only `*.toml` files, so the README is not loaded as an agent.
