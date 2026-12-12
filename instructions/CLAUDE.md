---
type: Instructions
title: "CLAUDE"
description: "User-level Claude Code instructions, linked to ~/.claude/CLAUDE.md by manifests/claude.toml."
resource: /instructions/CLAUDE.md
---

<!--
User-level Claude Code instructions, linked to ~/.claude/CLAUDE.md by manifests/claude.toml.
It stays thin: the content lives in instructions/AGENTS.md (shared with Codex), which
manifests/claude.toml links to ~/.claude/AGENTS.md and the import below loads into every session.
Block-level HTML comments like this one are stripped before the file reaches Claude's context.
-->
@~/.claude/AGENTS.md

Follow the instructions in the repository where you are working.
