/**
 * The Codex footer as a UI tree (see ~/.codex/skills/.system/create-statusline/references/statusline.d.ts).
 *
 * Pure: a thread snapshot and the facts in, a tree out. Missing snapshot fields and missing facts
 * are left out, so the footer always renders. The root is a row with the usual defaults first and the
 * Oxide and RTK badges at the right.
 */
import { basename } from "node:path";
import { oxideBadge } from "../../claude/statusline/lib/oxide-status.mjs";
import { rtkText } from "../../claude/statusline/lib/segments.mjs";

export const MAX_NODES = 256;
export const MAX_DEPTH = 16;

const FIVE_HOUR_MINUTES = 300;
const WEEK_MINUTES = 10080;

function isNumber(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function remaining(usedPercent) {
  if (!isNumber(usedPercent)) return undefined;
  return Math.round(Math.min(100, Math.max(0, 100 - usedPercent)));
}

function text(color, value) {
  return { type: "text", props: { color }, children: [value] };
}

/** "5h 62%" / "wk 88%" for the Codex rate-limit windows, by their length. */
function windowLabel(minutes) {
  if (minutes === FIVE_HOUR_MINUTES) return "5h";
  if (minutes === WEEK_MINUTES) return "wk";
  return isNumber(minutes) ? `${minutes}m` : undefined;
}

/** The first rate-limit entry, preferring the Codex one. */
function codexLimits(snapshot) {
  const limits = snapshot?.account?.rate_limits;
  if (!Array.isArray(limits) || !limits.length) return undefined;
  return limits.find((entry) => entry?.limit_id === "codex") ?? limits[0];
}

function limitItems(snapshot) {
  const entry = codexLimits(snapshot);
  if (!entry) return [];
  return [entry.primary_limit, entry.secondary_limit].flatMap((window) => {
    const label = windowLabel(window?.window_minutes);
    const left = remaining(window?.used_percent);
    return label && left !== undefined ? [text("status-limit", `${label} ${left}%`)] : [];
  });
}

/**
 * Builds the footer tree. `facts` is { shell, rtk } from the shared Oxide and RTK adapters; `snapshot`
 * is the thread snapshot Codex sends with each read (or undefined).
 */
export function buildTree(snapshot = {}, facts = {}) {
  const thread = snapshot?.thread ?? {};
  const cwd = thread.workspace?.cwd ?? snapshot?.account?.workspace?.cwd;
  const model = thread.model?.display_name;
  const contextLeft = remaining(thread.usage?.context?.used_percentage);
  const oxide = oxideBadge(facts.shell);
  const rtk = rtkText(facts.rtk);

  const left = [];
  if (typeof model === "string" && model) left.push(text("status-model", model));
  if (contextLeft !== undefined) left.push(text("status-usage", `ctx ${contextLeft}%`));
  left.push(...limitItems(snapshot));
  if (typeof cwd === "string" && cwd) left.push(text("status-path", basename(cwd)));

  const badges = [];
  if (oxide) badges.push({ type: "badge", props: { color: oxide.level }, children: [oxide.text] });
  if (rtk) badges.push({ type: "badge", props: { color: "info" }, children: [rtk] });

  const children = [...left];
  if (badges.length) children.push({ type: "spacer" }, ...badges);
  if (!children.length) return undefined;
  return { type: "row", props: { gap: 1, wrap: "wrap" }, children };
}

/** Node count and depth (root at 0) of a tree, for the Codex limits. */
export function measure(node, depth = 0) {
  if (node === null || node === undefined || typeof node === "string") return { nodes: node ? 1 : 0, depth };
  let nodes = 1;
  let deepest = depth;
  for (const child of node.children ?? []) {
    const inner = measure(child, depth + 1);
    nodes += inner.nodes;
    deepest = Math.max(deepest, inner.depth);
  }
  return { nodes, depth: deepest };
}
