/**
 * Terminal text helpers: styles, visible width and truncation.
 *
 * Text is built as a list of parts ({ text, style }) and only escaped at the end, so width checks
 * and truncation work on plain text and escape codes never get cut in half. A style is a list of
 * names separated by spaces ("cyan bold"). Pure: no I/O.
 */

const CODES = {
  bold: 1,
  dim: 2,
  red: 31,
  green: 32,
  yellow: 33,
  blue: 34,
  magenta: 35,
  cyan: 36,
  white: 37,
  gray: 90,
};

const ANSI = /\x1b\[[0-9;]*m/g;

/** Wrap text in the escape codes for `style`. Unknown names are ignored; `enabled: false` is plain. */
export function paint(text, style, enabled = true) {
  if (!enabled || !style || !text) return text;
  const codes = String(style)
    .split(/\s+/)
    .map((name) => CODES[name])
    .filter(Boolean);
  return codes.length ? `\x1b[${codes.join(";")}m${text}\x1b[0m` : text;
}

export function stripAnsi(text) {
  return String(text).replace(ANSI, "");
}

/** Visible columns of a parts list, counting code points (every glyph used is one column). */
export function partsWidth(parts) {
  return parts.reduce((sum, part) => sum + Array.from(part.text).length, 0);
}

/** Render parts to one string, styled when `enabled`. */
export function renderParts(parts, enabled = true) {
  return parts.map((part) => paint(part.text, part.style, enabled)).join("");
}

/** Cut parts to at most `max` columns, ending with an ellipsis when anything was dropped. */
export function truncateParts(parts, max) {
  if (!(max > 0) || partsWidth(parts) <= max) return parts;
  const out = [];
  let left = max - 1;
  for (const part of parts) {
    if (left <= 0) break;
    const chars = Array.from(part.text);
    out.push({ ...part, text: chars.slice(0, left).join("") });
    left -= Math.min(left, chars.length);
  }
  out.push({ text: "…", style: "gray" });
  return out;
}
