import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "./lib.ts";

const shared = join(ROOT, "ai/shared/agents");
const generated = join(ROOT, "ai/harnesses/codex/agents");
const check = process.argv.includes("--check");
mkdirSync(generated, { recursive: true });

function parseAgent(path: string) {
  const text = readFileSync(path, "utf8").replace(/\r\n/g, "\n");
  const match = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text);
  if (!match) throw new Error(`${path} must start with YAML frontmatter`);
  const fields = Bun.YAML.parse(match[1]) as Record<string, unknown>;
  const instructions = match[2].trim();
  if (typeof fields.name !== "string" || !/^[a-z0-9][a-z0-9-]*$/.test(fields.name)) {
    throw new Error(`${path} has an invalid name`);
  }
  if (typeof fields.description !== "string" || !fields.description.trim()) {
    throw new Error(`${path} has no description`);
  }
  if (!instructions) throw new Error(`${path} has no instructions`);
  return { name: fields.name, description: fields.description.trim(), instructions };
}

function basic(value: string) {
  return JSON.stringify(value);
}

const expected = new Map<string, string>();
for (const file of new Bun.Glob("*.md").scanSync({ cwd: shared, onlyFiles: true })) {
  const agent = parseAgent(join(shared, file));
  const target = join(generated, `${agent.name}.toml`);
  const content = [
    `name = ${basic(agent.name)}`,
    `description = ${basic(agent.description)}`,
    `developer_instructions = ${basic(agent.instructions)}`,
    "",
  ].join("\n");
  if (expected.has(target)) throw new Error(`duplicate Codex agent name: ${agent.name}`);
  expected.set(target, content);
}

if (!expected.size) throw new Error(`no shared agents found in ${shared}`);
let stale = false;
for (const [path, content] of expected) {
  const current = existsSync(path) ? readFileSync(path, "utf8").replace(/\r\n/g, "\n") : "";
  if (current === content) continue;
  if (check) {
    console.error(`stale: ${path.slice(ROOT.length + 1)}`);
    stale = true;
  } else {
    writeFileSync(path, content);
    console.log(`rendered ${path.slice(ROOT.length + 1)}`);
  }
}

for (const file of new Bun.Glob("*.toml").scanSync({ cwd: generated, onlyFiles: true })) {
  const path = join(generated, file);
  if (expected.has(path)) continue;
  if (check) {
    console.error(`stale extra: ${path.slice(ROOT.length + 1)}`);
    stale = true;
  } else {
    throw new Error(`remove obsolete generated agent manually: ${path}`);
  }
}
if (stale) process.exit(1);
if (check) console.log("Codex agent TOML matches shared definitions");
