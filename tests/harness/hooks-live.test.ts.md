---
type: Test
title: "hooks-live.test.ts"
description: "End-to-end hook test: creates a real file in a throwaway git repository and runs every registered Claude Code hook through its exact command."
resource: /tests/harness/hooks-live.test.ts
timestamp: 2026-11-29T00:00:00Z
---

# hooks-live.test.ts

Checks that every hook exits 0 with no stderr inside its timeout and prints a systemMessage
(PreCompact stays silent), that python-format reformats the created file, python-docstrings
reports it, okf-docs blocks until it is documented, and compact-snapshot/compact-restore round-trip.
