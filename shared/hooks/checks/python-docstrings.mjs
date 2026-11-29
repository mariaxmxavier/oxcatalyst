/**
 * Report missing or incomplete Google-style docstrings in Python files a file-edit tool just wrote.
 *
 * Event: PostToolUse, matcher claude: Write|Edit, codex: apply_patch. TODO(new): name the event fields this check reads.
 * Returns null to allow, { deny, message } to block, or { context } to add model context.
 * Keep it pure: no network, no writes. Any unexpected input allows.
 */

export function check(event) {
  if (event?.hook_event_name !== "PostToolUse") return null;
  const input = event?.tool_input;
  if (typeof input !== "object" || input === null) return null;

  // TODO(new): decide, then return null, { deny, message } or { context }.
  return null;
}
