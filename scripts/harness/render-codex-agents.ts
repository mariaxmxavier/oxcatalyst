/**
 * Renders ai/harnesses/codex/agents/<name>.toml from the shared agents in ai/shared/agents/*.md.
 * Agents whose frontmatter `metadata.harnesses` leaves out `codex` get no TOML, and a TOML left
 * behind for one is removed. `--check` writes nothing and exits 1 when the directory is stale.
 * The decisions live in agents.ts; this file only reads and writes the two directories.
 */
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { planCodexAgents, parseAgent } from "./agents.ts";
import { ROOT } from "./lib.ts";

const shared = join(ROOT, "ai/shared/agents");
const generated = join(ROOT, "ai/harnesses/codex/agents");
const check = process.argv.includes("--check");
const read = (path: string) => readFileSync(path, "utf8").replace(/\r\n/g, "\n");
const show = (file: string) => `ai/harnesses/codex/agents/${file}`;

const agents = [...new Bun.Glob("*.md").scanSync({ cwd: shared, onlyFiles: true })]
  .sort()
  .map((file) => parseAgent(read(join(shared, file)), join(shared, file)));
if (!agents.length) throw new Error(`no shared agents found in ${shared}`);

if (!check) mkdirSync(generated, { recursive: true });
const current = new Map<string, string>();
if (existsSync(generated)) {
  for (const file of new Bun.Glob("*.toml").scanSync({ cwd: generated, onlyFiles: true })) {
    current.set(file, read(join(generated, file)));
  }
}

const actions = planCodexAgents(agents, current);
for (const action of actions) {
  const path = join(generated, action.file);
  if (check) {
    if (action.kind === "write") console.error(`stale: ${show(action.file)}`);
    else if (action.kind === "remove") console.error(`stale extra: ${show(action.file)} (${action.reason})`);
    else console.error(`stale extra: ${show(action.file)} (no shared agent)`);
  } else if (action.kind === "write") {
    writeFileSync(path, action.content);
    console.log(`rendered ${show(action.file)}`);
  } else if (action.kind === "remove") {
    rmSync(path);
    console.log(`removed ${show(action.file)} (${action.reason})`);
  } else {
    throw new Error(`remove obsolete generated agent manually: ${path}`);
  }
}
if (check && actions.length) process.exit(1);
if (check) console.log("Codex agent TOML matches shared definitions");
