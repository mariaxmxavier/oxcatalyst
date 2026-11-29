import { cpSync, existsSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function isManagedCodexSchemaFile(name: string): boolean {
  return name === "VERSION" || name === "source.json" || /^[a-z0-9-]+\.command\.(input|output)\.schema\.json$/.test(name);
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
