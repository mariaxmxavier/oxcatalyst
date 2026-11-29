---
name: okf-docs
description: Use this skill when a task created or wrote files and documentation is needed, or when the okf-docs Stop hook blocks the end of a task listing missing OKF documents; it writes each document in the Open Knowledge Format (OKF v0.3) so Google Cloud Knowledge Catalog can ingest the repository as a bundle.
metadata:
  area: documentation
type: Skill
title: "okf-docs"
resource: /ai/shared/skills/okf-docs/SKILL.md
---

# OKF documentation

The `okf-docs` Stop hook ends a task only when every file it wrote has an OKF document. This skill
says what each document contains. Hand-written prose without frontmatter fails the hook.

## Quick start

For `src/api/client.ts` written in a task, the hook requires three documents:

```markdown
<!-- src/api/client.ts.md -->
---
type: Source File
title: client.ts
description: HTTP client that wraps the orders API with retries.
resource: /src/api/client.ts
tags: [api]
timestamp: 2026-11-29T00:00:00Z
generated:
  by: claude-code/2.1.326
  at: 2026-11-29T12:00:00Z
---

# Schema
Exports `createClient(options)`, returning `get` and `post`.
```

```markdown
<!-- src/api/index.md -->
# api

* [client.ts](client.ts.md) - HTTP client that wraps the orders API with retries.
```

The root `index.md` carries the bundle metadata:

```markdown
---
okf_version: "0.3"
title: Repository name
description: What the repository covers and when to use it.
---

# Repository name

* [src](src/index.md) - Application source.
```

## Rules

- Co-locate: each file `F` gets `F.md` beside it; each folder from `F`'s folder up to the root gets
  `index.md`. A `*.md` file you create is itself a concept and carries its own frontmatter.
- Every concept's frontmatter has a non-empty `type`. Add `title`, `description`, and `resource`
  (the repo-relative path with a leading `/`). `tags`, `timestamp` and `generated` are optional.
- Folder `index.md` files have no frontmatter. They list each concept or subfolder as a bullet
  `* [name](path) - one-line description`, under a `#` heading.
- The root `index.md` alone carries `okf_version: "0.3"` in frontmatter.
- Never use `index.md` or `log.md` for a concept. `log.md` is optional and is dated `## YYYY-MM-DD`.
- Links are relative or start with `/` for the bundle root. Do not invent a link to a missing file.

| Mistake | Why it fails | Do instead |
|---|---|---|
| Writing `README.md` as the only doc | the hook looks for `F.md` and `index.md` | write `F.md` and the folder `index.md` |
| Frontmatter without `type` | a concept without `type` is skipped by OKF consumers | add `type: <kind>` (for example `Source File`) |
| Listing only the root `index.md` | folders on the path are also checked | add `index.md` to each folder that holds a created file |
| Putting `okf_version` in a non-root index | the root is the only place it is read | keep it to the root `index.md` |

## Before you hand over

| Question | If not | Action |
|---|---|---|
| Does every created file have `F.md` with `type`? | the hook denies the stop | write the missing document |
| Does every folder on the path have an `index.md` listing its concepts? | the hook denies the stop | add the bullet list |
| Is the root `index.md` present with `okf_version: "0.3"`? | the hook denies the stop | create it |

## Boundary

**Owns:** the OKF document shape this repository uses for created files and folders, and the
`okf-docs` Stop check's expectations (`ai/shared/hooks/checks/okf-docs.mjs`).

**Does not own:** the OKF specification itself (see `references/format.md`), the hook registration
(`harness-authoring`), and Knowledge Catalog upload, which is a separate `kcmd push` step.
