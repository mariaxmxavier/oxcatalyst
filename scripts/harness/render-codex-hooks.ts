/**
 * Render ai/harnesses/codex/hooks.json from the `codex` matchers in ai/shared/hooks/inventory.yaml.
 * With --check, exit 1 when the file is out of date.
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { CODEX_HOOKS, formatJson, readInventory, renderCodexHooks } from "./lib.ts";

const check = process.argv.includes("--check");
const expected = formatJson(renderCodexHooks(readInventory()));
const current = existsSync(CODEX_HOOKS) ? readFileSync(CODEX_HOOKS, "utf8").replace(/\r\n/g, "\n") : "";

if (current === expected) {
  console.log("codex hooks: up to date");
} else if (check) {
  console.error("codex hooks: hooks.json is stale; run `bun run render:codex-hooks`");
  process.exit(1);
} else {
  writeFileSync(CODEX_HOOKS, expected);
  console.log("codex hooks: rendered hooks.json");
}
