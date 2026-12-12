# oxcatalyst

A unified, declarative agent harness for configuring agents, skills, workflows, hooks, policies and context across AI coding assistants.

oxcatalyst owns every agent definition, skill, hook declaration (with its JavaScript checks), policy,
instruction and workflow definition, plus the engine that deploys them into Claude Code (`~/.claude`)
and Codex (`$CODEX_HOME`, default `~/.codex`).

Each kind of component lives in exactly one top-level folder; harness-specific files are told apart
by file name (`run-claude.mjs`, `codex.config.toml`) or by manifest, never by sub-folder.

* [agents/](agents/) - Agent definitions and the Codex TOML rendered from them.
* [skills/](skills/index.md) - Skills, one folder per skill.
* [hooks/](hooks/index.md) - Hook checks, helpers, the Claude and Codex adapters and `inventory.yaml`.
* [instructions/](instructions/index.md) - `AGENTS.md` operating manual and `CLAUDE.md`.
* [policies/](policies/index.md) - Permission intent.
* [workflows/](workflows/index.md) - Claude Code workflows.
* [statusline/](statusline/index.md) - Claude Code status line.
* [plugins/](plugins/index.md) - Claude Code plugins (mods).
* [config/](config/index.md) - Harness configuration files (`<harness>.<file>`).
* [manifests/](manifests/index.md) - Deploy manifests, one per harness; registered in `harnesses.toml`.
* [schemas/](schemas/index.md) - Vendored upstream schemas.
* [scripts/](scripts/harness/index.md) - Renderers, scaffolder and schema sync (`scripts/harness`), deploy engine (`scripts/deploy`).
* [docs/architecture.md](docs/architecture.md) - Tree, deploy contract, hook split and planned areas.
* [docs/provenance.md](docs/provenance.md) - Where this repository came from.
* [docs/migration.md](docs/migration.md) - Moving an existing workstation to this repository.

## Boundaries

| Repository | Owns |
|---|---|
| Workstation configuration repository | Declarative workstation configuration. No AI content. |
| Workstation provisioning repository | Provisioning and maintenance. No AI content. |
| oxcatalyst (this repository) | Agent harness: definitions, behaviour configuration and deployment. |
| oxide | Execution infrastructure: custom shell, RTK, orchestration, telemetry. |

Workflow definitions live here; workflow execution infrastructure lives in oxide. Hook declarations
and their checks live here; oxide keeps its own reusable handlers. No repository imports or calls another.

## Install

Native Windows only. Requires Windows with PowerShell 7, [mise](https://mise.jdx.dev), and Python 3.11 or later on PATH.
Run from the repository root (or put `bin` on PATH):

```powershell
mise install                    # bun and python, pinned in mise.toml
.\bin\oxcatalyst.ps1 setup      # mise trust; bun install --frozen-lockfile
.\bin\oxcatalyst.ps1 install    # deploy both harnesses
```

Then, optionally, install the execution infrastructure with `oxide install`.

**Ordering.** Run `oxcatalyst install` first, then `oxide install`. Both write `~/.claude` and
`~/.codex`, but neither imports the other. oxide's writers (`oxide-shell configure`, `rtk init -g`)
are idempotent merges, and a copy-mode re-render by oxcatalyst resets `settings.json` and
`hooks.json`, so run `oxide install` again after any `oxcatalyst install` that changed a copied file.

oxcatalyst does not reference RTK or the shell runtime; oxide adds its own instruction imports and
hooks when it installs them.

## Commands

```text
oxcatalyst install|status|apply|clean [claude|codex] [-n]   deploy harnesses (-n: dry run)
oxcatalyst render | check | new                              bun run render | check | new
oxcatalyst setup                                             trust mise.toml, install dependencies
```

`status` exits 1 when a harness is out of sync. Items replaced or removed are moved to
`<harness dir>-backups/<timestamp>/`; harness runtime state (credentials, history, sessions) is never touched.
Set `CLAUDE_CONFIG_DIR` or `CODEX_HOME` to deploy somewhere else.

## Validate

```powershell
bun run check              # generated files up to date, tests/harness, tests/deploy
bun run check:claude-schemas
bun run check:codex-hook-schemas   # both need network access
```

## Reserved

`mcp/` (shared MCP server configuration), `knowledge/` (shared context) and a third harness manifest
are planned and intentionally not created until they have content.

## License

MIT, see [LICENSE](LICENSE). `skills/mermaid-graph` keeps its own license.
