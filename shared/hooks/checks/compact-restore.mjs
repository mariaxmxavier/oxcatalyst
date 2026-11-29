/**
 * Restore the pre-compaction snapshot as model context after compaction.
 *
 * Event: SessionStart, matcher claude: compact, codex: compact. TODO(new): name the event fields this check reads.
 * Returns null to allow, { deny, message } to block, or { context } to add model context.
 * Keep it pure: no network, no writes. Any unexpected input allows.
 */

export function check(event) {
  if (event?.hook_event_name !== "SessionStart") return null;

  // TODO(new): decide, then return null, { deny, message } or { context }.
  return null;
}
