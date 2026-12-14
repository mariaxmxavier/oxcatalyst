/**
 * RTK adapter: token savings from `rtk gain -f json`, cached for 10 seconds in a temp file.
 *
 * The executable is OXIDE_RTK_PATH when set, otherwise `rtk` on PATH. Both a success and a
 * failure are cached, so a missing or slow RTK costs one run per 10 seconds, not one per refresh.
 * Never throws: a missing fact is undefined.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileText } from "./exec.mjs";
import { isNumber } from "./format.mjs";

export const RTK_CACHE_TTL_MS = 10_000;
export const RTK_TIMEOUT_MS = 800;
const CACHE_NAME = "claude-statusline-rtk.json";

/** { summary: { total_saved, avg_savings_pct } } -> { saved, pct }; undefined when either is not a number. */
export function parseGain(text) {
  let summary;
  try {
    summary = JSON.parse(String(text)).summary;
  } catch {
    return undefined;
  }
  if (!summary || !isNumber(summary.total_saved) || !isNumber(summary.avg_savings_pct)) return undefined;
  return { saved: summary.total_saved, pct: summary.avg_savings_pct };
}

function readCache(file) {
  try {
    const value = JSON.parse(readFileSync(file, "utf8"));
    return isNumber(value?.at) ? value : undefined;
  } catch {
    return undefined;
  }
}

function writeCache(file, entry) {
  try {
    writeFileSync(file, JSON.stringify(entry));
  } catch {
    // A read-only temp dir only costs a refresh-time RTK run.
  }
}

/**
 * Resolves to { saved, pct } or undefined. Options: env (for OXIDE_RTK_PATH), timeoutMs, exec,
 * cacheFile (default: a file in os.tmpdir()), now (epoch ms).
 */
export async function readRtkFacts({
  env = process.env,
  timeoutMs = RTK_TIMEOUT_MS,
  exec = execFileText,
  cacheFile = join(tmpdir(), CACHE_NAME),
  now = Date.now(),
} = {}) {
  const executable = env.OXIDE_RTK_PATH || "rtk";
  const cached = readCache(cacheFile);
  // An entry written for another executable is never served: it describes a different RTK.
  if (cached && cached.exe === executable && now - cached.at >= 0 && now - cached.at < RTK_CACHE_TTL_MS) {
    return cached.rtk ?? undefined;
  }

  let rtk;
  try {
    const out = await exec(executable, ["gain", "-f", "json"], { timeout: Math.min(timeoutMs, RTK_TIMEOUT_MS), env });
    rtk = parseGain(out);
  } catch {
    rtk = undefined;
  }
  writeCache(cacheFile, { at: now, exe: executable, rtk: rtk ?? null });
  return rtk;
}

