---
type: Workflow
title: "haiku-implement"
description: "Runs as /haiku-implement: every code-writing agent runs on Haiku at medium effort, one coder per file-disjoint work item, then a build check with up to two fix rounds."
resource: /ai/harnesses/claude/workflows/haiku-implement.js
timestamp: 2026-12-10T00:00:00Z
---

# haiku-implement

Implementation workflow. Coders and fixers use `model: 'haiku'`, `effort: 'medium'`.

Args: `{ objective, items?: [{ id, brief, files }], check?, maxFixes? }`. Without `items`, a planner on the
session model (no edits) splits the objective into at most four file-disjoint items. With `check` (for example
`cargo clippy -p oxide-rtk --all-targets`), a Haiku agent runs it and fixes failures, up to `maxFixes` rounds (default 2).
