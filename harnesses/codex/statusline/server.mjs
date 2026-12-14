#!/usr/bin/env node
/**
 * Codex status line provider: a dependency-free stdio MCP server (newline-delimited JSON-RPC).
 *
 * Codex lists tools, sees the entrypoint in `_meta["openai/ui"]`, then reads the footer resource. Each
 * read gets the thread snapshot in `params._meta["com.openai/codex-statusline-state"]` and answers
 * with a JSON UI tree built by tree.mjs. Facts that fail are omitted; the server never exits on an error.
 *
 * Register with: codex mcp add oxcatalyst-statusline -- node <path>/server.mjs
 * (the installer writes [mcp_servers.oxcatalyst-statusline] for you).
 */
import { homedir } from "node:os";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { readRtkFacts } from "../../claude/statusline/lib/rtk.mjs";
import { readInstallRelease, readShellFacts } from "../../claude/statusline/lib/shell.mjs";
import { buildTree } from "./tree.mjs";

export const URI = "ui://oxcatalyst-statusline/footer";
export const SERVER = { name: "oxcatalyst-statusline", version: "1.0.0" };
export const STATE_META = "com.openai/codex-statusline-state";
const RTK_TIMEOUT_MS = 800;

export const TOOL = {
  name: "statusline",
  title: "Oxcatalyst statusline",
  description: "Model, context, limits, Oxide shell and RTK savings in the Codex footer.",
  inputSchema: { type: "object", properties: {} },
  _meta: { "openai/ui": { entrypoints: [{ type: "statusline", resourceUri: URI }] } },
};

/** The default facts: the Oxide shell (OXIDE_CODEX_SHELL from the PATH shim, else the Claude variable) and RTK. */
export async function readDefaultFacts(env = process.env, home = homedir()) {
  const facts = {};
  try {
    const shellPath = env.OXIDE_CODEX_SHELL || env.CLAUDE_CODE_GIT_BASH_PATH;
    // Stale means a configured path that is gone while an install exists; with no configured path nothing is stale.
    facts.shell = shellPath
      ? readShellFacts({ CLAUDE_CODE_GIT_BASH_PATH: shellPath }, undefined, { home })
      : { kind: "missing" };
    if (facts.shell?.kind === "oxide" && !facts.shell.release) {
      const release = readInstallRelease(home);
      if (release) facts.shell = { ...facts.shell, release };
    }
  } catch {
    // Omitted.
  }
  try {
    facts.rtk = await readRtkFacts({ env, timeoutMs: RTK_TIMEOUT_MS });
  } catch {
    // Omitted.
  }
  return facts;
}

function rpcError(id, code, message) {
  return { jsonrpc: "2.0", id, error: { code, message } };
}

/**
 * Answers one JSON-RPC message. Returns the response, or undefined for a notification.
 * Options: readFacts (returns { shell, rtk }) and env are injected by tests.
 */
export function createHandler({ readFacts = () => readDefaultFacts(process.env) } = {}) {
  return async function handle(message) {
    const { id, method, params } = message;
    const isNotification = id === undefined;
    const reply = (result) => (isNotification ? undefined : { jsonrpc: "2.0", id, result });

    switch (method) {
      case "initialize":
        return reply({
          protocolVersion: typeof params?.protocolVersion === "string" ? params.protocolVersion : "2025-06-18",
          capabilities: { tools: { listChanged: false }, resources: { listChanged: false } },
          serverInfo: SERVER,
        });
      case "notifications/initialized":
      case "notifications/cancelled":
        return undefined;
      case "ping":
        return reply({});
      case "tools/list":
        return reply({ tools: [TOOL] });
      case "tools/call":
        return reply({ content: [{ type: "text", text: "The statusline is rendered through resources/read." }], isError: false });
      case "resources/list":
        return reply({ resources: [{ uri: URI, name: "Oxcatalyst statusline footer", mimeType: "application/json" }] });
      case "resources/templates/list":
        return reply({ resourceTemplates: [] });
      case "resources/read": {
        if (params?.uri !== URI) return isNotification ? undefined : rpcError(id, -32002, `resource not found: ${params?.uri}`);
        const snapshot = params?._meta?.[STATE_META];
        let facts = {};
        try {
          facts = (await readFacts()) ?? {};
        } catch {
          facts = {};
        }
        let tree;
        try {
          tree = buildTree(snapshot, facts) ?? null;
        } catch {
          tree = null;
        }
        return reply({ contents: [{ uri: URI, mimeType: "application/json", text: JSON.stringify(tree) }] });
      }
      default:
        return isNotification ? undefined : rpcError(id, -32601, `method not found: ${method}`);
    }
  };
}

/** Serves newline-delimited JSON-RPC from `input` to `output` until the input ends. */
export function serve(input, output, handle) {
  const lines = createInterface({ input, crlfDelay: Infinity });
  let queue = Promise.resolve();
  lines.on("line", (line) => {
    queue = queue.then(() => respond(line, output, handle)).catch(() => {});
  });
  return new Promise((resolve) => lines.on("close", () => queue.then(resolve)));
}

async function respond(line, output, handle) {
  if (!line.trim()) return;
  let message;
  try {
    message = JSON.parse(line);
  } catch {
    output.write(`${JSON.stringify(rpcError(null, -32700, "parse error"))}\n`);
    return;
  }
  const response = await handle(message).catch((error) => rpcError(message.id ?? null, -32603, String(error?.message ?? error)));
  if (response) output.write(`${JSON.stringify(response)}\n`);
}

const isMain = process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1];
if (isMain) {
  serve(process.stdin, process.stdout, createHandler());
}

