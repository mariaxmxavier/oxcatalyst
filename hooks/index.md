# hooks

Every hook file: checks (one per inventory id), shared helpers, the Claude and Codex adapters, the inventory and the rendered Codex hooks.json.

* [codex.hooks.json](codex.hooks.json.md) - Codex hook registrations rendered from hooks/inventory.yaml; do not edit.
* [compact-restore.mjs](compact-restore.mjs.md) - Restore the matching session's bounded pre-compaction Git snapshot.
* [compact-snapshot.mjs](compact-snapshot.mjs.md) - Capture bounded Git state before compaction.
* [compact-state.mjs](compact-state.mjs.md) - Resolve per-harness state without using event session identifiers as paths.
* [desktop-notify-stop.mjs](desktop-notify-stop.mjs.md) - Send a generic desktop notification when the main Claude agent produces a response.
* [desktop-notify.mjs](desktop-notify.mjs.md) - Send a desktop notification for Claude Notification events.
* [edited-files.mjs](edited-files.mjs.md) - Resolve the files a PostToolUse file-edit tool wrote inside the working directory, filtered by a regex or predicate.
* [harness-session-start.mjs](harness-session-start.mjs.md) - Add a short reminder when a Codex session starts.
* [inventory.yaml](inventory.yaml.md) - Hook intent, one entry per hook: the single source for Claude and Codex hook registration.
* [mermaid-prompt.mjs](mermaid-prompt.mjs.md) - Add context to load mermaid-graph for diagram requests.
* [mermaid-validate.mjs](mermaid-validate.mjs.md) - Validate Mermaid diagrams written by a file edit and block on syntax errors.
* [message.mjs](message.mjs.md) - Builds the systemMessage line every oxcatalyst hook shows the user, for both Claude Code and Codex.
* [no-poll-loops.mjs](no-poll-loops.mjs.md) - Deny Bash commands that poll with a sleep loop or `watch -n`.
* [notification.mjs](notification.mjs.md) - Cross-platform desktop notification construction and detached delivery.
* [notify-codex.config.md](notify-codex.config.md) - Portable Codex settings for the hook adapter folder.
* [notify-codex.mjs](notify-codex.mjs.md) - Codex notify receives one JSON argument, independently of lifecycle hooks.
* [npm-script-preference.mjs](npm-script-preference.mjs.md) - Deny package-runner calls (npx, bunx, pnpm dlx, ...) when package.json has a script for that binary.
* [okf-docs.mjs](okf-docs.mjs.md) - Require OKF frontmatter on created Markdown concepts and indexes for folders containing written files.
* [python-docstrings.mjs](python-docstrings.mjs.md) - Inspect edited Python files with Python's standard-library AST.
* [python-docstrings.py](python-docstrings.py.md) - Report common missing Google-style Python docstring sections.
* [python-files.mjs](python-files.mjs.md) - Resolve edited Python files without permitting paths outside the working directory.
* [python-format.mjs](python-format.mjs.md) - Format edited Python files using the installed Black executable.
* [run-claude.mjs](run-claude.mjs.md) - Claude Code adapter for the shared hook checks.
* [run-codex.mjs](run-codex.mjs.md) - Codex adapter for the shared hook checks.
* [uv-preference.mjs](uv-preference.mjs.md) - Deny `pip install|uninstall` in a project managed by uv.
