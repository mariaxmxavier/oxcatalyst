# Codex harness

The Codex user home is `$CODEX_HOME`, or `~/.codex` when that variable is unset. Its managed image is
declared in [`harness.toml`](harness.toml). The reconciler keeps only declared behavior entries and
the runtime state in `[runtime].keep`; other entries are moved to a recoverable backup outside the
Codex home.

Hook command schemas are vendored from OpenAI Codex's
[`codex-rs/hooks/schema/generated`](https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated).
Their exact release tag is recorded in [`schemas/VERSION`](schemas/VERSION) and `schemas/source.json`.
`bun run sync:codex-hook-schemas` updates them from the latest stable GitHub release, or from a
specified tag such as `bun run sync:codex-hook-schemas rust-v0.169.0`. The checked-in set can be
compared offline with `bun run check:codex-hook-schemas`.

| Source | Installed as | Mode |
|---|---|---|
| `ai/harnesses/codex/config.toml` | `$CODEX_HOME/config.toml` | regenerated copy |
| `ai/harnesses/codex/hooks.json` | `$CODEX_HOME/hooks.json` | regenerated copy |
| `ai/shared/hooks/` | `$CODEX_HOME/hooks/` | directory link |
| `ai/harnesses/codex/hooks/` | `$CODEX_HOME/hook-adapters/dotfiles/` | directory link |
| `ai/harnesses/codex/agents/` | `$CODEX_HOME/agents/dotfiles/` | directory link |
| each `ai/shared/skills/<name>/` | `$HOME/.agents/skills/<name>/` | child directory link |

`config.toml` and `hooks.json` are copies so Codex runtime state stays outside the checkout. If either
copy is edited, `dot codex apply` backs up the drifted file and restores the committed version. The
agent TOML is generated from [`ai/shared/agents/repo-reviewer.md`](../../shared/agents/repo-reviewer.md):
run `bun run render:codex-agents` after changing its portable name, description, or instructions;
`bun run check:codex-agents` reports stale generated files.

## Hooks

[`hooks.json`](hooks.json) registers a small SessionStart hook. The Codex adapter reads the event,
calls shared logic in `ai/shared/hooks/checks/harness-session-start.mjs`, and emits the
`SessionStart` response shape. It writes no files and makes no network requests. Errors and malformed
input are reported to stderr; the hook exits successfully without blocking the session. Review and
trust the registration in Codex's `/hooks` view.

## Commands

| Command | Effect |
|---|---|
| `dot codex status` | Report managed entries, runtime state, conflicts, drift and extra entries |
| `dot codex apply` | Create or repair declared links and regenerated copies, backing up conflicts first |
| `dot codex clean` | Apply the image and back up every non-runtime extra entry |
| `dot codex` | Clean the Codex home, preserving only declared runtime state and backing up other extras |
| `dot install` | Apply each harness declared in `links.toml`; Codex runs clean mode via `clean_on_install = true` |

The backup directory is outside `$CODEX_HOME`, at `$CODEX_HOME-backups/<timestamp>` (for a custom
home, beside that home). Codex runtime files such as credentials, session transcripts, history,
SQLite state and logs listed in `harness.toml` remain in place during cleanup.
