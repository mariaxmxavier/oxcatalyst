---
type: Test
title: ruflo-mcp.test.ts
description: Tests the shared Ruflo MCP launcher command and its Claude plugin and Codex config wiring.
resource: /tests/ai/ruflo-mcp.test.ts
---

# ruflo-mcp.test.ts

Checks `rufloCommand()` (pinned npm release, shell only on Windows, `XAVIER_RUFLO_CLI` override),
the Claude `.mcp.json` plugin declaration and the Codex `[mcp_servers.ruflo]` entry and link.
