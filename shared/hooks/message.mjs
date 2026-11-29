/**
 * The systemMessage every dotfiles hook shows the user, whatever it decides.
 *
 * Both harness adapters call this so each hook run prints one line in the session: the check's
 * own `message` when it returns one, otherwise its exported `PASS` line, otherwise a generic line
 * built from the hook id. Claude Code and Codex accept systemMessage on every hook event.
 */
export function systemMessage(id, result, pass) {
  if (typeof result?.message === "string" && result.message.trim()) return result.message;
  if (result?.deny) return `${id}: blocked`;
  if (typeof pass === "string" && pass.trim()) return pass;
  return typeof result?.context === "string" && result.context.trim() ? `${id}: context added` : `${id}: ok`;
}
