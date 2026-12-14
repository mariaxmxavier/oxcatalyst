/**
 * Oxide and RTK labels for places that show one line of facts: the `--facts` mode and the Codex footer.
 * Pure: facts in, labels out.
 */
import { paint } from "./ansi.mjs";
import { rtkText } from "./segments.mjs";

const LEVEL_STYLE = { success: "green", warning: "yellow", danger: "red", info: "cyan" };

/** { text, level } for the shell fact; undefined for a non-Oxide shell or no fact. */
export function oxideBadge(shell) {
  if (shell?.kind === "oxide") {
    return { text: shell.release ? `oxide ${shell.release}` : "oxide", level: "success" };
  }
  if (shell?.kind === "stale") return { text: "oxide stale · restart", level: "warning" };
  if (shell?.kind === "missing") return { text: "oxide MISSING", level: "danger" };
  return undefined;
}

/**
 * "oxide be9d8e64 │ rtk ⇣241k 23%". Missing facts are left out; with no Oxide fact the oxide part
 * says "oxide unknown". Colors follow the badge level unless `color` is false.
 */
export function factsLine(facts = {}, { color = true } = {}) {
  const oxide = oxideBadge(facts.shell) ?? { text: "oxide unknown", level: "info" };
  const parts = [paint(oxide.text, LEVEL_STYLE[oxide.level], color)];
  const rtk = rtkText(facts.rtk);
  if (rtk) parts.push(paint(rtk, "green", color));
  return parts.join(" │ ");
}
