import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const ROOT = resolve(import.meta.dir, "../..");
export const CLAUDE_DIR = join(ROOT, "ai/harnesses/claude");
export const CODEX_DIR = join(ROOT, "ai/harnesses/codex");
export const CLAUDE_SETTINGS = join(CLAUDE_DIR, "settings.json");
export const CLAUDE_SCHEMAS = join(CLAUDE_DIR, "schemas");
export const INVENTORY = join(ROOT, "ai/shared/hooks/inventory.yaml");

export type HookIntent = {
  id: string;
  description: string;
  event: string;
  matcher?: Record<string, string>;
  timeout?: number;
  status?: string;
};

export const readJson = (path: string) => JSON.parse(readFileSync(path, "utf8"));

export const formatJson = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;

export function readInventory(path = INVENTORY): HookIntent[] {
  const data = Bun.YAML.parse(readFileSync(path, "utf8")) as { hooks?: HookIntent[] };
  const hooks = data?.hooks ?? [];
  const ids = new Set<string>();
  for (const hook of hooks) {
    if (!/^[a-z0-9][a-z0-9-]*$/.test(hook.id)) throw new Error(`invalid hook id: ${hook.id}`);
    if (ids.has(hook.id)) throw new Error(`duplicate hook id: ${hook.id}`);
    ids.add(hook.id);
  }
  return hooks;
}

export const claudeHookCommand = (id: string) =>
  `node "\${CLAUDE_CONFIG_DIR:-$HOME/.claude}/hooks/run.mjs" ${id}`;

export function renderClaudeHooks(hooks: HookIntent[]) {
  const events: Record<string, { matcher?: string; hooks: Record<string, unknown>[] }[]> = {};
  for (const hook of hooks) {
    if (!hook.matcher || !("claude" in hook.matcher)) continue;
    const matcher = hook.matcher.claude;
    const groups = (events[hook.event] ??= []);
    let group = groups.find((g) => (g.matcher ?? "") === matcher);
    if (!group) {
      group = matcher ? { matcher, hooks: [] } : { hooks: [] };
      groups.push(group);
    }
    group.hooks.push({
      type: "command",
      command: claudeHookCommand(hook.id),
      ...(hook.timeout ? { timeout: hook.timeout } : {}),
      ...(hook.status ? { statusMessage: hook.status } : {}),
    });
  }
  return events;
}

export function renderClaudeSettings(settings: Record<string, unknown>, hooks: HookIntent[]) {
  return { ...settings, hooks: renderClaudeHooks(hooks) };
}
