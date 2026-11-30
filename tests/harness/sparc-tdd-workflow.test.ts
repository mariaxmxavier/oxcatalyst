/** Run the sparc-tdd Claude workflow with scripted agents and check where each run stops. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const WORKFLOW = join(import.meta.dir, "../../ai/harnesses/claude/workflows/sparc-tdd.js");

type Response = unknown;

/**
 * Runs the workflow body with stubbed runtime globals. `respond` picks each agent's structured
 * result from its label; the labels record which agents ran, in order.
 */
async function runSparcTdd(behaviors: string[], respond: (label: string) => Response) {
  const source = readFileSync(WORKFLOW, "utf8").replace(/^export const meta/m, "const meta");
  const body = new Function("args", "agent", "phase", "log", `return (async () => {\n${source}\n})();`);
  const labels: string[] = [];
  const agent = async (_prompt: string, options: { label: string }) => {
    labels.push(options.label);
    return respond(options.label);
  };
  const result = await body({ behaviors }, agent, () => {}, () => {});
  return { result: result as Array<Record<string, any>>, labels };
}

/** Agents that all succeed, except the refactor of the behavior named in `refactorFails`. */
const passing = (refactorResult: Response) => (label: string) => {
  if (label.startsWith("red:")) return { testFile: "behavior.test.ts", failing: true };
  if (label.startsWith("green:")) return { passing: true };
  return refactorResult;
};

describe("sparc-tdd workflow stop points", () => {
  test("a red step that does not fail stops the run before green", async () => {
    const { result, labels } = await runSparcTdd(["a", "b"], () => ({ testFile: "t.ts", failing: false }));
    expect(result).toHaveLength(1);
    expect(result[0].stopped).toBe("red");
    expect(labels).toEqual(["red: a"]);
  });

  test("a green step that still fails stops the run before refactor", async () => {
    const { result, labels } = await runSparcTdd(["a", "b"], (label) =>
      label.startsWith("red:") ? { testFile: "t.ts", failing: true } : { passing: false },
    );
    expect(result[0].stopped).toBe("green");
    expect(labels).toEqual(["red: a", "green: a"]);
  });

  test("a refactor that leaves the suite red stops the run before the next behavior", async () => {
    const { result, labels } = await runSparcTdd(["a", "b"], passing({ passing: false }));
    expect(result).toHaveLength(1);
    expect(result[0].stopped).toBe("refactor");
    expect(labels).toEqual(["red: a", "green: a", "refactor: a"]);
  });

  test("a refactor with no structured result stops the run", async () => {
    const { result, labels } = await runSparcTdd(["a", "b"], passing(null));
    expect(result[0].stopped).toBe("refactor");
    expect(labels).not.toContain("red: b");
  });

  test("a refactor that keeps the suite green lets the next behavior run and completes every cycle", async () => {
    const { result, labels } = await runSparcTdd(["a", "b"], passing({ passing: true }));
    expect(result).toHaveLength(2);
    expect(result.every((cycle) => cycle.stopped === undefined)).toBe(true);
    expect(labels).toEqual(["red: a", "green: a", "refactor: a", "red: b", "green: b", "refactor: b"]);
  });
});
