# Codex status line provider

A Codex footer (stock Codex 0.177 or newer, "custom status line" provider) that shows the model,
context remaining, the 5-hour and weekly limits, the working folder, the Oxide shell status and RTK
savings. Plain ESM, zero npm dependencies, Node 20 or newer.

## Files

- `server.mjs`: stdio MCP server (newline-delimited JSON-RPC). Answers `initialize`, `tools/list`,
  `resources/list`, `resources/read`, `ping`. The tool advertises `_meta["openai/ui"].entrypoints` for
  `ui://oxcatalyst-statusline/footer`; each read returns the footer tree as `application/json`.
- `tree.mjs`: `buildTree(snapshot, facts)` (pure) and `measure(tree)`. Limits: 256 nodes, depth 16.
- `tests/`: `node:test` suites; `tests/fixtures/snapshot.json` is a representative thread snapshot.
- Shared facts (Oxide shell and RTK) come from `harnesses/claude/statusline/lib`.

## Test

From the repository root:

```sh
node --test harnesses/codex/statusline/tests/
```

## Install

`oxcatalyst install --force` links this folder to `~/.codex/statusline` and writes
`[mcp_servers.oxcatalyst-statusline]` (`command = "node"`, `args = ["<~/.codex>/statusline/server.mjs"]`)
into `~/.codex/config.toml`. The rest of that file is left as it is.

Enable the footer once in Codex:

1. Run `/experimental` and turn on **Custom status line**, then restart Codex.
2. Run `/statusline`, choose **Choose a status line provider**, and pick the Oxcatalyst provider.

The installer does not set `tui.status_line_provider`: the value format of that key is not
determinable from the stock binary, so the selection is made in `/statusline`.

## Facts

- Oxide: `OXIDE_CODEX_SHELL` (set by the PATH shim) or `CLAUDE_CODE_GIT_BASH_PATH`. Shows `oxide <release>`
  (success), `oxide stale · restart` (warning, the path is gone but an Oxide install exists) or
  `oxide MISSING` (danger).
- RTK: `rtk gain -f json` through `OXIDE_RTK_PATH` (cached 10 seconds). Shows `rtk ⇣<saved> <pct>%`.
- A fact that fails is left out; the footer still renders.
