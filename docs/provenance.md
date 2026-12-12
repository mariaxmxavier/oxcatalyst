# Provenance

This repository was extracted from two repositories with `git filter-repo`, which keeps the history of
the moved paths. The two histories were joined with `--allow-unrelated-histories`.

| Source | Branch | Commit |
|---|---|---|
| dotfiles | main | `92a25d3a6f5f813c0440f1a349b8cf91acc49246` |
| dot-cli | main | `63d1bd2563e884e9cf36e79351a37d85ae11d4c6` |

## Path mapping

| Source path | Path here |
|---|---|
| dotfiles `ai/shared/<kind>/` | `<kind>/` (agents, skills, hooks, instructions, policies) |
| dotfiles `ai/harnesses/<harness>/` | `config/`, `manifests/`, `schemas/`, `hooks/`, `statusline/`, `plugins/`, `workflows/`, `instructions/` (by kind; harness in the file name) |
| dotfiles `tests/ai/` | `tests/harness/` |
| dotfiles `scripts/harness/`, `package.json`, `bun.lock`, `mise.toml`, `AGENTS.md` | same path |
| dotfiles `links.toml` `[[harnesses]]` blocks | `harnesses.toml` |
| dotfiles `ai/index.md` | README.md |
| dot-cli `scripts/maintenance/agent_harness.py` | `scripts/deploy/agent_harness.py` |
| dot-cli `tests/integration/test_agent_harness.py` | `tests/deploy/test_agent_harness.py` |

## Changes after import

* Renamed the deployed names `hook-adapters/dotfiles` and `agents/dotfiles` to `oxcatalyst`. On an
  existing machine `oxcatalyst install` moves the stale entries to `<harness dir>-backups/`.
* Removed empty placeholders (commands, mcp, prompts, .gitkeep files).
* The deploy engine now reads `harnesses.toml`, uses `OXCATALYST_ROOT`, and has an `install` action
  that replaces the harness loop of the former installer.
