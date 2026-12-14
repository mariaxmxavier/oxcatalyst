# oxcatalyst

Single source of truth for Claude Code and Codex skills on native Windows. Skills live under
`harnesses/shared/skills/<domain>/<skill>/` (provider-only skills under `harnesses/claude/skills` or
`harnesses/codex/skills`) and are linked globally, one directory symlink per skill. Hooks (`harnesses/shared/hooks`) and
agents (`harnesses/<claude|codex>/agents`, when present) are linked as folders into
`~/.claude/{hooks,agents}` and `~/.codex/{hooks,agents}`.

| Provider | Global skills directory |
|---|---|
| Claude Code | `~/.claude/skills/` |
| Codex | `~/.agents/skills/` |

```powershell
cargo run --manifest-path harnesses/shared/hooks-rs/Cargo.toml --bin oxcatalyst -- install --force --verbose
# Open a new terminal after the first install adds scripts/ to the user PATH.
oxcatalyst sync                                      # --dry-run previews changes
oxcatalyst status
oxcatalyst uninstall
oxcatalyst update                                    # refresh upstream skills, pinned by skills-lock.json
```

`--force` erases the global `skills`, `agents` and `hooks` folders of `~/.claude` and `~/.codex`
(plus `~/.agents/skills`, keeping Codex's `~/.codex/skills/.system`) before linking. Without it,
only links pointing into this repository are created or removed.

The installer builds and installs `scripts/oxcatalyst.exe` plus the hook, notification, wizard, and
HITL binaries. Rust maintenance utilities live in `harnesses/shared/hooks-rs`:

```powershell
cargo run --manifest-path harnesses/shared/hooks-rs/Cargo.toml --bin list_skills
cargo run --manifest-path harnesses/shared/hooks-rs/Cargo.toml --bin check_frontmatter -- .
```

The skill discovery and linking behavior was adapted from mattpocock/skills `scripts/` (MIT).

Upstream skills are Matt Pocock's (github.com/mattpocock/skills, MIT), refreshed weekly by
`.github/workflows/skills-sync.yml`.

## Herdr

See [How to run Herdr with everything set](harnesses/herdr/README.md) for the full setup: prerequisites, crew roles, Claude and Codex panes, hook trust, the Zoetrope key and troubleshooting.
