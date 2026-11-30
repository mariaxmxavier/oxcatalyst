---
type: Instructions
title: "Dotfiles repository commands"
description: "Project-specific development and verification commands for the dotfiles harnesses."
resource: /AGENTS.md
---

# Dotfiles repository commands

Run commands from the repository root. The portable operating manual is in
`ai/shared/instructions/AGENTS.md`; follow it alongside these project-specific instructions.

- `bun run check` checks generated Claude settings, Codex hooks and Codex agents, then the vendored
  Ruflo assets (`check:ruflo-assets`), then runs the `tests/ai` suite. `bun run test` runs that test
  suite independently.
- `bun run check:ruflo-assets` compares the vendored `ai/shared/ruflo` tree with its manifest and,
  when the pinned upstream checkout is present, with a fresh regeneration from it. Without the
  checkout it verifies the folder against `manifest.json` only and says so. `bun run sync:ruflo-assets`
  regenerates `ai/shared/ruflo` from the pinned checkout (`RUFLO_UPSTREAM_DIR` or the default
  upstream location); it is an upstream update and must follow the upstream-maintenance procedure in
  the operating manual: resolve the upstream revision, test the candidate, and ask for consent before
  the vendored files replace the installed ones. Commit the complete regenerated tree, including new
  files and the `ai/shared/index.md` link, so the committed revision passes `check:ruflo-assets`.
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
