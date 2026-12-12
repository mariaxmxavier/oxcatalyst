---
type: Instructions
title: "Dotfiles repository commands"
description: "Project-specific development and verification commands for the dotfiles harnesses."
resource: /AGENTS.md
---

# Dotfiles repository commands

Run commands from the repository root. The portable operating manual is in
`ai/shared/instructions/AGENTS.md`; follow it alongside these project-specific instructions.

- `bun run check` checks generated Claude settings, Codex hooks and Codex agents, then runs the
  `tests/ai` suite. `bun run test` runs that test suite independently.
- `bun run render` regenerates the Claude settings, Codex hooks and Codex agents from their sources.
  Edit the source inventories and shared definitions rather than generated sections or agent files.
- `bun run check:claude-schemas` and `bun run check:codex-hook-schemas` compare the vendored
  schemas with their recorded upstream versions. Both require network access; report connection
  failures as an unverified check. Their corresponding `sync:` commands update vendored schemas
  and must follow the upstream-maintenance procedure in the operating manual.
- `bun run new` is the harness item scaffolder; follow the applicable harness-authoring skill when
  creating a skill, agent, hook, command or workflow.

The repository does not currently configure standalone formatter, linter, type-check, or build
commands. Do not report those checks as passed unless a project command is added and run.
