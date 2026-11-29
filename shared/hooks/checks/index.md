# checks

One check module per hook id; each exports check(event) and a PASS message.

* [compact-restore.mjs](compact-restore.mjs.md) - Restore the pre-compaction snapshot as model context after compaction.
* [compact-snapshot.mjs](compact-snapshot.mjs.md) - Save the session's git state to a snapshot file before context compaction.
* [desktop-notify.mjs](desktop-notify.mjs.md) - Show an OS desktop notification when Claude Code needs input or finishes.
* [harness-session-start.mjs](harness-session-start.mjs.md) - Add a short reminder when a Codex session starts.
* [no-poll-loops.mjs](no-poll-loops.mjs.md) - Deny Bash commands that poll with a sleep loop or `watch -n`.
* [npm-script-preference.mjs](npm-script-preference.mjs.md) - Deny package-runner calls (npx, bunx, pnpm dlx, ...) when package.json has a script for that binary.
* [okf-docs.mjs](okf-docs.mjs.md) - Block the end of a task until every file it created has an OKF document (okf-docs skill).
* [python-docstrings.mjs](python-docstrings.mjs.md) - Report missing or incomplete Google-style docstrings in Python files a file-edit tool just wrote.
* [python-format.mjs](python-format.mjs.md) - Run Black on Python files a file-edit tool just wrote inside the working directory.
* [uv-preference.mjs](uv-preference.mjs.md) - Deny `pip install|uninstall` in a project managed by uv.
