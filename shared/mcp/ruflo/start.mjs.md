---
type: Script
title: start.mjs
description: Launches the Ruflo MCP server over stdio for Claude Code and Codex.
resource: /ai/shared/mcp/ruflo/start.mjs
---

# start.mjs

Runs `ruflo mcp start` with the current Node. It selects `XAVIER_RUFLO_CLI` first, then the built
runtime under `XAVIER_CLI_HOME` or the sibling Xavier checkout. If that runtime is absent it runs
the pinned npm release. Bump `RUFLO_VERSION` with the Ruflo gitlink in xavier-cli. Codex imports
the module and calls `main()`.
