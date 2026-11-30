---
type: Test
title: "sync-ruflo-assets.test.ts"
description: "Tests the Ruflo asset sync: the Xavier rename of display words, the xavier- prefix on every agent, command and skill with rewritten references and no name collision with ai/shared, machine path and secret guards, OKF frontmatter for vendored Markdown, the pinned revision, --check passing on the committed output and failing on modified or unexpected files, and the manifest with no timestamps."
resource: /tests/ai/sync-ruflo-assets.test.ts
timestamp: 2026-11-29T00:00:00Z
---

# sync-ruflo-assets.test.ts

Checks `scripts/harness/sync-ruflo-assets.ts`: `--check` passes on the committed ai/shared/ruflo
output, fails when a vendored file is modified or an unexpected file appears, and the committed
output contains no machine paths or secrets. A fresh sync reproduces the committed manifest when the
pinned upstream checkout is present. The prefix and reference tests check that every committed item
carries the prefix, that no name collides with ai/shared/agents, ai/shared/commands or ai/shared/skills,
that every relative link inside the item folders resolves, apart from known upstream placeholders, and
that every xavier- name cited in a code span, a quoted string or a slash command resolves to a vendored
agent, command, skill or file.
