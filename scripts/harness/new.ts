/**
 * Scaffold a harness item from the harness-authoring templates and wire it into both harnesses.
 *
 *   bun run new skill    <name> --description "Use this skill when ..." [--area <area>]
 *   bun run new command  <name> --description "..." [--argument-hint "[x]"] [--area <area>]
 *   bun run new agent    <name> --description "..." [--readonly]
 *   bun run new hook     <id>   --description "..." [--event PreToolUse] [--claude <matcher>] [--codex <matcher>]
 *                               [--timeout 10] [--status "Checking ..."]
 *   bun run new workflow <name> --description "..."
 *
 * Add --dry-run to print the plan. Existing files are never overwritten. Every placeholder left
 * for the author is marked TODO(new); `bun run check` fails until none remain.
 * The standard each template follows is ai/shared/skills/harness-authoring/references/<kind>.md.
 */
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { parseArgs } from "node:util";
import { CLAUDE_DIR, CLAUDE_SCHEMAS, CODEX_SCHEMAS, INVENTORY, ROOT, readInventory, readJson } from "./lib.ts";

const KINDS = ["skill", "command", "agent", "hook", "workflow"] as const;
type Kind = (typeof KINDS)[number];

const TEMPLATES = join(ROOT, "ai/shared/skills/harness-authoring/assets/templates");
const NAME = /^[a-z0-9][a-z0-9-]*$/;
const TOOL_EVENTS = new Set(["PreToolUse", "PostToolUse", "PostToolUseFailure", "PermissionRequest", "PermissionDenied"]);
const CONTEXT_EVENTS = new Set(["SessionStart", "SubagentStart"]);

const { values: opts, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    description: { type: "string" },
    area: { type: "string", default: "general" },
    "argument-hint": { type: "string", default: "" },
    readonly: { type: "boolean", default: false },
    event: { type: "string", default: "PreToolUse" },
    claude: { type: "string" },
    codex: { type: "string" },
    timeout: { type: "string", default: "10" },
    status: { type: "string" },
    "dry-run": { type: "boolean", default: false },
    help: { type: "boolean", short: "h", default: false },
  },
});

function usage(message?: string): never {
  const text = readFileSync(import.meta.path, "utf8").match(/\/\*\*([\s\S]*?)\*\//)![1].replace(/^ \* ?/gm, "");
  if (message) console.error(`new: ${message}\n`);
  (message ? console.error : console.log)(text.trim());
  process.exit(message ? 2 : 0);
}

if (opts.help) usage();
const [kind, name] = positionals as [Kind, string];
if (!KINDS.includes(kind)) usage(`kind must be one of ${KINDS.join(", ")}`);
if (!name || !NAME.test(name)) usage("name must be kebab-case: lowercase letters, digits and hyphens");
if (["synced", "anthropic-skills"].includes(name)) usage(`${name} is reserved by claude.ai`);
const description = opts.description?.trim();
if (!description || description.length < 20) usage("--description is required (at least 20 characters)");

const dryRun = opts["dry-run"];
const files: { path: string; content: string }[] = [];
const after: (() => void)[] = [];
const next: string[] = [];

const title = name.split("-").map((w) => w[0].toUpperCase() + w.slice(1)).join(" ");
/** A YAML scalar: plain when safe, otherwise a JSON (double-quoted YAML) string. */
const yaml = (s: string) =>
  /^[A-Za-z0-9_|-]+$/.test(s) || (/^[A-Za-z(]/.test(s) && !/:\s|\s#|:$|["'{}\[\]]/.test(s)) ? s : JSON.stringify(s);

function render(template: string, values: Record<string, string>) {
  const text = readFileSync(join(TEMPLATES, template), "utf8").replace(/\r\n/g, "\n");
  return text.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!(key in values)) throw new Error(`${template}: no value for {{${key}}}`);
    return values[key];
  });
}

function add(path: string, content: string) {
  if (existsSync(path)) throw new Error(`${relative(ROOT, path)} already exists; edit it instead`);
  files.push({ path, content });
}

function runScript(script: string) {
  const result = Bun.spawnSync([process.execPath, join(ROOT, "scripts/harness", script)], { cwd: ROOT, stdio: ["ignore", "inherit", "inherit"] });
  if (result.exitCode !== 0) throw new Error(`${script} failed`);
}

/** Event names a harness accepts, from its vendored schemas. */
function harnessEvents(harness: "claude" | "codex") {
  if (harness === "claude") {
    const defs = readJson(join(CLAUDE_SCHEMAS, "claude-code-hooks.schema.json")).$defs as Record<string, unknown>;
    return new Set(Object.keys(defs).filter((k) => k.endsWith("Input")).map((k) => k.slice(0, -"Input".length)));
  }
  return new Set(
    readdirSync(CODEX_SCHEMAS)
      .filter((f) => f.endsWith(".command.input.schema.json"))
      .map((f) => f.replace(".command.input.schema.json", "").replace(/(^|-)([a-z])/g, (_, __, c) => c.toUpperCase())),
  );
}

const skillDir = join(ROOT, "ai/shared/skills", name);

switch (kind) {
  case "skill": {
    add(join(skillDir, "SKILL.md"), render("skill/SKILL.md.tmpl", { name, description: yaml(description), area: yaml(opts.area!), title }));
    next.push(
      `Fill ai/shared/skills/${name}/SKILL.md; move detail into references/<question>.md.`,
      "Standard: ai/shared/skills/harness-authoring/references/skills.md.",
    );
    break;
  }
  case "command": {
    const values = { name, description: yaml(description), area: yaml(opts.area!), title, argumentHint: opts["argument-hint"]!.replace(/"/g, "'") };
    add(join(skillDir, "SKILL.md"), render("command/SKILL.md.tmpl", values));
    add(join(skillDir, "agents/openai.yaml"), render("command/agents/openai.yaml.tmpl", values));
    next.push(
      `Fill ai/shared/skills/${name}/SKILL.md. Claude runs it as /${name}, Codex as $${name}.`,
      "Standard: ai/shared/skills/harness-authoring/references/skills.md#commands.",
    );
    break;
  }
  case "agent": {
    const ro = opts.readonly;
    add(
      join(ROOT, "ai/shared/agents", `${name}.md`),
      render("agent/agent.md.tmpl", {
        name,
        description: yaml(description),
        tools: ro ? "Read, Grep, Glob, Bash" : "Read, Grep, Glob, Bash, Edit, Write",
        disallowedTools: ro ? "disallowedTools: Edit, Write, NotebookEdit\n" : "",
        color: ro ? "cyan" : "blue",
        role: "TODO(new): do one job",
        sideEffects: ro
          ? "none on files. Bash is for read-only commands such as `git diff`, `git log` and the project's\n  existing test or lint commands."
          : "TODO(new): the files it may change and the commands it may run.",
        refuses: ro
          ? "editing, committing, pushing, or installing dependencies."
          : "committing, pushing, publishing or deleting; it returns those as recommendations.",
      }),
    );
    after.push(() => runScript("render-codex-agents.ts"));
    next.push(
      `Fill ai/shared/agents/${name}.md, then rerun \`bun run render:codex-agents\`.`,
      "Standard: ai/shared/skills/harness-authoring/references/agents.md.",
    );
    break;
  }
  case "hook": {
    const event = opts.event!;
    if (readInventory().some((h) => h.id === name)) throw new Error(`hook ${name} is already in the inventory`);
    const fallback = TOOL_EVENTS.has(event) ? "Bash" : "";
    const matcher: Record<string, string> = {};
    if (opts.claude === undefined && opts.codex === undefined) {
      for (const harness of ["claude", "codex"] as const) if (harnessEvents(harness).has(event)) matcher[harness] = fallback;
    } else {
      if (opts.claude !== undefined) matcher.claude = opts.claude;
      if (opts.codex !== undefined) matcher.codex = opts.codex;
    }
    for (const harness of Object.keys(matcher) as ("claude" | "codex")[]) {
      if (!harnessEvents(harness).has(event)) throw new Error(`${harness} has no ${event} event (see its vendored schemas)`);
    }
    if (!Object.keys(matcher).length) throw new Error(`no harness supports ${event}`);

    const bash = Object.values(matcher).some((m) => m === "Bash");
    const guard = bash
      ? '  const command = event?.tool_input?.command;\n  if (event?.tool_name !== "Bash" || typeof command !== "string") return null;\n'
      : TOOL_EVENTS.has(event)
        ? '  const input = event?.tool_input;\n  if (typeof input !== "object" || input === null) return null;\n'
        : "";
    const matcherNote = Object.entries(matcher).map(([h, m]) => `${h}: ${m || '""'}`).join(", ");
    add(
      join(ROOT, "ai/shared/hooks/checks", `${name}.mjs`),
      render("hook/check.mjs.tmpl", { id: name, description, event, matcherNote: matcherNote ? `, matcher ${matcherNote}` : "", guard }),
    );

    const fixtureDir = join(ROOT, "tests/ai/fixtures/hooks", name);
    const expectation = CONTEXT_EVENTS.has(event) ? "context" : "deny";
    const fixture = (expect: string, what: string) =>
      `${JSON.stringify(bash ? { command: `TODO(new): a command the check ${what}`, expect } : { input: { "TODO(new)": `the event fields for a case the check ${what}` }, expect })}\n`;
    add(join(fixtureDir, `allow-todo.json`), fixture("allow", "allows"));
    add(join(fixtureDir, `${expectation}-todo.json`), fixture(expectation, expectation === "deny" ? "denies" : "adds context to"));

    const entry = [
      "",
      `  - id: ${name}`,
      `    description: ${yaml(description)}`,
      `    event: ${event}`,
      `    matcher: { ${Object.entries(matcher).map(([h, m]) => `${h}: ${m === "" ? '""' : yaml(m)}`).join(", ")} }`,
      `    timeout: ${Number(opts.timeout)}`,
      `    status: ${yaml(opts.status ?? `Running ${name}`)}`,
      "",
    ].join("\n");
    after.push(() => {
      const current = readFileSync(INVENTORY, "utf8");
      appendFileSync(INVENTORY, (current.endsWith("\n") ? "" : "\n") + entry);
      readInventory(); // fail now if the appended entry does not parse
      runScript("render-claude-settings.ts");
      runScript("render-codex-hooks.ts");
    });
    next.push(
      `Implement ai/shared/hooks/checks/${name}.mjs and replace the TODO fixtures in tests/ai/fixtures/hooks/${name}/.`,
      `Add a row for ${name} to the hook table of each bound harness README (${Object.keys(matcher).join(", ")}).`,
      "Standard: ai/shared/skills/harness-authoring/references/hooks.md.",
    );
    break;
  }
  case "workflow": {
    add(
      join(CLAUDE_DIR, "workflows", `${name}.js`),
      render("workflow/workflow.js.tmpl", { name, nameJs: JSON.stringify(name), descriptionJs: JSON.stringify(description) }),
    );
    next.push(
      `Fill ai/harnesses/claude/workflows/${name}.js; run it in Claude Code as /${name}. Codex has no workflows.`,
      "Add a row to the Workflows table in ai/harnesses/claude/README.md.",
      "Standard: ai/shared/skills/harness-authoring/references/workflows.md.",
    );
    break;
  }
}

for (const file of files) {
  console.log(`${dryRun ? "would create" : "created"} ${relative(ROOT, file.path).replace(/\\/g, "/")}`);
  if (dryRun) continue;
  mkdirSync(dirname(file.path), { recursive: true });
  writeFileSync(file.path, file.content);
}
if (kind === "hook") console.log(`${dryRun ? "would append" : "appended"} ${name} to ai/shared/hooks/inventory.yaml and render both harnesses`);
if (!dryRun) for (const step of after) step();

console.log("\nNext:");
for (const step of [...next, "Run `bun run check` until it passes (it fails while TODO(new) markers remain).", "After `dotfiles install`, confirm discovery in the harness (/skills, /agents, /hooks)."]) {
  console.log(`  - ${step}`);
}
