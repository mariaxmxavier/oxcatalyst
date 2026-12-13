---
name: workflow-effort
description: Change the crew effort Profile or one Role's model and effort in .herdr/crew.toml when the user asks to switch to a stronger or cheaper setting, raise or lower effort, or change a Worker's model. Use for requests like "use quality for this task", "set the reviewer to opus", or "go back to economy".
---

# Workflow effort

Changes how the crew runs. The **Profile** sets each **Duty**'s model tier and effort. A **Role** can override its own model or effort. This skill edits `.herdr/crew.toml` and checks the result with `oxcatalyst crew flags`.

## Profiles

- `default`: developers, reviewers and researchers use haiku at medium (Codex: `gpt-6-luna` at medium). Lead and solo inherit.
- `inherit`: no model flags at all. Every Role uses the agent's own settings.
- `economy`: cheaper tiers, medium effort for most Duties.
- `balanced`: strong tier for lead and reviewer, standard for developer.
- `quality`: frontier tier for lead, solo and reviewer, strong at xhigh for developer.

Use the Profile when the user wants the whole crew changed. Use a Role override when they name one Role.

## Steps

1. Find the config. Use `.herdr/crew.toml` in the current project. If it does not exist, create it with `profile = "default"` and ask before adding Roles.
2. Read the current file and note the `profile` value and any `[roles.claude]` or `[roles.codex]` tables.
3. Make the smallest edit:
   - Whole crew: set the top-level `profile = "<name>"`.
   - One Role: under `[[roles]]` with that `name`, set keys in `[roles.claude]` (`model`, `effort`, `fallback_model`) or `[roles.codex]` (`model`, `reasoning_effort`). Explicit keys win over the Profile, key by key. Leave the other keys alone.
   - To return a Role to the Profile, delete its override keys.
4. Check the result for each agent the Role runs under:

   ```
   oxcatalyst crew flags <role> --agent claude
   oxcatalyst crew flags <role> --agent codex
   ```

   The output is the flags that go after `--` when the Worker starts. If the command fails, fix the file and check again.
5. Report the change in one or two lines: the Profile or Role, and the flags it now resolves to.

## Rules

- Edit only `.herdr/crew.toml`. Do not edit Herdr, herdr-crew or Oxcatalyst code.
- Keep herdr-crew's key names. Use `effort` for Claude and `reasoning_effort` for Codex.
- Effort names are `low`, `medium`, `high` and `xhigh`. Codex also accepts `ultra`.
- Models are tier-table names (`haiku`, `sonnet`, `opus`, `fable`, `gpt-6-luna`, `gpt-6.2-sol`, `gpt-6.2-astra`) or any other model id the user gives.
- Changes apply to Workers started after the edit. Running Workers keep their flags.
