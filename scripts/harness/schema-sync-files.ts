import { cpSync, existsSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Codex hook schemas share schemas/ with other vendored schemas; this prefix marks them. */
export const CODEX_SCHEMA_PREFIX = "codex-hooks.";

export function isManagedCodexSchemaFile(name: string): boolean {
  if (!name.startsWith(CODEX_SCHEMA_PREFIX)) return false;
  const rest = name.slice(CODEX_SCHEMA_PREFIX.length);
  return rest === "VERSION" || rest === "source.json" || /^[a-z0-9-]+\.command\.(input|output)\.schema\.json$/.test(rest);
}

/** Populate an empty staging directory while retaining files outside the generated set. */
export function stageCodexSchemaFiles(current: string, staging: string, files: Map<string, string>) {
  if (existsSync(current)) {
    for (const name of readdirSync(current)) {
      if (!isManagedCodexSchemaFile(name)) cpSync(join(current, name), join(staging, name), { recursive: true, errorOnExist: true });
    }
  }
  for (const [name, content] of files) {
    if (!isManagedCodexSchemaFile(name)) throw new Error(`unexpected generated schema file: ${name}`);
    writeFileSync(join(staging, name), content);
  }
}
