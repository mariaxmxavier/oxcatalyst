# Architecture

oxcatalyst is a declarative source of truth for AI coding assistant configuration plus the engine
that deploys it. It depends on no other repository. Runtime tools (bun, node, python 3.11+) are
pinned in `mise.toml`.

## Tree

```text
shared/            harness-neutral content
  agents/          subagent definitions (rendered to Codex TOML)
  skills/          skills linked into every harness
  hooks/           inventory.yaml (declaration) and checks/*.mjs (behaviour)
  policies/        permissions.yaml (permission intent)
  instructions/    AGENTS.md operating manual, linked into every harness
harnesses/
  claude/          harness.toml image, CLAUDE.md, settings.json, keybindings, hooks adapter,
                   statusline, mods, workflows, vendored schemas
  codex/           harness.toml image, config.toml, hooks.json, hooks adapter, agents, schemas
harnesses.toml     registry of harnesses and their clean_on_install flag
scripts/harness/   renderers, scaffolder (new) and schema sync (TypeScript on bun)
scripts/deploy/    agent_harness.py, the deploy engine
bin/oxcatalyst.ps1 launcher
tests/harness/     bun tests and fixtures
tests/deploy/      unittest suite for the deploy engine
```

Generated files (`settings.json` hooks and permissions, `hooks.json`, `harnesses/codex/agents/*.toml`)
are rendered from `shared/` by `bun run render`; `bun run check` fails when they drift.

## Deploy contract

`harnesses.toml` registers each harness with `id`, `manifest` (`harnesses/<id>/harness.toml`) and
`clean_on_install`. A manifest (`version = 1`) lists `[[entries]]` with `name`, `source` (relative to
the repository root) and `mode`:

* `link`: symlink to the source, so content is edited in Git.
* `copy`: regenerated copy of a file the harness may write to; apply and clean reset it.
  The Codex `config.toml` copy keeps the existing `[hooks.state]` trust hashes.
* `children`: one link per skill folder inside a real directory, so anything the harness adds there is an extra.

`[runtime].keep` lists harness state that is never moved. Actions: `status`, `apply`, `clean`
(apply, then back up every extra) and `install` (apply all harnesses, clean those with
`clean_on_install`). The engine rejects links through reparse points, sources outside the repository,
and harness directories inside the repository. Operations are idempotent: a second run changes nothing.
The repository root comes from the script location or `OXCATALYST_ROOT`.

## Hook split

The 13 hook checks in `shared/hooks/checks/*.mjs` encode policy text, file checks and notifications.
They and `inventory.yaml` (the declaration) stay here; the harness adapters (`hooks/run.mjs`) run them.
Reusable handlers (`oxide-shell hook claude-pre-tool-use`, `rtk`) belong to oxide, which merges its
own hook entries into `settings.json` and `hooks.json` idempotently after `oxcatalyst install`.
Moving oxide's hook declarations here would make oxcatalyst depend on oxide, so it is deferred:
a copy-mode re-deploy resets the oxide and rtk hooks until `oxide install` runs again.

## Planned

* `harnesses/copilot/`: a third harness image.
* `mcp/`: shared MCP server configuration.
* `shared/knowledge/`: shared context documents.

These are not created while empty.
