# checks

One check module per hook id; each exports check(event) and a PASS message.

* [compact-restore.mjs](compact-restore.mjs.md) - Restore the matching session's bounded pre-compaction Git snapshot.
* [compact-snapshot.mjs](compact-snapshot.mjs.md) - Capture bounded Git state before compaction.
* [desktop-notify.mjs](desktop-notify.mjs.md) - Send a desktop notification for Claude Notification events.
* [desktop-notify-stop.mjs](desktop-notify-stop.mjs.md) - Notify when Claude produces a response.
* [harness-session-start.mjs](harness-session-start.mjs.md) - Add a short reminder when a Codex session starts.
* [mermaid-prompt.mjs](mermaid-prompt.mjs.md) - Add context to load mermaid-graph for diagram requests.
* [mermaid-validate.mjs](mermaid-validate.mjs.md) - Validate Mermaid diagrams written by a file edit and block on syntax errors.
* [no-poll-loops.mjs](no-poll-loops.mjs.md) - Deny Bash commands that poll with a sleep loop or `watch -n`.
* [npm-script-preference.mjs](npm-script-preference.mjs.md) - Deny package-runner calls (npx, bunx, pnpm dlx, ...) when package.json has a script for that binary.
* [okf-docs.mjs](okf-docs.mjs.md) - Require OKF frontmatter on created Markdown concepts and indexes for folders containing written files.
* [python-docstrings.mjs](python-docstrings.mjs.md) - Inspect edited Python files with Python's standard-library AST.
* [python-format.mjs](python-format.mjs.md) - Format edited Python files using the installed Black executable.
* [uv-preference.mjs](uv-preference.mjs.md) - Deny `pip install|uninstall` in a project managed by uv.
* [xavier-ui-autostart.mjs](xavier-ui-autostart.mjs.md) - Start the Xavier UI in its own window at session start when it is not already running.
