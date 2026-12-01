---
type: Script
title: start.mjs
description: Launches the Ruflo MCP server over stdio for Claude Code and Codex.
resource: /ai/shared/mcp/ruflo/start.mjs
---

# start.mjs

Runs `ruflo mcp start` with the current Node and the pinned npm release. Update `RUFLO_VERSION`
when a new release has passed compatibility checks. Codex imports the module and calls `main()`.
