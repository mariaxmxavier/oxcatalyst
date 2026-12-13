# Skills

- Skills listed in `skills-lock.json` are upstream copies; never edit them by hand.
- Update them only with `oxcatalyst update`, which places each skill in its upstream domain folder.
- Deploy with `scripts/oxcatalyst.ps1`; never copy skills into global folders.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `mariaxmxavier/oxcatalyst` (via `gh`). See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
