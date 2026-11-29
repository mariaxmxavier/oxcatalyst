/**
 * Conformance test for ai/harnesses/claude/keybindings.json (installed as ~/.claude/keybindings.json).
 *
 * Validates the file against the keybindings schema vendored by scripts/harness/sync-claude-schemas.ts,
 * and pins the intent documented in ai/harnesses/claude/keybindings.md: Ctrl+F toggles the
 * transcript (details) view in the Global context, Ctrl+O keeps its default, and no reserved
 * shortcut is rebound.
 */
import { describe, expect, test } from "bun:test";
import { join } from "node:path";
import Ajv from "ajv";
import { CLAUDE_DIR, CLAUDE_SCHEMAS, readJson } from "../../scripts/harness/lib.ts";

type Block = { context: string; bindings: Record<string, string | null> };

const keybindings = readJson(join(CLAUDE_DIR, "keybindings.json")) as { $schema?: string; bindings: Block[] };
const source = readJson(join(CLAUDE_SCHEMAS, "source.json"));

// Keys Claude Code never lets a binding take (https://code.claude.com/docs/en/keybindings#reserved-shortcuts).
const RESERVED = ["ctrl+c", "ctrl+d", "ctrl+m", "ctrl+[", "ctrl+i", "ctrl+h"];

const block = (context: string) => keybindings.bindings.find((b) => b.context === context);

describe("keybindings.json", () => {
  test("validates against the vendored keybindings schema", () => {
    const schema = readJson(join(CLAUDE_SCHEMAS, "claude-code-keybindings.schema.json"));
    const validate = new Ajv({ strict: false, allErrors: true }).compile(schema);
    expect(validate(keybindings) ? [] : validate.errors).toEqual([]);
  });

  test("$schema points at the schema source.json vendors", () => {
    expect(keybindings.$schema).toBe(source.keybindingsSchema);
  });

  test("each context appears in one block only", () => {
    const contexts = keybindings.bindings.map((b) => b.context);
    expect(new Set(contexts).size).toBe(contexts.length);
  });

  test("ctrl+f toggles the transcript view globally", () => {
    expect(block("Global")?.bindings["ctrl+f"]).toBe("app:toggleTranscript");
  });

  test("ctrl+o keeps its default", () => {
    for (const b of keybindings.bindings) expect(Object.keys(b.bindings)).not.toContain("ctrl+o");
  });

  test("no reserved shortcut is rebound", () => {
    for (const b of keybindings.bindings) {
      for (const key of Object.keys(b.bindings)) {
        const first = key.toLowerCase().split(" ")[0];
        expect(RESERVED).not.toContain(first);
      }
    }
  });
});
