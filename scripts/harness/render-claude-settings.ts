/**
 * Render the generated keys of ai/harnesses/claude/settings.json: `hooks` from
 * ai/shared/hooks/inventory.yaml and `permissions` from ai/shared/policies/permissions.yaml.
 * Every other key is kept as written. With --check, exit 1 when the file is out of date.
 */
import { readFileSync, writeFileSync } from "node:fs";
import {
  CLAUDE_SETTINGS,
  formatJson,
  readInventory,
  readJson,
  readPermissions,
  renderClaudeSettings,
} from "./lib.ts";

const check = process.argv.includes("--check");
const expected = formatJson(renderClaudeSettings(readJson(CLAUDE_SETTINGS), readInventory(), readPermissions()));
const current = readFileSync(CLAUDE_SETTINGS, "utf8").replace(/\r\n/g, "\n");

if (current === expected) {
  console.log("claude settings: up to date");
} else if (check) {
  console.error("claude settings: hooks or permissions are stale; run `bun run render:claude-settings`");
  process.exit(1);
} else {
  writeFileSync(CLAUDE_SETTINGS, expected);
  console.log("claude settings: rendered hooks and permissions");
}
