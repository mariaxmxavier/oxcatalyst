# Oxcatalyst

The agent harness for this workstation: the policies, skills, hooks and adapters that shape how Claude Code and Codex sessions work, alone or as a crew run through Herdr.

## Language

### Crew

**Parent agent**:
The one Claude Code or Codex session a person talks to, which splits work and hands it to **Workers**.
_Avoid_: Orchestrator, coordinator, main agent

**Worker**:
A separate Claude Code or Codex session, started by the **Parent agent** in its own Herdr pane, that carries out one delegated task.
_Avoid_: Subagent (that is a session-internal helper, not a separate session), child, drone

**Subagent**:
A helper spawned inside one session by that agent's own tooling; it shares the session's transcript tree, unlike a **Worker**.
_Avoid_: Worker

**Role**:
A named seat in a crew that one **Worker** (or the **Parent agent**) fills, with its own **Duty**, agent kind, model and effort.
_Avoid_: Persona, slot

**Duty**:
The kind of work a **Role** does: solo, lead, developer, reviewer or researcher.
_Avoid_: Job, function

**Profile**:
A named mapping from each **Duty** to a model tier and effort, applied to every **Role** at once.
_Avoid_: Preset, tier set

### Shell

**Oxide bash**:
The native Windows Bash from the Oxide distribution, used by agents for shell commands.
_Avoid_: Git Bash, WSL bash, MSYS bash

### Dependencies

**Research clone**:
A source checkout of an upstream project kept only for reading, debugging and experiments; nothing on PATH runs from it.
_Avoid_: Vendor copy, fork

**Production binary**:
The official released executable of an upstream project, installed on PATH and used day to day.
_Avoid_: Local build
