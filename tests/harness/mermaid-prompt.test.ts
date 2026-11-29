import { describe, expect, test } from "bun:test";
import { check, PASS } from "../../ai/shared/hooks/checks/mermaid-prompt.mjs";

const prompt = (text: unknown) => ({ hook_event_name: "UserPromptSubmit", prompt: text });

describe("mermaid-prompt", () => {
  test("PASS names the check", () => {
    expect(PASS).toBe("mermaid-prompt: no diagram request");
  });

  test.each([
    "draw a sequence diagram of the login flow",
    "Make a FLOWCHART of the deploy pipeline",
    "update the state machine diagram",
    "render an ER diagram for these tables",
    "write Mermaid for the architecture",
    "gere um diagrama de sequência do fluxo de login",
    "crie um fluxograma do checkout",
    "desenhe um diagrama de estados do pedido",
    "faça um diagrama de classes",
    "diagramas de arquitetura",
    "máquina de estados do pedido",
  ])("triggers on %s", (text) => {
    expect(check(prompt(text))).toEqual({
      context: "A diagram was requested. Load the mermaid-graph skill to author and render this diagram.",
    });
  });

  test("triggers on a mermaid fence", () => {
    expect(check(prompt("fix this:\n```mermaid\ngraph TD\nA-->B\n```"))).not.toBeNull();
  });

  test.each(["rename the variable foo to bar", "desenhe a tela de login", "diagonal line in the CSS", "the diagramming tool is slow"])(
    "does not trigger on %s",
    (text) => {
      expect(check(prompt(text))).toBeNull();
    },
  );

  test("ignores non-string or empty prompts", () => {
    for (const text of [undefined, null, 42, {}, [], ""]) expect(check(prompt(text))).toBeNull();
  });

  test("a non-UserPromptSubmit event returns null", () => {
    expect(check({ hook_event_name: "PostToolUse", prompt: "draw a diagram" })).toBeNull();
    expect(check({ prompt: "draw a diagram" })).toBeNull();
  });

  test("a missing event returns null", () => {
    expect(check(undefined)).toBeNull();
  });
});
