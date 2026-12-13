/**
 * Renderer for the Claude Code status line. Pure: no I/O, the clock and the terminal width come in
 * through options.
 *
 * Public interface (the whole surface):
 *   renderStatusLine(input, facts, { now, columns, color }) -> string
 *   renderSubagentRows(input, { now, columns, color })      -> string (one JSON object per line)
 *   fallbackLine(input)                                     -> string, plain text
 *
 * Segments, priorities, width fitting and ANSI styling live in lib/ and are not part of the surface.
 */
import { renderParts } from "./lib/ansi.mjs";
import { baseName, isNumber, modelName } from "./lib/format.mjs";
import { buildMainSegments, fitSegments, joinSegments } from "./lib/segments.mjs";
import { renderSubagentRows as renderRows } from "./lib/subagent.mjs";

/** Claude Code adds spacing on both sides; the line stays this many columns under COLUMNS. */
const EDGE = 4;

export function renderStatusLine(input, facts = {}, { now = Date.now(), columns, color = true } = {}) {
  const segments = buildMainSegments(input ?? {}, facts ?? {}, now);
  const maxWidth = isNumber(columns) && columns > 0 ? columns - EDGE : undefined;
  return renderParts(joinSegments(fitSegments(segments, maxWidth)), color);
}

export function renderSubagentRows(input, { now = Date.now(), columns, color = true } = {}) {
  return renderRows(input ?? {}, { now, columns, color });
}

/** Plain last-resort line used when rendering fails or runs too long: model, then directory. */
export function fallbackLine(input) {
  const line = [modelName(input?.model?.display_name), baseName(input?.workspace?.current_dir ?? input?.cwd)]
    .filter(Boolean)
    .join(" │ ");
  return line || "Claude";
}
