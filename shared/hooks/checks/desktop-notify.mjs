/**
 * Show an OS desktop notification when Claude Code needs input or finishes.
 *
 * Event: Notification, matcher claude: permission_prompt|idle_prompt|agent_needs_input|agent_completed. TODO(new): name the event fields this check reads.
 * Returns null to allow, { deny, message } to block, or { context } to add model context.
 * Keep it pure: no network, no writes. Any unexpected input allows.
 */

export function check(event) {
  if (event?.hook_event_name !== "Notification") return null;

  // TODO(new): decide, then return null, { deny, message } or { context }.
  return null;
}
