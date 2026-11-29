/** Codex command-hook adapter for shared SessionStart logic. */
import { readFileSync } from "node:fs";

async function main() {
  try {
    const event = JSON.parse(readFileSync(0, "utf8"));
    if (event?.hook_event_name !== "SessionStart") return;
    const { check } = await import("../../../shared/hooks/checks/harness-session-start.mjs");
    const result = await check(event);
    if (result?.context) {
      process.stdout.write(`${JSON.stringify({
        hookSpecificOutput: {
          hookEventName: "SessionStart",
          additionalContext: result.context,
        },
      })}\n`);
    }
  } catch (error) {
    process.stderr.write(`dotfiles Codex SessionStart hook: ${error?.message ?? error}\n`);
  }
}

await main();
