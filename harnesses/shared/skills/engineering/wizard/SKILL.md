---
name: wizard
description: Generate a declarative Rust-run YAML wizard that walks a human through steps only they can perform. Use when provisioning infrastructure, setting up credentials or CI secrets, walking an unfamiliar third-party dashboard, or running a one-off migration or cutover. Don't invoke this for steps the agent can perform itself.
---

# Wizard

A **wizard** is a YAML file run by the Rust `oxcatalyst-wizard` CLI. It walks a human through a manual procedure, opens URLs, gives exact instructions, captures values, and can write `.env` entries or GitHub secrets and variables. It might configure third-party services, run a one-off migration, or move a project from one state to another.

Start from [template.yaml](template.yaml). The Rust runner provides stage progress, confirmation gates, browser opening, hidden secret entry, idempotent `.env` upserts, `gh secret`/`gh variable` writes, and a closing summary. **Your job is only to scope the procedure and author its stages.** Keep the shared runner behavior in Rust; author each procedure as data.

A wizard is ephemeral by default: built for one run, saved to a scratch or `scripts/` path, deleted when the job's done. Commit it only when the user wants a repeatable setup path that should live in the repo.

## Process

### 1. Scope the procedure

Work out every manual step the human must take and every value that gets captured along the way. Read the repo first, don't ask cold:

- For setup: `.env`, `.env.example`, `.env.*`, `README`, `docker-compose*`, framework config, and `.github/workflows/*` (every `secrets.*` / `vars.*` reference is a value the wizard must produce).
- For a migration or transition: the current state, the target state, and the irreversible actions between them.

Then show the user the ordered list of stages and the values each produces, and confirm: they may add, drop, or reorder.

**Done when:** every stage is named in order, and for each captured value you know (a) where the human gets it, (b) where it's written (`.env`, a GitHub secret, both, or nowhere; some stages are pure actions), and (c) whether it's secret (hidden entry) or public.

### 2. Map each stage's journey

For each stage, write the precise path a human follows: which URL to open, what to do there, where a value is shown, which variable it fills: e.g. "Dashboard → Developers → API keys → Reveal test key → copy". Where you don't actually know the current UI or the exact command, say so and ask the user or check the docs: never invent steps that may not exist.

**Done when:** every stage traces to concrete instructions a stranger could follow.

### 3. Author the wizard

Copy `template.yaml` to the target path. Replace the example with one `stages` entry per step, in dependency order. Each stage has a `title`, optional `url`, an `instructions` list, and zero or more `captures`. Mark credentials with `secret: true`, persist values with `write_env: true`, and request GitHub writes only when CI needs them using `github_secret: true` or `github_variable: true`.

Hold the bar the template sets: provide the URL before asking for its value, hide secret input, persist each value that needs to survive a rerun, and write only the GitHub values CI actually needs. Ask for confirmation before any irreversible action. Keep each stage focused so its instructions remain visible.

### 4. Verify and hand off

- `oxcatalyst-wizard <file.yaml> --help` is not required; validate the file with `oxcatalyst-wizard <file.yaml>` only in a controlled interactive session, or run the Rust test suite for schema checks.
- Don't run it end-to-end yourself: it opens browsers and blocks on human input. Trace it statically instead: every value from step 1 is captured and lands where step 1 said, and every `set_secret` name exactly matches a `secrets.*` reference in CI.
- Tell the user how to run it. If it's a repeatable setup path, commit it and link it from the README so the next person runs the wizard instead of asking an AI.
