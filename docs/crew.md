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

| Tier | Claude | Codex |
| --- | --- | --- |
| frontier | `fable` | `gpt-6.2-astra` |
| strong | `opus` | `gpt-6.2-astra` |
| standard | `sonnet` | `gpt-6.2-sol` |
| light | `haiku` | `gpt-6-luna` |

## Changing the effort

The `workflow-effort` skill (`harnesses/shared/skills/oxcatalyst/workflow-effort`) changes the Profile or one Role's model and effort in `.herdr/crew.toml` on request, then checks the result with `oxcatalyst crew flags`.

## Output

- Claude: `--model <model> --effort <effort>`, plus `--fallback-model <model>` when set.
- Codex: `-c model=<model> -c model_reasoning_effort=<effort>`.
