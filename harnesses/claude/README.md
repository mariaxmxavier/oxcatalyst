# Claude Code harness

The image of the Claude Code user directory (`~/.claude`, or `$CLAUDE_CONFIG_DIR` when set).
[`harness.toml`](harness.toml) lists every entry that may exist there. Nothing else in that directory
may change Claude's behavior.

Targets Claude Code **<!-- claude-code-version -->2.1.326<!-- /claude-code-version -->**, the version
the vendored schemas in [`schemas/`](schemas) come from. Update it with `bun run sync:claude-schemas`.
That command resolves the latest stable release (npm dist-tag `stable`), vendors the settings schema
and the hook contract, and rewrites this version.

| Source | Installed as | Mode |
|---|---|---|
| `ai/harnesses/claude/CLAUDE.md` | `~/.claude/CLAUDE.md` | link |
| `ai/harnesses/claude/settings.json` | `~/.claude/settings.json` | copy, regenerated |
| `ai/harnesses/claude/hooks/` | `~/.claude/hooks/` | link |
| `ai/shared/skills/` | `~/.claude/skills/` | link |
| `ai/shared/agents/` | `~/.claude/agents/` | link |

## Commands

| Command | Effect |
|---|---|
| `dot claude status` | Report each entry as `ok`, `missing`, `conflict` or `drifted`; list `extra` entries and `foreign` files. Exit 1 when not in sync |
| `dot claude apply` | Create or repair every entry. Anything in the way is moved to `~/.claude-backups/<timestamp>/` |
| `dot claude clean` | `apply`, then move every top-level item that is neither an entry nor Claude runtime state (`[runtime].keep`) to the backup folder |
| `dot install` | Also runs `dot claude apply` |

Add `--dry-run` to `apply` or `clean` to print the plan without changing anything.

`settings.json` is a copy because Claude Code writes to it (for example `/config` and "always
allow"). Those writes show up as `drifted` and are replaced on the next `apply` or `clean`, after the
old copy is backed up. To keep a change, put it in this folder's `settings.json`.

`foreign` files are untracked files inside a linked source, such as a skill created through
`~/.claude/skills`. They are reported, not moved, because they live in this checkout. Commit or delete
them.

## Hooks

Hook intent lives in [`ai/shared/hooks/inventory.yaml`](../../shared/hooks/inventory.yaml), and the
check logic in `ai/shared/hooks/checks/<id>.mjs`. `bun run render:claude-settings` writes the `hooks`
key of `settings.json` from the inventory; `bun run check:claude-settings` fails when it is stale.

Every entry runs `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/hooks/run.mjs" <id>`.
[`hooks/run.mjs`](hooks/run.mjs) is the only Claude-specific code. It reads the event, runs the
check, and prints Claude's response. When the check allows, nothing is printed. A deny on
`PreToolUse` uses `permissionDecision: "deny"`. Any error allows the call and goes to stderr.

| id | Event | Matcher | Denies |
|---|---|---|---|
| `uv-preference` | PreToolUse | Bash | `pip install`/`uninstall` under a `uv.lock` |
| `npm-script-preference` | PreToolUse | Bash | `npx`, `bunx`, `pnpm dlx` and similar when a package.json script covers the binary |
| `no-poll-loops` | PreToolUse | Bash | `sleep` inside loops and `watch -n` |

## Checks

`bun run check` renders the settings in check mode and runs `tests/ai`. The tests validate
`settings.json` against the vendored settings schema. They also run every hook through `run.mjs`
with the fixtures in `tests/ai/fixtures/hooks/`, and validate each input and output against the
vendored hook contract.
