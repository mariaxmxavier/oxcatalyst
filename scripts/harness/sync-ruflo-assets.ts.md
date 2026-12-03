---
type: Source File
title: "sync-ruflo-assets.ts"
description: "Vendors the Ruflo agents, commands, skills, helpers, plugin manifests and statusline from the pinned upstream checkout into ai/shared/ruflo, renames user-visible words to Xavier, prefixes every agent, command and skill with xavier- and rewrites references to them, writes manifest.json, and with --check fails on any drift."
resource: /scripts/harness/sync-ruflo-assets.ts
timestamp: 2026-11-29T00:00:00Z
---

# sync-ruflo-assets.ts

Vendors the Ruflo assets that Xavier installs from the upstream revision pinned in
ai/shared/ruflo/UPSTREAM.md. `bun run sync:ruflo-assets` regenerates the folder;
`bun run check:ruflo-assets` (part of `bun run check`) fails on drift.

With the source checkout present, `--check` regenerates the expected output in memory and compares
it with the folder. Without the checkout it verifies the folder against manifest.json only.
Renames touch display fields and descriptions; identifiers, package specs, URLs and MCP tool IDs are
left as they are.

Every agent, command and skill gets the `xavier-` prefix in its file or folder name and in its
frontmatter name, so none can collide with ai/shared/agents or ai/shared/skills. Documentation files
(README.md and ALL-CAPS reports) and the generated folder indexes are not items. References to a
renamed item are rewritten: Markdown link targets keep their relative form, code spans and quoted
names that match an agent or skill, slash commands, and hyphenated names in prose. Single common words
in prose are left alone, and so are lines that call an upstream CLI or MCP tool. Machine paths and
secret-shaped tokens are refused.
