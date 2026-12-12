# oxcatalyst

Single source of truth for Claude Code and Codex skills on native Windows. Skills live under
`harnesses/shared/skills/<domain>/<skill>/` (provider-only skills under `harnesses/claude/skills` or
`harnesses/codex/skills`) and are linked globally, one directory symlink per skill:

| Provider | Global skills directory |
|---|---|
| Claude Code | `~/.claude/skills/` |
| Codex | `~/.agents/skills/` |

```powershell
.\scripts\oxcatalyst.ps1 install --force --verbose   # first run; adds scripts\ to the user PATH
oxcatalyst sync | status | uninstall                 # --dry-run previews any command
oxcatalyst update                                    # refresh upstream skills, pinned by skills-lock.json
```

`--force` erases the global `skills`, `agents` and `hooks` folders of `~/.claude` and `~/.codex`
(plus `~/.agents/skills`, keeping Codex's `~/.codex/skills/.system`) before linking. Without it,
only links pointing into this repository are created or removed.

Upstream skills are Matt Pocock's (github.com/mattpocock/skills, MIT), refreshed weekly by
`.github/workflows/skills-sync.yml`.
