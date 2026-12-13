---
okf_version: "0.3"
type: reference
title: Crew config and flags
description: How .herdr/crew.toml Roles, Duties and Profiles resolve to Claude and Codex launch flags.
resource: harnesses/shared/hooks-rs/src/crew.rs
---
# Crew config and flags

`oxcatalyst crew flags` resolves a **Role** in `.herdr/crew.toml` to the flags its agent is launched with. The output goes after `--` when the agent is started.

```
oxcatalyst crew flags <role> --agent <claude|codex> [--config <path>]
```

`--config` defaults to `.herdr/crew.toml` in the current directory. The command prints one line. An inherited Role prints an empty line.

## Format

The file uses herdr-crew's format. Oxcatalyst reads `profile` and `[[roles]]`, and ignores other keys.

```toml
profile = "balanced"          # optional, defaults to "default"

[[roles]]
name = "dev"
kind = "developer"            # Duty; if absent, guessed from the name

[roles.claude]                # optional per-key overrides
model = "opus"
effort = "low"
fallback_model = "sonnet"

[roles.codex]
model = "gpt-6.2-sol"
reasoning_effort = "high"
```

- **Duty** (`kind`): `solo`, `lead`, `developer`, `reviewer` or `researcher`. Without `kind`, a name containing `review` is a reviewer, `research` a researcher, `lead` a lead, `solo` solo, and anything else a developer.
- **Profile**: `default`, `inherit`, `economy`, `balanced` or `quality`. `economy`, `balanced` and `quality` follow herdr-crew. `default` is Oxcatalyst's own: developers, reviewers and researchers run the light tier at medium effort, and solo and lead inherit.
- Explicit `[roles.<agent>]` values win over the Profile key by key. A Role can set only the model and keep the Profile's effort.

## Tier table

The tier table is read from the tracked snapshot `harnesses/shared/herdr-crew/upstream.toml`, which `oxcatalyst update` refreshes (see below). Current values:

| Tier | Claude | Codex |
| --- | --- | --- |
| frontier | `fable` | `gpt-6.2-astra` |
| strong | `opus` | `gpt-6.2-astra` |
| standard | `sonnet` | `gpt-6.2-sol` |
| light | `haiku` | `gpt-6-luna` |

## Upstream tracking

herdr-crew publishes no binaries, so `oxcatalyst update` keeps a research clone of `rarce/herdr-crew` and tracks two things from it: the tier table in `docs/models.md` and the `"version"` const of the status schema in `src/board/schema.rs`.

- The research clone lives at `%USERPROFILE%\.oxcatalyst\research\herdr-crew`. Set `OXCATALYST_HERDR_CREW_CLONE` to move it. The folder must not be a PATH entry or contain one; the command refuses otherwise.
- `oxcatalyst crew clone-dir` prints the folder that will be used.
- `oxcatalyst update` clones the repo (or fast-forwards it), then runs `crew track`.
- `oxcatalyst crew track [--clone <path>]` reads a clone without fetching. It prints one line per changed tier model, or `in sync`, and rewrites the snapshot.
- A status schema version change prints a `warning:` line and still refreshes the snapshot. Review `src/crew.rs` and this page before trusting the new tiers.
- A clone without a readable tier table fails and leaves the snapshot unchanged.

## Changing the effort

The `workflow-effort` skill (`harnesses/shared/skills/oxcatalyst/workflow-effort`) changes the Profile or one Role's model and effort in `.herdr/crew.toml` on request, then checks the result with `oxcatalyst crew flags`.

## Output

- Claude: `--model <model> --effort <effort>`, plus `--fallback-model <model>` when set.
- Codex: `-c model=<model> -c model_reasoning_effort=<effort>`.
