# oxcatalyst

Single source of truth for Claude Code and Codex skills on native Windows. Skills live under
`harnesses/shared/skills/<domain>/<skill>/` (provider-only skills under `harnesses/claude/skills` or
`harnesses/codex/skills`) and are linked globally, one directory symlink per skill. Hooks (`harnesses/shared/hooks`) and
agents (`harnesses/claude/agents`, `harnesses/codex/agents`) are linked as folders into
`~/.claude/{hooks,agents}` and `~/.codex/{hooks,agents}`.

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

`scripts/link-skills.sh`, `list-skills.sh` and `check-frontmatter.mjs` (`npm run check`) are adapted
from mattpocock/skills `scripts/` (MIT); `sync-plugin-version.mjs` is omitted because this repo
publishes no Claude plugin.

Upstream skills are Matt Pocock's (github.com/mattpocock/skills, MIT), refreshed weekly by
`.github/workflows/skills-sync.yml`.
