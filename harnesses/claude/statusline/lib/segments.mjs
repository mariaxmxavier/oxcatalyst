/**
 * Main line segments: which facts become which colored pieces, and how the line is fitted.
 *
 * Private to render.mjs. Each segment has a priority; when the line is too wide the lowest
 * priority segments are dropped first. Missing data means the segment is omitted.
 */
import { partsWidth } from "./ansi.mjs";
import {
  baseName,
  clampPercent,
  formatCountdown,
  formatElapsed,
  formatTokens,
  formatUsd,
  isNumber,
  levelStyle,
  modelName,
  parseRepoSlug,
  remainingFromUsed,
} from "./format.mjs";

const SEPARATOR = { text: " │ ", style: "gray" };
const WINDOW_SEPARATOR = { text: " · ", style: "gray" };
const BAR_CELLS = 10;

/** Rate-limit windows shown in the usage segment, in order. */
const WINDOWS = [
  ["five_hour", "5h"],
  ["seven_day", "7d"],
];

/** A segment from its parts; omitted (undefined) when there is no data, so no stray glyph shows. */
function segment(id, priority, parts) {
  if (!Array.isArray(parts)) return undefined;
  const kept = parts.filter((part) => part && part.text);
  const hasData = kept.some((part) => !part.glyph);
  return hasData ? { id, priority, parts: kept } : undefined;
}

/** Glyph part followed by the data parts, but only when there is data to show. */
function withGlyph(glyph, style, data) {
  return data.length && data.some((part) => part.text) ? [{ text: glyph, style, glyph: true }, ...data] : undefined;
}

export function contextRemaining(input) {
  const window = input.context_window ?? {};
  const fromUsed = remainingFromUsed(window.used_percentage);
  return fromUsed !== undefined ? fromUsed : clampPercent(window.remaining_percentage);
}

/** "▰▰▰▰▰▰▰▱▱▱" for a remaining percentage, as two parts colored by level. */
export function barParts(remaining, style) {
  const filled = Math.round((remaining / 100) * BAR_CELLS);
  return [
    { text: "▰".repeat(filled), style },
    { text: "▱".repeat(BAR_CELLS - filled), style: "gray" },
  ];
}

/** "5h 62% ↺1h12m · 7d 88% ↺3d" (remaining percentages); empty when no window is present. */
export function usageParts(rateLimits, now) {
  const parts = [];
  for (const [key, label] of WINDOWS) {
    const window = rateLimits?.[key];
    const remaining = remainingFromUsed(window?.used_percentage);
    if (remaining === undefined) continue;
    if (parts.length) parts.push(WINDOW_SEPARATOR);
    parts.push({ text: `${label} ${remaining}%`, style: levelStyle(remaining) });
    if (isNumber(window.resets_at)) {
      parts.push({ text: ` ↺${formatCountdown(window.resets_at * 1000 - now)}`, style: "gray" });
    }
  }
  return parts;
}

function repoSlug(input, facts) {
  const repo = input.workspace?.repo;
  if (repo && typeof repo.owner === "string" && typeof repo.name === "string" && repo.owner && repo.name) {
    return `${repo.owner}/${repo.name}`;
  }
  return parseRepoSlug(facts.git?.remoteUrl);
}

function branchParts(git) {
  if (!git?.branch) return [];
  const parts = [{ text: `⎇ ${git.branch}`, style: "magenta" }];
  const diff = git.diff;
  if (diff && (diff.added > 0 || diff.removed > 0)) {
    parts.push({ text: ` +${diff.added}`, style: "green" }, { text: ` -${diff.removed}`, style: "red" });
  }
  return parts;
}

function contextSegment(input) {
  const remaining = contextRemaining(input);
  if (remaining === undefined) return undefined;
  const style = levelStyle(remaining);
  return segment("context", 10, [
    { text: `▣ ctx ${remaining}% `, style },
    ...barParts(remaining, style),
  ]);
}

/** "241.4k" below a million (one decimal, so small changes show), else the shared token format. */
function preciseTokens(count) {
  if (isNumber(count) && count >= 1000 && count < 1e6) return `${(count / 1000).toFixed(1).replace(/\.0$/, "")}k`;
  return formatTokens(count);
}

/** "rtk ⇣241k 23%" from { saved, pct }; undefined when either is missing. */
export function rtkText(rtk) {
  const saved = preciseTokens(rtk?.saved);
  if (!saved || !isNumber(rtk.pct)) return undefined;
  return `rtk ⇣${saved} ${Math.round(rtk.pct)}%`;
}

function rtkSegment(rtk) {
  const text = rtkText(rtk);
  return text ? segment("rtk", 3, [{ text, style: "green" }]) : undefined;
}

/** "sh oxide 90e8382e" when Claude runs Oxide bash, "sh other" for any other bash. */
function shellSegment(shell) {
  if (shell?.kind === "oxide") {
    const release = typeof shell.release === "string" ? shell.release.replace(/^oxide-/, "").slice(0, 8) : "";
    return segment("shell", 4, [{ text: `sh oxide${release ? ` ${release}` : ""}`, style: "green" }]);
  }
  if (shell?.kind === "stale") return segment("shell", 4, [{ text: "sh oxide stale · restart", style: "yellow" }]);
  if (shell?.kind === "missing") return segment("shell", 4, [{ text: "sh MISSING", style: "red" }]);
  if (shell?.kind === "stale") return segment("shell", 4, [{ text: "sh stale · restart", style: "yellow" }]);
  if (shell?.kind === "other") return segment("shell", 4, [{ text: "sh other", style: "yellow" }]);
  return undefined;
}

/** "bash 12 / ps 3"; red once PowerShell calls outnumber Bash calls, which is what the agent drifting off Oxide bash looks like. */
function toolsSegment(tools) {
  if (!tools || !isNumber(tools.bash) || !isNumber(tools.powershell)) return undefined;
  const style = tools.powershell > tools.bash ? "red" : "gray";
  return segment("tools", 4, [{ text: `bash ${tools.bash} / ps ${tools.powershell}`, style }]);
}

/** Segments in display order. Higher priority survives longer when the line is too wide. */
export function buildMainSegments(input, facts = {}, now = 0) {
  const git = facts.git;
  const dir = baseName(input.workspace?.current_dir ?? input.cwd);
  const usage = usageParts(input.rate_limits, now);
  const cost = input.cost ?? {};
  const sessionId = typeof input.session_id === "string" ? input.session_id : undefined;

  const model = modelName(input.model?.display_name);
  const slug = repoSlug(input, facts);
  const elapsed = formatElapsed(cost.total_duration_ms);

  return [
    segment("model", 9, withGlyph("◆ ", "cyan", [{ text: model, style: "cyan bold" }])),
    segment("dir", 6, withGlyph("▸ ", "bold", [{ text: dir, style: "bold" }])),
    segment("repo", 5, withGlyph("⌂ ", "blue", [{ text: slug, style: "blue" }])),
    segment("branch", 8, branchParts(git)),
    contextSegment(input),
    segment("usage", 8.5, withGlyph("◔ ", "gray", usage)),
    segment("cost", 3, [{ text: formatUsd(cost.total_cost_usd), style: "yellow" }]),
    segment("duration", 2, withGlyph("⏱ ", "gray", [{ text: elapsed, style: "gray" }])),
    shellSegment(facts.shell),
    toolsSegment(facts.tools),
    rtkSegment(facts.rtk),
    segment("session", 1, [{ text: sessionId, style: "gray" }]),
  ].filter(Boolean);
}

export function joinSegments(segments) {
  return segments.flatMap((seg, index) => (index ? [SEPARATOR, ...seg.parts] : seg.parts));
}

/** Drop the lowest-priority segments until the joined line fits `maxWidth`; keeps at least one. */
export function fitSegments(segments, maxWidth) {
  if (!(maxWidth > 0)) return segments;
  let kept = [...segments];
  while (kept.length > 1 && partsWidth(joinSegments(kept)) > maxWidth) {
    const lowest = kept.reduce((min, seg) => (seg.priority < min.priority ? seg : min));
    kept = kept.filter((seg) => seg !== lowest);
  }
  return kept;
}

