---
type: Instructions
title: "Oxcatalyst repository commands"
description: "Project-specific development and verification commands for the oxcatalyst harness repository."
resource: /AGENTS.md
---

# Oxcatalyst repository commands

Run commands from the repository root. The portable operating manual is in
`shared/instructions/AGENTS.md`; follow it alongside these project-specific instructions.

- `bun run check` checks generated Claude settings, Codex hooks and Codex agents, then runs the
  `tests/harness` suite and the deploy-engine tests. `bun run test` runs the harness suite and
  `bun run test:deploy` (`python -m unittest discover tests/deploy`) runs the deploy-engine tests
  independently.
- `bun run render` regenerates the Claude settings, Codex hooks and Codex agents from their sources.
  Edit the source inventories and shared definitions rather than generated sections or agent files.
- `bin/oxcatalyst.ps1` is the launcher: `oxcatalyst install|status|apply|clean [claude|codex] [-n]`
  deploys the harnesses through `scripts/deploy/agent_harness.py`; `oxcatalyst render|check|new`
  runs the matching `bun run` script; `oxcatalyst setup` trusts `mise.toml` and installs dependencies.
- `bun run check:claude-schemas` and `bun run check:codex-hook-schemas` compare the vendored
  schemas with their recorded upstream versions. Both require network access; report connection
  failures as an unverified check. Their corresponding `sync:` commands update vendored schemas
  and must follow the upstream-maintenance procedure in the operating manual.
- `bun run new` is the harness item scaffolder; follow the applicable harness-authoring skill when
  creating a skill, agent, hook, command or workflow.

The repository does not currently configure standalone formatter, linter, type-check, or build
commands. Do not report those checks as passed unless a project command is added and run.
