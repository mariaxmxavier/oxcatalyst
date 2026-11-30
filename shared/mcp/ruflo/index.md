# ruflo

Ruflo coordination MCP server, shared by Claude Code and Codex.

* [start.mjs](start.mjs.md) - Starts `ruflo mcp start` over stdio. It prefers `XAVIER_RUFLO_CLI`, then looks for the bundled runtime in `XAVIER_CLI_HOME` or the sibling Xavier checkout, then falls back to the pinned npm release.
* `.mcp.json` - Claude plugin MCP declaration; runs `start.mjs` from the plugin root.
* [.claude-plugin/](.claude-plugin/index.md) - Declares the folder as the `ruflo-mcp` Claude plugin. Claude links it as `~/.claude/skills/ruflo-mcp`; Codex links it as `$CODEX_HOME/mcp/ruflo` and starts it from `config.toml` `[mcp_servers.ruflo]`.
