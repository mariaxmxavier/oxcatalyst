import { expect, test } from "bun:test";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { isManagedCodexSchemaFile, stageCodexSchemaFiles } from "../../scripts/harness/schema-sync-files.ts";

test("schema sync distinguishes generated files from companion documentation", () => {
  expect(isManagedCodexSchemaFile("codex-hooks.session-start.command.input.schema.json")).toBe(true);
  expect(isManagedCodexSchemaFile("codex-hooks.VERSION")).toBe(true);
  expect(isManagedCodexSchemaFile("codex-hooks.source.json")).toBe(true);
  expect(isManagedCodexSchemaFile("codex-hooks.session-start.command.input.schema.json.md")).toBe(false);
  expect(isManagedCodexSchemaFile("index.md")).toBe(false);
});

test("staging retains companion documents and replaces only generated schemas", () => {
  const root = mkdtempSync(join(tmpdir(), "schema-stage-"));
  try {
    const current = join(root, "current"), staging = join(root, "staging");
    mkdirSync(current); mkdirSync(staging);
    writeFileSync(join(current, "index.md"), "notes");
    writeFileSync(join(current, "codex-hooks.old.command.input.schema.json"), "old");
    stageCodexSchemaFiles(current, staging, new Map([["codex-hooks.VERSION", "new\n"]]));
    expect(readFileSync(join(staging, "index.md"), "utf8")).toBe("notes");
    expect(readFileSync(join(staging, "codex-hooks.VERSION"), "utf8")).toBe("new\n");
    expect(existsSync(join(staging, "codex-hooks.old.command.input.schema.json"))).toBe(false);
    expect(readFileSync(join(current, "codex-hooks.old.command.input.schema.json"), "utf8")).toBe("old");
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("Claude schemas beside the Codex schemas are not managed by the Codex sync", () => {
  expect(isManagedCodexSchemaFile("claude-code-hooks.schema.json")).toBe(false);
  expect(isManagedCodexSchemaFile("claude-code.source.json")).toBe(false);
  expect(isManagedCodexSchemaFile("session-start.command.input.schema.json")).toBe(false);
});
