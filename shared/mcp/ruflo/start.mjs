#!/usr/bin/env node
// start.mjs: launches the Ruflo MCP server over stdio for Claude Code and Codex.
// Only the constant npm fallback runs through a shell. Exits with the child's exit code.
import { spawn } from "node:child_process";
import { realpathSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const RUFLO_VERSION = "3.80.12";

/** Builds the command that starts the Ruflo MCP server. */
export function rufloCommand(platform = process.platform) {
  // Pass a constant command to the Windows shell, with no interpolated user input.
  if (platform === "win32") {
    return { command: `npx -y ruflo@${RUFLO_VERSION} mcp start`, args: [], shell: true };
  }
  return {
    command: "npx",
    args: ["-y", `ruflo@${RUFLO_VERSION}`, "mcp", "start"],
    shell: false,
  };
}

/** Starts the server and mirrors its exit code. */
export function main() {
  const { command, args, shell } = rufloCommand();
  const child = spawn(command, args, { stdio: "inherit", shell });
  child.on("error", (error) => {
    process.stderr.write(`ruflo MCP: could not start ${command}: ${error.message}\n`);
    process.exit(1);
  });
  child.on("exit", (code, signal) => process.exit(signal ? 1 : (code ?? 1)));
}

// `node start.mjs` (Claude) runs main; Codex imports the module and calls main() itself.
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) main();
