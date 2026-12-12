import { readFileSync } from "node:fs";
/**
 * The systemMessage every oxcatalyst hook shows the user, whatever it decides.
 *
 * Both harness adapters call this so each hook run prints one line in the session: the check's
 * own `message` when it returns one; for added context, the context's first line (PASS describes
 * the case where nothing happened, so it would contradict the context); otherwise the exported
 * `PASS` line, otherwise a generic line built from the hook id. Claude Code and Codex accept
 * systemMessage on every hook event.
 */
export function systemMessage(id, result, pass) {
  if (typeof result?.message === "string" && result.message.trim()) return result.message;
  if (result?.deny) return `${id}: blocked`;
  if (typeof result?.context === "string" && result.context.trim()) {
    const first = result.context.trim().split(/\r?\n/)[0].replace(/:$/, "");
    return `${id}: ${first.length > 120 ? `${first.slice(0, 117)}...` : first}`;
  }
  if (typeof pass === "string" && pass.trim()) return pass;
  return `${id}: ok`;
}

/**
 * Hook ids declared in inventory.yaml beside this file. Checks share the folder with helpers and
 * adapters, so the adapters run only declared ids.
 */
export function declaredHookIds(inventoryUrl = new URL("./inventory.yaml", import.meta.url)) {
  const text = readFileSync(inventoryUrl, "utf8");
  return new Set([...text.matchAll(/^\s*-\s*id:\s*([a-z0-9][a-z0-9-]*)\s*$/gm)].map((m) => m[1]));
}
