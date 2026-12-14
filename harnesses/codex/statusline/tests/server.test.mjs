/**
 * Codex statusline provider: the advertised entrypoint, the footer tree for a representative
 * snapshot, the limits (256 nodes, depth 16), and the stdio protocol through a spawned server.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createHandler, readDefaultFacts, serve, STATE_META, URI } from "../server.mjs";
import { buildTree, measure, MAX_DEPTH, MAX_NODES } from "../tree.mjs";

const SERVER = fileURLToPath(new URL("../server.mjs", import.meta.url));
const snapshot = JSON.parse(readFileSync(new URL("./fixtures/snapshot.json", import.meta.url), "utf8"));
const FULL_FACTS = { shell: { kind: "oxide", release: "be9d8e64" }, rtk: { saved: 241000, pct: 23.4 } };

/** Every string in a tree, in order. */
function strings(node, out = []) {
  if (typeof node === "string") out.push(node);
  else if (node && typeof node === "object") for (const child of node.children ?? []) strings(child, out);
  return out;
}

/** Every badge in a tree. */
function badges(node, out = []) {
  if (node && typeof node === "object") {
    if (node.type === "badge") out.push(node);
    for (const child of node.children ?? []) badges(child, out);
  }
  return out;
}

async function call(handle, message) {
  return handle(message);
}

describe("entrypoint", () => {
  test("tools/list advertises one statusline tool with the footer entrypoint", async () => {
    const handle = createHandler({ readFacts: async () => FULL_FACTS });
    const response = await call(handle, { jsonrpc: "2.0", id: 2, method: "tools/list" });
    assert.equal(response.result.tools.length, 1);
    const tool = response.result.tools[0];
    assert.equal(tool.name, "statusline");
    assert.deepEqual(tool._meta["openai/ui"].entrypoints, [{ type: "statusline", resourceUri: URI }]);
    assert.equal(URI, "ui://oxcatalyst-statusline/footer");
  });

  test("resources/list names the footer with the JSON mime type", async () => {
    const handle = createHandler({ readFacts: async () => FULL_FACTS });
    const response = await call(handle, { jsonrpc: "2.0", id: 3, method: "resources/list" });
    assert.deepEqual(response.result.resources, [{ uri: URI, name: "Oxcatalyst statusline footer", mimeType: "application/json" }]);
  });
});

describe("footer tree", () => {
  test("a representative snapshot gives the defaults, the oxide and rtk badges, and stays within the limits", async () => {
    const handle = createHandler({ readFacts: async () => FULL_FACTS });
    const response = await call(handle, { jsonrpc: "2.0", id: 4, method: "resources/read", params: { uri: URI, _meta: { [STATE_META]: snapshot } } });
    const contents = response.result.contents;
    assert.equal(contents.length, 1);
    assert.equal(contents[0].uri, URI);
    assert.equal(contents[0].mimeType, "application/json");
    const tree = JSON.parse(contents[0].text);

    const text = strings(tree).join(" | ");
    assert.match(text, /GPT-5\.5/);
    assert.match(text, /ctx 76%/);
    assert.match(text, /5h 62%/);
    assert.match(text, /wk 88%/);
    assert.match(text, /status-work|status-oxcatalyst/);

    const labels = badges(tree).map((badge) => badge.children[0]);
    assert.ok(labels.includes("oxide be9d8e64"), `oxide badge in ${labels}`);
    assert.ok(labels.some((label) => label.startsWith("rtk ⇣241k")), `rtk badge in ${labels}`);
    assert.equal(badges(tree).find((badge) => badge.children[0] === "oxide be9d8e64").props.color, "success");

    const { nodes, depth } = measure(tree);
    assert.ok(nodes <= MAX_NODES, `${nodes} nodes`);
    assert.ok(depth <= MAX_DEPTH, `depth ${depth}`);
  });

  test("a failing or absent fact is omitted, the rest still renders", () => {
    const tree = buildTree(snapshot, { shell: { kind: "stale" } });
    const labels = badges(tree).map((badge) => badge.children[0]);
    assert.deepEqual(labels, ["oxide stale · restart"]);
    assert.equal(badges(tree)[0].props.color, "warning");
    assert.match(strings(tree).join(" "), /GPT-5\.5/);
  });

  test("a missing shell is danger, and no snapshot still gives the facts", () => {
    const tree = buildTree(undefined, { shell: { kind: "missing" }, rtk: { saved: 500, pct: 10 } });
    assert.equal(badges(tree).find((badge) => badge.children[0] === "oxide MISSING").props.color, "danger");
    assert.ok(tree, "a tree, not null");
  });

  test("the handler survives a read whose facts throw", async () => {
    const handle = createHandler({
      readFacts: async () => {
        throw new Error("boom");
      },
    });
    const response = await call(handle, { jsonrpc: "2.0", id: 5, method: "resources/read", params: { uri: URI, _meta: { [STATE_META]: snapshot } } });
    // A failed fact leaves the footer with the snapshot items, never an error reply.
    const tree = JSON.parse(response.result.contents[0].text);
    assert.match(strings(tree).join(" "), /GPT-5\.5/);
  });
});

describe("protocol over stdio", () => {
  test("a spawned server answers initialize, tools/list, resources/list, resources/read and ping, and survives bad input", async () => {
    const child = spawn(process.execPath, [SERVER], { stdio: ["pipe", "pipe", "pipe"], env: { ...process.env, OXIDE_RTK_PATH: "C:\\nope\\rtk.exe" } });
    const replies = [];
    let buffer = "";
    child.stdout.on("data", (chunk) => {
      buffer += chunk;
      let index;
      while ((index = buffer.indexOf("\n")) >= 0) {
        replies.push(JSON.parse(buffer.slice(0, index)));
        buffer = buffer.slice(index + 1);
      }
    });
    const send = (message) => child.stdin.write(`${JSON.stringify(message)}\n`);
    send({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18" } });
    send({ jsonrpc: "2.0", method: "notifications/initialized" });
    send({ jsonrpc: "2.0", id: 2, method: "tools/list" });
    send({ jsonrpc: "2.0", id: 3, method: "resources/list" });
    send({ jsonrpc: "2.0", id: 4, method: "resources/read", params: { uri: URI, _meta: { [STATE_META]: snapshot } } });
    send({ jsonrpc: "2.0", id: 5, method: "resources/read", params: { uri: "ui://other" } });
    send({ jsonrpc: "2.0", id: 6, method: "ping" });
    child.stdin.write("not json\n");
    send({ jsonrpc: "2.0", id: 7, method: "unknown/thing" });
    child.stdin.end();
    await new Promise((resolve) => child.on("close", resolve));

    const byId = (id) => replies.find((reply) => reply.id === id);
    assert.equal(byId(1).result.serverInfo.name, "oxcatalyst-statusline");
    assert.ok(byId(1).result.capabilities.resources);
    assert.deepEqual(byId(2).result.tools[0]._meta["openai/ui"].entrypoints, [{ type: "statusline", resourceUri: URI }]);
    assert.equal(byId(3).result.resources[0].uri, URI);
    const tree = JSON.parse(byId(4).result.contents[0].text);
    assert.ok(tree === null || typeof tree === "object");
    assert.equal(byId(5).error.code, -32002);
    assert.deepEqual(byId(6).result, {});
    assert.ok(replies.some((reply) => reply.error?.code === -32700), "parse error reported");
    assert.equal(byId(7).error.code, -32601);
    assert.equal(child.exitCode, 0);
  });
});

describe("default facts for the footer", () => {
  function homeWithInstall(json) {
    const home = mkdtempSync(join(tmpdir(), "codex-statusline-"));
    if (json !== undefined) {
      mkdirSync(join(home, ".oxide"), { recursive: true });
      writeFileSync(join(home, ".oxide", "install.json"), json);
    }
    return home;
  }

  test("no configured shell path is not stale, even with an Oxide install present", async () => {
    const home = homeWithInstall("{}");
    const facts = await readDefaultFacts({}, home);
    assert.notEqual(facts.shell?.kind, "stale");
    assert.equal(facts.shell?.kind, "missing");
  });

  test("a configured path that is gone is stale when the stable Oxide shell exists", async () => {
    const home = homeWithInstall("{}");
    mkdirSync(join(home, ".oxide", "oxide"), { recursive: true });
    writeFileSync(join(home, ".oxide", "oxide", "bash.exe"), "");
    const facts = await readDefaultFacts({ CLAUDE_CODE_GIT_BASH_PATH: join(home, "gone", "bash.exe") }, home);
    assert.equal(facts.shell?.kind, "stale");
  });
});
