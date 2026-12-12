# Architecture

oxcatalyst is a declarative source of truth for AI coding assistant configuration plus the engine
that deploys it. It depends on no other repository and supports native Windows only. Runtime tools (bun, node, python 3.11+) are
pinned in `mise.toml`.

## Tree

```text
agents/            agent definitions (<name>.md) and rendered Codex TOML (<name>.toml)
skills/            one folder per skill, linked into every harness
hooks/             inventory.yaml (declaration), <id>.mjs checks, helpers, run-claude.mjs and
                   run-codex.mjs adapters, notify-codex.mjs, rendered codex.hooks.json
instructions/      AGENTS.md operating manual (every harness) and CLAUDE.md (Claude entry point)
policies/          permissions.yaml (permission intent)
workflows/         Claude Code workflows
statusline/        Claude Code status line
plugins/           Claude Code plugins (agent-rows mod)
config/            claude.settings.json, claude.keybindings.json, codex.config.toml
manifests/         claude.toml and codex.toml deploy images
schemas/           vendored schemas: claude-code-*, codex-hooks.*, codex-config.*
harnesses.toml     registry of harnesses and their clean_on_install flag
scripts/harness/   renderers, scaffolder (new) and schema sync (TypeScript on bun)
scripts/deploy/    agent_harness.py, the deploy engine
bin/oxcatalyst.ps1 launcher
tests/harness/     bun tests and fixtures
tests/deploy/      unittest suite for the deploy engine
```

Layout rule: each component kind has exactly one top-level folder with no sub-folders per type or
harness. Harness-specific variants are distinguished by file name or by the manifest that deploys them.
Hook adapters run only ids listed in `hooks/inventory.yaml`, so helpers beside the checks are never
run as checks.

Generated files (`settings.json` hooks and permissions, `hooks.json`, `agents/*.toml`)
are rendered from `hooks/inventory.yaml`, `policies/` and `agents/*.md` by `bun run render`; `bun run check` fails when they drift.

## Deploy contract

`harnesses.toml` registers each harness with `id`, `manifest` (`manifests/<id>.toml`) and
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

The 13 hook checks in `hooks/*.mjs` encode policy text, file checks and notifications.
They and `inventory.yaml` (the declaration) stay here; the harness adapters (`hooks/run-claude.mjs`, `hooks/run-codex.mjs`) run them.
Reusable handlers (`oxide-shell hook claude-pre-tool-use`, `rtk`) belong to oxide, which merges its
own hook entries into `settings.json` and `hooks.json` idempotently after `oxcatalyst install`.
Moving oxide's hook declarations here would make oxcatalyst depend on oxide, so it is deferred:
a copy-mode re-deploy resets the oxide and rtk hooks until `oxide install` runs again.

## Planned

* `manifests/copilot.toml`: a third harness image.
* `mcp/`: shared MCP server configuration.
* `knowledge/`: shared context documents.

These are not created while empty.
