---
name: xavier-orchestration
description: Use when the user asks Xavier or Ruflo to coordinate ordinary software work, run a task workflow, or inspect its workers.
metadata:
  area: orchestration
type: Skill
title: Xavier orchestration
resource: /ai/shared/skills/xavier-orchestration/SKILL.md
---

# Xavier orchestration

Use the workspace's configured Ruflo coordinator for task state and the Xavier host for workspaces, provider processes, and terminal sessions.

1. Check that the Ruflo MCP server is available. For existing work, look up the task and its worker binding before acting. For new work, record the task, its dependencies, completion criteria, and a stable dispatch request ID.
2. Dispatch through Xavier's workspace controls. Use the configured provider and model. Use the task worker for one bounded software change with a clear file scope. For a workflow, start dependents only after their prerequisites report successful completion.
3. Follow task state through the coordinator and process state through the host. If a launch acknowledgement is lost, reconcile the request ID before considering another attempt. If Ruflo is unavailable, retain access to existing terminal output and report that coordination is degraded.
4. Review outputs and verification before marking completion. Stop a worker only when authorized. Closing a client detaches the session.

Open the visual console with xavier tui. A native Codex or Claude Code session remains the provider interface, with Xavier coordination available through its managed skills, agents, and MCP configuration.
