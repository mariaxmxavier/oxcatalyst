/** Add a short reminder when a Codex session starts. */
export function check(event) {
  if (event?.hook_event_name !== "SessionStart") return null;
  return {
    context:
      "Workstation agent configuration is managed by dotfiles. Check local AGENTS.md guidance before editing.",
  };
}
