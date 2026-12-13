/**
 * Stdin adapter: reads the JSON object Claude Code pipes in.
 *
 * readInput() returns undefined, without blocking, when stdin is a terminal (run by hand), and
 * undefined when the input is empty, unreadable or not a JSON object. parseInput() is the pure
 * half, used by tests and by readInput().
 */
import { readFileSync } from "node:fs";

export function readInput() {
  if (process.stdin.isTTY) return undefined;
  let raw;
  try {
    raw = readFileSync(0, "utf8");
  } catch {
    return undefined;
  }
  return parseInput(raw);
}

/** Strips a UTF-8 BOM, parses, and keeps only a plain object (not null, not an array). */
export function parseInput(raw) {
  try {
    const value = JSON.parse(String(raw ?? "").replace(/^﻿/, ""));
    return value && typeof value === "object" && !Array.isArray(value) ? value : undefined;
  } catch {
    return undefined;
  }
}
