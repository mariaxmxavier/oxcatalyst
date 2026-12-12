# Migrating an existing workstation

Use this when agent configuration was previously deployed from the workstation configuration
and provisioning repositories. Agent definitions, skills, hooks, policies and the deploy engine now
live only in oxcatalyst; oxide still owns execution infrastructure.

1. Update the workstation configuration and provisioning checkouts to their `main` branches.
   Neither deploys agent configuration any more, and `main.ps1` no longer installs Bun.
2. Clone this repository and run `mise install`, then `.\bin\oxcatalyst.ps1 setup`.
3. Preview, then deploy: `.\bin\oxcatalyst.ps1 install -n`, then `.\bin\oxcatalyst.ps1 install`.
   `install` applies both harnesses and cleans stale entries (`clean_on_install`). Old
   `dotfiles`-named hook adapters and agents are moved to `<harness dir>-backups/<timestamp>/`,
   not deleted. Credentials, history and sessions (`[runtime].keep`) are never touched.
4. Run `oxide install` afterwards. A copy-mode deploy resets `~/.claude/settings.json` and
   `~/.codex/hooks.json`; `oxide install` re-applies the oxide-shell and rtk hooks idempotently.
5. Verify: `.\bin\oxcatalyst.ps1 status` exits 0, and `bun run check` passes.
6. Remove leftovers by hand: an untracked `node_modules/` in the workstation configuration
   checkout, and the backups once you have confirmed nothing in them is needed.

## Renames

| Before | After |
|---|---|
| `hook-adapters/dotfiles`, later `hook-adapters/oxcatalyst` | removed; Codex runs `$CODEX_HOME/hooks/run-codex.mjs` |
| `agents/dotfiles` | `agents/oxcatalyst` |
| `dotfiles hook` (stderr prefix) | `oxcatalyst hook` |
| `DOTFILES_ROOT` for the harness engine | `OXCATALYST_ROOT` |
| `~/.claude/hooks/run.mjs` | `~/.claude/hooks/run-claude.mjs` |

After the flat-layout restructure (one top-level folder per component kind), existing links point
at removed folders such as `shared/` and `harnesses/`. Run `oxcatalyst install` once to repair them;
the stale `$CODEX_HOME/hook-adapters/` folder is moved to the backup folder as an extra.

## Known limitation

Moving the oxide hook declarations into oxcatalyst is deferred, because it would make oxcatalyst
depend on oxide. Hence the ordering: `oxcatalyst install`, then `oxide install`.
