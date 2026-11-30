/**
 * Shared agent catalog: the `metadata.harnesses` opt-out (an agent that leaves out Codex gets no
 * Codex TOML, one without the field goes to every harness), its validation, and that the checked-in
 * ai/harnesses/codex/agents/ directory equals the render of ai/shared/agents/.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseAgent, planCodexAgents, renderCodexAgent } from "../../scripts/harness/agents.ts";
import { CODEX_DIR, ROOT } from "../../scripts/harness/lib.ts";

const SHARED = join(ROOT, "ai/shared/agents");
const GENERATED = join(CODEX_DIR, "agents");

const agentText = (name: string, extra = "") =>
  `---\nname: ${name}\ndescription: Test agent ${name} for the render.\n${extra}---\n\nDo the ${name} job.\n`;
const agent = (name: string, extra = "") => parseAgent(agentText(name, extra), `${name}.md`);
const read = (path: string) => readFileSync(path, "utf8").replace(/\r\n/g, "\n");

describe("metadata.harnesses", () => {
  test("an agent without the field goes to every harness and is rendered for Codex", () => {
    const plain = agent("plain");
    expect(plain.harnesses).toEqual(["claude", "codex"]);
    expect(planCodexAgents([plain], new Map())).toEqual([
      { file: "plain.toml", kind: "write", content: renderCodexAgent(plain) },
    ]);
  });

  test("an agent that leaves out Codex is not rendered", () => {
    const claudeOnly = agent("claude-only", "metadata:\n  harnesses: [claude]\n");
    expect(claudeOnly.harnesses).toEqual(["claude"]);
    expect(planCodexAgents([claudeOnly], new Map())).toEqual([]);
  });

  test("a TOML left behind by an excluded agent is stale; an unknown TOML is extra", () => {
    const claudeOnly = agent("claude-only", "metadata:\n  harnesses: [claude]\n");
    const current = new Map([["claude-only.toml", "old"], ["stray.toml", "old"]]);
    expect(planCodexAgents([claudeOnly], current).map(({ file, kind }) => ({ file, kind }))).toEqual([
      { file: "claude-only.toml", kind: "remove" },
      { file: "stray.toml", kind: "extra" },
    ]);
  });

  test("an up-to-date TOML needs no change", () => {
    const plain = agent("plain");
    expect(planCodexAgents([plain], new Map([["plain.toml", renderCodexAgent(plain)]]))).toEqual([]);
  });

  test("rejects unknown harnesses, an empty list, and a list without claude", () => {
    expect(() => agent("x", "metadata:\n  harnesses: [gemini]\n")).toThrow(/unknown harness/);
    expect(() => agent("x", "metadata:\n  harnesses: []\n")).toThrow(/non-empty/);
    expect(() => agent("x", "metadata:\n  harnesses: [codex]\n")).toThrow(/must include claude/);
    expect(() => agent("x", "metadata: claude\n")).toThrow(/mapping/);
  });

  test("rejects duplicate names, including an excluded agent", () => {
    const excluded = agent("dup", "metadata:\n  harnesses: [claude]\n");
    expect(() => planCodexAgents([agent("dup"), excluded], new Map())).toThrow(/duplicate/);
  });
});

describe("checked-in Codex agents", () => {
  test("ai/harnesses/codex/agents/ matches the render of ai/shared/agents/", () => {
    const agents = readdirSync(SHARED)
      .filter((file) => file.endsWith(".md"))
      .map((file) => parseAgent(read(join(SHARED, file)), file));
    const current = new Map(
      readdirSync(GENERATED)
        .filter((file) => file.endsWith(".toml"))
        .map((file) => [file, read(join(GENERATED, file))] as const),
    );
    expect(planCodexAgents(agents, current)).toEqual([]);
  });

  test("repo-reviewer stays out of Codex", () => {
    expect(parseAgent(read(join(SHARED, "repo-reviewer.md")), "repo-reviewer.md").harnesses).toEqual(["claude"]);
  });

  test("every shared agent that installs in Codex has its TOML; only the Claude-only opt-out lacks one", () => {
    const agents = readdirSync(SHARED)
      .filter((file) => file.endsWith(".md"))
      .map((file) => parseAgent(read(join(SHARED, file)), file));
    const missing = agents
      .filter((agent) => agent.harnesses.includes("codex"))
      .filter((agent) => !existsSync(join(GENERATED, `${agent.name}.toml`)))
      .map((agent) => agent.name);
    expect(missing).toEqual([]);
    expect(agents.filter((agent) => !agent.harnesses.includes("codex")).map((agent) => agent.name)).toEqual([
      "repo-reviewer",
    ]);
  });

  test("Codex TOML names are unique and each file is named after its agent", () => {
    const files = readdirSync(GENERATED).filter((file) => file.endsWith(".toml")).sort();
    const names = files.map((file) => (Bun.TOML.parse(read(join(GENERATED, file))) as { name: string }).name);
    expect(new Set(names).size).toBe(names.length);
    expect(names.map((name) => `${name}.toml`)).toEqual(files);
  });
});
