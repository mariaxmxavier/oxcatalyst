/**
 * Pure value formatters shared by the main line and the subagent rows.
 *
 * Plain values in, plain values out. Nothing here reads the clock, the environment or the disk.
 */

/** Remaining-percent thresholds: green above OK, yellow above WARN, red at or below WARN. */
export const THRESHOLDS = Object.freeze({ ok: 50, warn: 20 });

export function isNumber(value) {
  return typeof value === "number" && Number.isFinite(value);
}

/** Style name for a remaining percentage. */
export function levelStyle(remaining) {
  if (remaining > THRESHOLDS.ok) return "green";
  if (remaining > THRESHOLDS.warn) return "yellow";
  return "red";
}

/** 100 - used, clamped to 0..100 and rounded; undefined when `used` is not a number. */
export function remainingFromUsed(used) {
  if (!isNumber(used)) return undefined;
  return Math.round(Math.min(100, Math.max(0, 100 - used)));
}

/** Remaining percent from a remaining value, clamped and rounded; undefined when not a number. */
export function clampPercent(value) {
  if (!isNumber(value)) return undefined;
  return Math.round(Math.min(100, Math.max(0, value)));
}

/** "Opus 4.5 (1M context)" -> "Opus 4.5". */
export function modelName(displayName) {
  if (typeof displayName !== "string") return undefined;
  const name = displayName.replace(/\s*\([^()]*context\)\s*$/i, "").trim();
  return name || undefined;
}

/** "claude-sonnet-4-5-20250929" -> "sonnet-4-5"; "claude-opus-5-5[1m]" -> "opus-5-5". */
export function shortModelId(id) {
  if (typeof id !== "string" || !id.trim()) return undefined;
  return id
    .trim()
    .replace(/\[[^\]]*\]$/, "")
    .replace(/^(?:[a-z]+\.)?anthropic\./, "")
    .replace(/^claude-/, "")
    .replace(/-\d{8}(?:-v\d+(?::\d+)?)?$/, "");
}

/** Time until a reset, rounded up to the minute: "45m", "1h12m", "2h", "3d", "1d6h", "now". */
export function formatCountdown(ms) {
  if (!isNumber(ms) || ms <= 0) return "now";
  const minutes = Math.ceil(ms / 60_000);
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return hours > 0 ? `${days}d${hours}h` : `${days}d`;
  if (hours > 0) return mins > 0 ? `${hours}h${mins}m` : `${hours}h`;
  return `${mins}m`;
}

/** Elapsed time, rounded down: "45s", "12m", "1h12m", "1d3h". */
export function formatElapsed(ms) {
  if (!isNumber(ms) || ms < 0) return undefined;
  const seconds = Math.floor(ms / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return minutes % 60 ? `${hours}h${minutes % 60}m` : `${hours}h`;
  const days = Math.floor(hours / 24);
  return hours % 24 ? `${days}d${hours % 24}h` : `${days}d`;
}

export function formatUsd(value) {
  if (!isNumber(value) || value < 0) return undefined;
  return `$${value.toFixed(2)}`;
}

/** Token counts in compact form: 812 -> "812", 241000 -> "241k", 1500000 -> "1.5M". */
export function formatTokens(count) {
  if (!isNumber(count) || count < 0) return undefined;
  if (count < 1000) return String(Math.round(count));
  if (count < 1e6) return `${Math.round(count / 1000)}k`;
  if (count < 1e7) return `${(count / 1e6).toFixed(1).replace(/\.0$/, "")}M`;
  return `${Math.round(count / 1e6)}M`;
}

/** Last path segment of a POSIX or Windows path. */
export function baseName(path) {
  if (typeof path !== "string") return undefined;
  return path.split(/[\\/]+/).filter(Boolean).pop() || undefined;
}

/**
 * Repository path from a remote URL: "git@github.com:org/repo.git" and "https://github.com/org/repo"
 * both give "org/repo". Local paths and file:// URLs give undefined.
 */
export function parseRepoSlug(url) {
  if (typeof url !== "string") return undefined;
  const text = url.trim();
  let path;
  const scp = /^[^@/\s]+@[^:/\s]+:(?!\/)(.+)$/.exec(text);
  if (scp) {
    path = scp[1];
  } else {
    try {
      const parsed = new URL(text);
      if (parsed.protocol === "file:" || !parsed.host) return undefined;
      path = parsed.pathname;
    } catch {
      return undefined;
    }
  }
  const segments = path
    .replace(/\.git\/?$/, "")
    .split("/")
    .filter((segment) => segment && segment !== "_git");
  return segments.length >= 2 ? segments.join("/") : undefined;
}

/** Sum `git diff --numstat` output; binary files ("-\t-\tpath") are skipped. */
export function sumNumstat(text) {
  let added = 0;
  let removed = 0;
  for (const line of String(text ?? "").split(/\r?\n/)) {
    const match = /^(\d+)\t(\d+)\t/.exec(line);
    if (!match) continue;
    added += Number(match[1]);
    removed += Number(match[2]);
  }
  return { added, removed };
}
