/**
 * Stand-in for the Xavier-bundled Ruflo CLI in the hook conformance tests (XAVIER_RUFLO_CLI).
 *
 * Usage: node cli.mjs hooks <subcommand>, with the hook event JSON on stdin. An event containing
 * the text "ruflo-block" exits 2 with a reason on stderr; one containing "ruflo-context" prints
 * additionalContext on stdout; anything else exits 0 silently.
 */
import { readFileSync } from "node:fs";

const subcommand = process.argv[3];
const text = readFileSync(0, "utf8");
if (text.includes("ruflo-block")) {
  process.stderr.write(`Ruflo ${subcommand} blocked the event (ruflo-block marker).\n`);
  process.exit(2);
}
if (text.includes("ruflo-context")) {
  const event = JSON.parse(text);
  const output = { hookSpecificOutput: { hookEventName: event.hook_event_name, additionalContext: `Ruflo ${subcommand} context (ruflo-context marker).` } };
  process.stdout.write(`${JSON.stringify(output)}\n`);
}
process.exit(0);
