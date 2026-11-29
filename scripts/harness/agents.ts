/**
 * Pure logic for the shared agent catalog (ai/shared/agents/<name>.md): parse one agent file, decide
 * which harnesses install it, render the Codex custom-agent TOML, and plan how the checked-in
 * ai/harnesses/codex/agents/ directory must change. No file I/O; render-codex-agents.ts does that.
 *
 * Harness opt-out: frontmatter `metadata.harnesses` lists the harnesses that install the agent, for
 * example `metadata: { harnesses: [claude] }`. Without it the agent goes to every harness. Claude
 * Code ignores the unknown `metadata` key (it is named only in `claude --debug` logs), and the list
 * must keep `claude` because ~/.claude/agents links the whole folder, so Claude cannot be skipped.
 */
export const HARNESSES = ["claude", "codex"] as const;
export type Harness = (typeof HARNESSES)[number];

export type SharedAgent = {
  name: string;
  description: string;
  instructions: string;
  harnesses: Harness[];
};

/** One change to ai/harnesses/codex/agents/, keyed by file name (`<name>.toml`). */
export type CodexAgentAction =
  | { file: string; kind: "write"; content: string }
  | { file: string; kind: "remove"; reason: string }
  | { file: string; kind: "extra" };

function readHarnesses(metadata: unknown, source: string): Harness[] {
  if (metadata === undefined) return [...HARNESSES];
  if (typeof metadata !== "object" || metadata === null || Array.isArray(metadata)) {
    throw new Error(`${source}: metadata must be a mapping`);
  }
  const list = (metadata as Record<string, unknown>).harnesses;
  if (list === undefined) return [...HARNESSES];
  if (!Array.isArray(list) || !list.length) {
    throw new Error(`${source}: metadata.harnesses must be a non-empty list of ${HARNESSES.join(", ")}`);
  }
  const unknown = list.filter((value) => !(HARNESSES as readonly unknown[]).includes(value));
  if (unknown.length) throw new Error(`${source}: unknown harness in metadata.harnesses: ${unknown.join(", ")}`);
  if (!list.includes("claude")) {
    throw new Error(`${source}: metadata.harnesses must include claude; ~/.claude/agents loads every shared agent`);
  }
  return HARNESSES.filter((harness) => list.includes(harness));
}

/** Parses the text of one shared agent file. `source` names the file in error messages. */
export function parseAgent(text: string, source: string): SharedAgent {
  const match = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text.replace(/\r\n/g, "\n"));
  if (!match) throw new Error(`${source} must start with YAML frontmatter`);
  const fields = (Bun.YAML.parse(match[1]) ?? {}) as Record<string, unknown>;
  const instructions = match[2].trim();
  if (typeof fields.name !== "string" || !/^[a-z0-9][a-z0-9-]*$/.test(fields.name)) {
    throw new Error(`${source} has an invalid name`);
  }
  if (typeof fields.description !== "string" || !fields.description.trim()) {
    throw new Error(`${source} has no description`);
  }
  if (!instructions) throw new Error(`${source} has no instructions`);
  return {
    name: fields.name,
    description: fields.description.trim(),
    instructions,
    harnesses: readHarnesses(fields.metadata, source),
  };
}

export const installsIn = (agent: SharedAgent, harness: Harness) => agent.harnesses.includes(harness);

/** The Codex custom-agent TOML for one agent: only the portable fields reach Codex. */
export function renderCodexAgent(agent: SharedAgent): string {
  const basic = (value: string) => JSON.stringify(value);
  return [
    `name = ${basic(agent.name)}`,
    `description = ${basic(agent.description)}`,
    `developer_instructions = ${basic(agent.instructions)}`,
    "",
  ].join("\n");
}

/**
 * Compares the shared agents with the current generated directory (`current`: file name to content,
 * line endings normalized) and returns the changes that make the directory match the render.
 * A TOML left behind by an agent that excludes Codex is `remove`; any other unknown TOML is `extra`.
 */
export function planCodexAgents(agents: SharedAgent[], current: Map<string, string>): CodexAgentAction[] {
  const expected = new Map<string, string>();
  const excluded = new Set<string>();
  for (const agent of agents) {
    const file = `${agent.name}.toml`;
    if (expected.has(file) || excluded.has(file)) throw new Error(`duplicate agent name: ${agent.name}`);
    if (installsIn(agent, "codex")) expected.set(file, renderCodexAgent(agent));
    else excluded.add(file);
  }
  const actions: CodexAgentAction[] = [];
  for (const [file, content] of expected) {
    if (current.get(file) !== content) actions.push({ file, kind: "write", content });
  }
  for (const file of [...current.keys()].sort()) {
    if (expected.has(file)) continue;
    const reason = "agent excludes codex in metadata.harnesses";
    actions.push(excluded.has(file) ? { file, kind: "remove", reason } : { file, kind: "extra" });
  }
  return actions;
}
