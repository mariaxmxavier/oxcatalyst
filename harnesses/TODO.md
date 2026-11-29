<!--
  TODO.md — open work for the Claude Code and Codex harnesses (ai/harnesses/*).
  What it is: the backlog left after the 2026-11-29 harness-defaults session.
  What it does: lists every selected item that is not implemented yet, plus known gaps and
  follow-ups, with enough detail to pick each one up cold. Tick an item and delete it once merged.
-->

# Harness TODO

Status on 2026-11-29: Claude settings, permissions policy, status line, Ctrl+F keybinding,
Codex `config.toml`, shared `AGENTS.md` install, Claude-only agents, and `harness-doctor` for
both harnesses are done (`bun run check` green at 96 tests). Everything below is open.

## 1. Hooks (wave 2): not done

The hooks agent was **stopped while scaffolding**. First check what it left:

- [ ] Run `git status ai/shared/hooks ai/harnesses tests/ai` and `bun run check`. Remove or finish any
      half-made check, fixture or `inventory.yaml` entry. Leftover `TODO(new)` markers fail
      `tests/ai/authoring.test.ts`.

Build each hook with `bun run new hook <id> --description ... --event X [--claude M] [--codex M]`
and follow `ai/shared/skills/harness-authoring`. Keep decisions pure (in `checks/`), keep I/O in
adapters, fail open, and give every file a header comment.

### H3: `no-poll-loops` on Codex
- [ ] Add `codex: Bash` to its matcher in `ai/shared/hooks/inventory.yaml`.
- [ ] Codex on Windows sends **PowerShell**. Also deny `Start-Sleep`/`sleep` inside
      `while`/`do`/`for`/`foreach` loops, and allow a single standalone `Start-Sleep`.
- [ ] Add fixtures for POSIX and PowerShell. Mark Codex-only fixtures with `harnesses: [codex]`.

### H8: Python, Black + Google docstrings (hook only)
PostToolUse on file edits. Claude matcher: `Write|Edit` (add `MultiEdit` only if the schema confirms it).
Codex matcher: `apply_patch`; the file paths come from the `*** Add File:` / `*** Update File:` headers.
- [ ] `python-format`: run `black --quiet <file>` on each edited `.py`/`.pyi` file inside `cwd`. Black
      reads `[tool.black]` from pyproject. Return context only when the file was reformatted or has
      a syntax error. Do nothing if black is missing.
- [ ] `python-docstrings`: check the Google style guide §3.8
      (https://google.github.io/styleguide/pyguide.html) using a stdlib-`ast` Python script:
      - a module docstring;
      - docstrings on public functions and classes;
      - an `Args:` section naming each parameter;
      - `Returns:` or `Yields:`;
      - `Raises:` when the body raises.

      Report findings as context and never deny. Cap the output length.
- [ ] Share one helper, "edited python files from event", between the two checks.
- [ ] **Follow-up the user asked for:** create a code-writing agent or skill
      (`ai/shared/agents` or `ai/shared/skills`) that teaches Black + Google docstring style, so code
      comes out right the first time.

### H15: desktop notification
- [ ] Claude: a `Notification` hook with matchers `permission_prompt|idle_prompt|agent_needs_input|agent_completed`
      (verify the names in the schema). It shows an OS toast:
      - Windows: `powershell.exe` + WinRT `ToastNotificationManager`, no BurntToast;
      - macOS: `osascript`;
      - Linux: `notify-send`.

      Run it detached and fail open. Pass the text through env/argv and never splice it into script source.
- [ ] Codex: there is **no** Notification hook event. Wire `notify = [...]` in
      `ai/harnesses/codex/config.toml` to a small adapter in `ai/harnesses/codex/hooks/`. Codex passes
      the payload as one JSON argv arg (`agent-turn-complete`). Resolve `$CODEX_HOME` or `~/.codex`
      without an absolute machine path. Document how this differs from `tui.notifications = true`
      and avoid double toasts.
- [ ] Unit-test the event → `{title, body}` step and the per-OS command builder with a mocked spawn.

### H16: compaction snapshot
- [ ] `compact-snapshot` (Claude PreCompact): write `{session_id, trigger, custom_instructions, cwd, branch,
      dirty files (capped), last 5 commits, timestamp, transcript_path}` to
      `${CLAUDE_CONFIG_DIR:-~/.claude}/state/compact-snapshots/<session_id>.json`. Print nothing on
      stdout, because stdout becomes compaction instructions. Prune files older than 7 days.
- [ ] `compact-restore` (Claude SessionStart, matcher `compact`): re-inject the snapshot as
      `additionalContext`.
- [ ] Codex: PreCompact/PostCompact can't add context. Bind only if Codex SessionStart fires after
      compaction (check the vendored schema). If a snapshot dir is added under `$CODEX_HOME`, add it
      to `[runtime].keep`.

## 2. Home-directory cleanup: not done
- [ ] **C18 plugins:** move `~/.claude/plugins/{cache,marketplaces,installed_plugins.json,known_marketplaces.json}`
      to `~/.claude-backups/<timestamp>/plugins`. Do it with no Claude session running, because sessions
      load plugins. The harness already sets `enabledPlugins: {}`.
- [ ] Decide whether to clear `~/.codex/plugins` too (not requested yet).
- [ ] Install the harness: `dotfiles claude clean --dry-run` → `dotfiles claude clean`, then
      `dotfiles codex clean --dry-run` → `dotfiles codex`. Nothing from the harness is installed yet. The live
      `~/.claude/settings.json` and `~/.codex/config.toml` will be backed up and replaced.
- [ ] After install, trust the hooks in Codex `/hooks`, then check `/hooks`, `/agents`, `/skills` and
      the status line in both tools.

Already done (backups in `~/.claude-backups/20261129T100107`, `~/.codex-backups/20261129T100107`):
`~/.claude/skills` (openspec links + `synced/`), `~/.agents/skills/*` (openspec, find-skills),
`~/.codex/rules/default.rules`.

## 3. Schemas and version drift
- [ ] Claude schemas are vendored at 2.1.326; 2.1.332 is installed. Run `bun run sync:claude-schemas`.
- [ ] Codex hook schemas are at rust-v0.169.0; 0.172.0 is installed. Run `bun run sync:codex-hook-schemas`.
      Only `model-request.command.input` differs.
- [ ] Vendor Codex `codex-rs/core/config.schema.json` and add `tests/ai/codex-config.test.ts`, which
      validates `ai/harnesses/codex/config.toml` so a Codex upgrade catches removed keys.
- [ ] The schemastore keybindings schema lags the docs: the `Agents`, `DiffPanel` and `Pane` contexts are
      missing. Re-sync before binding into those contexts.

## 4. Known gaps and follow-ups
- [ ] `subagentStatusLine` (U10) is **deprecated** in 2.1.332 ("in favor of mods"). Its input
      contract was read from the CLI binary, not from the docs. Port it to a mod before it stops working.
- [ ] Ctrl+F: in fullscreen transcript mode Ctrl+F also pages down. The binding may close the
      transcript instead (Space still pages). Revisit if this gets in the way (`keybindings.md`).
- [ ] `SendMessage` allow rule is kept in `ai/shared/policies/permissions.yaml` as intent but not
      rendered, because the vendored schema rejects the tool name. Render it once the schema accepts it.
- [ ] `CLAUDE_CODE_ENABLE_FUNCTION_HOOKS=1` is not in the documented env vars. Confirm it still has an effect.
- [ ] Claude README: the `sync:claude-schemas` sentence and the Checks section should mention the
      vendored keybindings schema.
- [ ] Permissions for Codex: `permissions.yaml` renders Claude only. Add Codex bindings
      (approval/sandbox rules) when a Codex renderer exists.
- [ ] `plansDirectory` is fixed at `./docs/plans`. Category subfolders (`docs/plans/<category>/`)
      are a manual convention. Add a skill or hook if they should be automatic.
- [ ] Shared skills: only `harness-doctor` and `harness-authoring` exist. Decide which skills to add
      now that openspec and find-skills are gone.
- [ ] Rex session-start hook (from the old dotfiles) was dropped because rex is not installed.
      Re-add it only if Rex comes back.
