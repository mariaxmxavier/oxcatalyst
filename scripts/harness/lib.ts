/**
 * Shared helpers for the harness scripts and tests: repository paths, JSON I/O, and the pure
 * functions that turn shared intent (hooks/inventory.yaml, policies/
 * permissions.yaml) into Claude Code settings. Readers parse and validate; renderers are pure.
 */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const ROOT = resolve(import.meta.dir, "../..");
export const CONFIG_DIR = join(ROOT, "config");
export const HOOKS_DIR = join(ROOT, "hooks");
export const AGENTS_DIR = join(ROOT, "agents");
export const SCHEMAS_DIR = join(ROOT, "schemas");
export const MANIFESTS_DIR = join(ROOT, "manifests");
export const CLAUDE_SETTINGS = join(CONFIG_DIR, "claude.settings.json");
export const CLAUDE_KEYBINDINGS = join(CONFIG_DIR, "claude.keybindings.json");
export const CODEX_CONFIG = join(CONFIG_DIR, "codex.config.toml");
export const CLAUDE_SCHEMAS = SCHEMAS_DIR;
export const INVENTORY = join(HOOKS_DIR, "inventory.yaml");
export const PERMISSIONS = join(ROOT, "policies/permissions.yaml");

export type HookIntent = {
  id: string;
  description: string;
  event: string;
  matcher?: Record<string, string>;
  timeout?: number;
  status?: string;
};

export const PERMISSION_DECISIONS = ["allow", "deny", "ask"] as const;
export type PermissionDecision = (typeof PERMISSION_DECISIONS)[number];

export type PermissionRule = {
  id: string;
  decision: PermissionDecision;
  description: string;
  /** The rule in each harness's syntax, keyed by harness name. A missing key skips that harness. */
  rule?: Record<string, string>;
};

export type PermissionPolicy = {
  /** Starting permission mode, keyed by harness name. */
  defaultMode?: Record<string, string>;
  rules: PermissionRule[];
};

export const readJson = (path: string) => JSON.parse(readFileSync(path, "utf8"));

export const formatJson = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;

const readYaml = (path: string) => Bun.YAML.parse(readFileSync(path, "utf8")) as Record<string, any> | null;

function assertIds(items: { id: string }[], kind: string) {
  const ids = new Set<string>();
  for (const item of items) {
    if (!/^[a-z0-9][a-z0-9-]*$/.test(item.id)) throw new Error(`invalid ${kind} id: ${item.id}`);
    if (ids.has(item.id)) throw new Error(`duplicate ${kind} id: ${item.id}`);
    ids.add(item.id);
  }
}

export function readInventory(path = INVENTORY): HookIntent[] {
  const hooks: HookIntent[] = readYaml(path)?.hooks ?? [];
  assertIds(hooks, "hook");
  return hooks;
}

export function readPermissions(path = PERMISSIONS): PermissionPolicy {
  const data = readYaml(path);
  const rules: PermissionRule[] = data?.rules ?? [];
  assertIds(rules, "permission");
  for (const rule of rules) {
    if (!PERMISSION_DECISIONS.includes(rule.decision)) {
      throw new Error(`permission ${rule.id}: decision must be one of ${PERMISSION_DECISIONS.join(", ")}`);
    }
  }
  return { defaultMode: data?.defaultMode, rules };
}

export type HookGroups = Record<string, { matcher?: string; hooks: Record<string, unknown>[] }[]>;

/** Intents bound to one harness: those whose `matcher` has a key for it ("" matches everything). */
export const boundTo = (hooks: HookIntent[], harness: string) =>
  hooks.filter((hook) => hook.matcher && harness in hook.matcher);

/** Group a harness's intents by event, then by matcher, in inventory order. */
function groupHooks(hooks: HookIntent[], harness: string, handler: (hook: HookIntent) => Record<string, unknown>) {
  const events: HookGroups = {};
  for (const hook of boundTo(hooks, harness)) {
    const matcher = hook.matcher![harness];
    const groups = (events[hook.event] ??= []);
    let group = groups.find((g) => (g.matcher ?? "") === matcher);
    if (!group) {
      group = matcher ? { matcher, hooks: [] } : { hooks: [] };
      groups.push(group);
    }
    group.hooks.push(handler(hook));
  }
  return events;
}

const handlerExtras = (hook: HookIntent) => ({
  ...(hook.timeout ? { timeout: hook.timeout } : {}),
  ...(hook.status ? { statusMessage: hook.status } : {}),
});

export const claudeHookCommand = (id: string) =>
  `node "\${CLAUDE_CONFIG_DIR:-$HOME/.claude}/hooks/run-claude.mjs" ${id}`;

export function renderClaudeHooks(hooks: HookIntent[]) {
  return groupHooks(hooks, "claude", (hook) => ({
    type: "command",
    command: claudeHookCommand(hook.id),
    ...handlerExtras(hook),
  }));
}

export const CODEX_HOOKS = join(HOOKS_DIR, "codex.hooks.json");
export const CODEX_SCHEMAS = SCHEMAS_DIR;

/**
 * POSIX command for a Codex hook. Node resolves $CODEX_HOME (default ~/.codex) itself, so the
 * same string works under any shell. `|| true` and the wrapper keep a missing runtime fail-open.
 */
export const codexHookCommand = (id: string) =>
  `node -e "require('node:child_process').spawnSync(process.execPath,[require('node:path').join(process.env.CODEX_HOME||require('node:path').join(process.env.HOME||process.env.USERPROFILE,'.codex'),'hooks','run-codex.mjs'),'${id}'],{stdio:'inherit'})" || true`;

/** Run cmd syntax through PowerShell's native-command invocation on Windows. */
export const codexHookCommandWindows = (id: string) =>
  `cmd /c 'if defined CODEX_HOME (node "%CODEX_HOME%\\hooks\\run-codex.mjs" ${id}) else (node "%USERPROFILE%\\.codex\\hooks\\run-codex.mjs" ${id}) & if errorlevel 1 exit /b 0'`;

/** The whole of hooks/codex.hooks.json. */
export function renderCodexHooks(hooks: HookIntent[]) {
  return {
    description: "Oxcatalyst-managed Codex hooks. Rendered from hooks/inventory.yaml by `bun run render:codex-hooks`; do not edit.",
    hooks: groupHooks(hooks, "codex", (hook) => ({
      type: "command",
      command: codexHookCommand(hook.id),
      commandWindows: codexHookCommandWindows(hook.id),
      ...handlerExtras(hook),
    })),
  };
}

/** The `permissions` key of Claude's settings: rules without a `claude` binding are skipped. */
export function renderClaudePermissions(policy: PermissionPolicy) {
  const permissions: Record<string, unknown> = {};
  if (policy.defaultMode?.claude) permissions.defaultMode = policy.defaultMode.claude;
  for (const decision of PERMISSION_DECISIONS) {
    const rules = policy.rules.filter((r) => r.decision === decision && r.rule?.claude).map((r) => r.rule!.claude);
    const duplicate = rules.find((r, i) => rules.indexOf(r) !== i);
    if (duplicate) throw new Error(`duplicate claude ${decision} rule: ${duplicate}`);
    if (rules.length) permissions[decision] = rules;
  }
  return permissions;
}

/** Settings with the rendered keys replaced in place; every other key is kept as written. */
export function renderClaudeSettings(
  settings: Record<string, unknown>,
  hooks: HookIntent[],
  permissions: PermissionPolicy,
) {
  return { ...settings, permissions: renderClaudePermissions(permissions), hooks: renderClaudeHooks(hooks) };
}
