# hooks

Harness-neutral hook checks, their inventory and shared helpers.

* [checks/](checks/index.md) - One check module per hook id; each exports check(event) and a PASS message.
* [inventory.yaml](inventory.yaml.md) - Hook intent, one entry per hook: the single source for Claude and Codex hook registration.
* [message.mjs](message.mjs.md) - Builds the systemMessage line every dotfiles hook shows the user, for both Claude Code and Codex.
