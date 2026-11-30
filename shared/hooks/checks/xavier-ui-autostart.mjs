/** Start the Xavier UI at session start when it is not already running. */
import { fileURLToPath } from "node:url";
import { ensureXavierUi } from "../xavier-ui.mjs";

export const PASS = "xavier-ui-autostart: ok";

const DOTFILES_ROOT = fileURLToPath(new URL("../../../../", import.meta.url));

export function check(event, { env = process.env, ...deps } = {}) {
  if (event?.hook_event_name !== "SessionStart") return null;
  const result = ensureXavierUi({ env, dotfilesRoot: DOTFILES_ROOT, ...deps });
  if (result.status === "launching") return { message: "Xavier UI starting in its own window" };
  if (result.status === "missing") return { message: "Xavier UI launcher missing. Check the Xavier checkout or XAVIER_CLI_HOME." };
  if (result.status === "failed") return { message: `xavier-ui-autostart: could not start Xavier UI (${result.message})` };
  return null;
}
