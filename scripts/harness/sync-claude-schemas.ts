/**
 * Vendor the Claude Code schemas this harness is written against.
 *
 *   bun run sync:claude-schemas            latest stable Claude Code (npm dist-tag "stable")
 *   bun run sync:claude-schemas 2.1.326    a specific version
 *   bun run check:claude-schemas           regenerate the recorded version and compare
 *
 * Outputs in schemas/:
 *   claude-code-settings.schema.json  settings schema published at json.schemastore.org
 *   claude-code-keybindings.schema.json  keybindings.json schema published at json.schemastore.org
 *   claude-code-hooks.schema.json     hook input/output contract per event, generated from the
 *                                     hook types of @anthropic-ai/claude-agent-sdk whose
 *                                     package.json declares the same claudeCodeVersion
 *   claude-code.source.json           versions and URLs the files were produced from
 * The docs/claude.md version marker is rewritten to match. Nothing is written unless every step succeeds.
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";
import { CLAUDE_SCHEMAS, ROOT, formatJson, readJson } from "./lib.ts";

const REGISTRY = "https://registry.npmjs.org";
const CLI_PACKAGE = "@anthropic-ai/claude-code";
const SDK_PACKAGE = "@anthropic-ai/claude-agent-sdk";
const SETTINGS_SCHEMA_URL = "https://json.schemastore.org/claude-code-settings.json";
const KEYBINDINGS_SCHEMA_URL = "https://json.schemastore.org/claude-code-keybindings.json";
// schemastore files are unversioned, so --check only warns when they change upstream.
const UNVERSIONED = new Set(["claude-code-settings.schema.json", "claude-code-keybindings.schema.json"]);
const README = join(ROOT, "docs/claude.md");
const MARKER = /(<!-- claude-code-version -->)[^<]*(<!-- \/claude-code-version -->)/;

type Schema = Record<string, unknown>;

async function fetchOk(url: string) {
  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return response;
}

async function stableVersion() {
  const tags = await (await fetchOk(`${REGISTRY}/-/package/${CLI_PACKAGE}/dist-tags`)).json();
  if (!tags.stable) throw new Error(`${CLI_PACKAGE} has no stable dist-tag`);
  return tags.stable as string;
}

async function sdkFor(claudeCode: string) {
  const packument = await (await fetchOk(`${REGISTRY}/${SDK_PACKAGE}`)).json();
  const match = Object.values(packument.versions as Record<string, any>).find(
    (v) => v.claudeCodeVersion === claudeCode,
  );
  if (!match) throw new Error(`no ${SDK_PACKAGE} release declares claudeCodeVersion ${claudeCode}`);
  return { version: match.version as string, tarball: match.dist.tarball as string };
}

function untar(archive: Uint8Array, wanted: string) {
  const decoder = new TextDecoder();
  const field = (offset: number, length: number) =>
    decoder.decode(archive.subarray(offset, offset + length)).replace(/\0.*$/s, "");
  for (let offset = 0; offset + 512 <= archive.length; ) {
    const name = field(offset, 100);
    if (!name) break;
    const size = parseInt(field(offset + 124, 12).trim() || "0", 8);
    const prefix = field(offset + 345, 155);
    const path = prefix ? `${prefix}/${name}` : name;
    const body = offset + 512;
    if (path === wanted) return decoder.decode(archive.subarray(body, body + size));
    offset = body + Math.ceil(size / 512) * 512;
  }
  throw new Error(`${wanted} not found in archive`);
}

function hookContract(source: string, claudeCode: string, sdkVersion: string) {
  const file = ts.createSourceFile("sdk.d.ts", source, ts.ScriptTarget.Latest, true);
  const aliases = new Map<string, ts.TypeNode | ts.InterfaceDeclaration>();
  file.forEachChild((node) => {
    if (ts.isTypeAliasDeclaration(node)) aliases.set(node.name.text, node.type);
    if (ts.isInterfaceDeclaration(node)) aliases.set(node.name.text, node);
  });

  const objectSchema = (members: ts.NodeArray<ts.TypeElement>, seen: Set<string>): Schema => {
    const properties: Record<string, Schema> = {};
    const required: string[] = [];
    for (const member of members) {
      if (!ts.isPropertySignature(member) || !member.name) continue;
      const name = member.name.getText(file).replace(/^['"]|['"]$/g, "");
      properties[name] = member.type ? toSchema(member.type, seen) : {};
      if (!member.questionToken) required.push(name);
    }
    return { type: "object", properties, ...(required.length ? { required } : {}) };
  };

  const toSchema = (node: ts.Node, seen: Set<string>): Schema => {
    if (ts.isInterfaceDeclaration(node)) return objectSchema(node.members, seen);
    if (ts.isParenthesizedTypeNode(node)) return toSchema(node.type, seen);
    if (ts.isTypeOperatorNode(node)) return toSchema(node.type, seen);
    switch (node.kind) {
      case ts.SyntaxKind.StringKeyword:
        return { type: "string" };
      case ts.SyntaxKind.NumberKeyword:
        return { type: "number" };
      case ts.SyntaxKind.BooleanKeyword:
        return { type: "boolean" };
    }
    if (ts.isLiteralTypeNode(node)) {
      const lit = node.literal;
      if (ts.isStringLiteral(lit)) return { const: lit.text };
      if (ts.isNumericLiteral(lit)) return { const: Number(lit.text) };
      if (lit.kind === ts.SyntaxKind.TrueKeyword) return { const: true };
      if (lit.kind === ts.SyntaxKind.FalseKeyword) return { const: false };
      if (lit.kind === ts.SyntaxKind.NullKeyword) return { type: "null" };
    }
    if (ts.isTypeLiteralNode(node)) return objectSchema(node.members, seen);
    if (ts.isArrayTypeNode(node)) return { type: "array", items: toSchema(node.elementType, seen) };
    if (ts.isTupleTypeNode(node)) return { type: "array" };
    if (ts.isUnionTypeNode(node)) {
      const parts = node.types
        .filter((t) => t.kind !== ts.SyntaxKind.UndefinedKeyword)
        .map((t) => toSchema(t, seen));
      if (parts.every((p) => "const" in p)) return { enum: parts.map((p) => p.const) };
      if (parts.some((p) => Object.keys(p).length === 0)) return {};
      return parts.length === 1 ? parts[0] : { anyOf: parts };
    }
    if (ts.isIntersectionTypeNode(node)) {
      const parts = node.types.map((t) => toSchema(t, seen));
      if (parts.every((p) => p.type === "object" && p.properties)) {
        return {
          type: "object",
          properties: Object.assign({}, ...parts.map((p) => p.properties)),
          required: [...new Set(parts.flatMap((p) => (p.required as string[]) ?? []))],
        };
      }
      return { allOf: parts };
    }
    if (ts.isTypeReferenceNode(node)) {
      const name = node.typeName.getText(file);
      const args = node.typeArguments ?? [];
      if (name === "Array" && args[0]) return { type: "array", items: toSchema(args[0], seen) };
      if (name === "Record" && args[1]) {
        return { type: "object", additionalProperties: toSchema(args[1], seen) };
      }
      const target = aliases.get(name);
      if (!target || seen.has(name)) return {};
      return toSchema(target, new Set([...seen, name]));
    }
    return {};
  };

  const resolve = (name: string) => {
    const node = aliases.get(name);
    return node ? toSchema(node, new Set([name])) : null;
  };

  const eventsNode = aliases.get("HookEvent");
  if (!eventsNode) throw new Error("HookEvent type not found in sdk.d.ts");
  const events = (toSchema(eventsNode, new Set()).enum as string[]) ?? [];
  if (events.length === 0) throw new Error("HookEvent has no members");

  const output = resolve("SyncHookJSONOutput");
  if (!output?.properties) throw new Error("SyncHookJSONOutput type not found in sdk.d.ts");
  const { hookSpecificOutput: _ignored, ...common } = output.properties as Record<string, Schema>;

  const defs: Record<string, Schema> = {};
  for (const event of events) {
    const input = resolve(`${event}HookInput`);
    if (input) defs[`${event}Input`] = input;
    const specific = resolve(`${event}HookSpecificOutput`);
    defs[`${event}Output`] = {
      type: "object",
      additionalProperties: false,
      properties: {
        ...common,
        ...(specific ? { hookSpecificOutput: { ...specific, additionalProperties: false } } : {}),
      },
    };
  }
  return {
    $schema: "http://json-schema.org/draft-07/schema#",
    $comment:
      `Generated by scripts/harness/sync-claude-schemas.ts from ${SDK_PACKAGE}@${sdkVersion} ` +
      `(claudeCodeVersion ${claudeCode}). Do not edit.`,
    title: `Claude Code ${claudeCode} hook command input and output`,
    events,
    $defs: defs,
  };
}

async function build(claudeCode: string) {
  const sdk = await sdkFor(claudeCode);
  const archive = Bun.gunzipSync(new Uint8Array(await (await fetchOk(sdk.tarball)).arrayBuffer()));
  const hooks = hookContract(untar(archive, "package/sdk.d.ts"), claudeCode, sdk.version);
  const settings = await (await fetchOk(SETTINGS_SCHEMA_URL)).json();
  if (typeof settings !== "object" || !settings?.properties?.hooks) {
    throw new Error(`${SETTINGS_SCHEMA_URL} does not look like the settings schema`);
  }
  const keybindings = await (await fetchOk(KEYBINDINGS_SCHEMA_URL)).json();
  if (typeof keybindings !== "object" || !keybindings?.properties?.bindings) {
    throw new Error(`${KEYBINDINGS_SCHEMA_URL} does not look like the keybindings schema`);
  }
  const source = {
    claudeCode,
    agentSdk: sdk.version,
    agentSdkTarball: sdk.tarball,
    settingsSchema: SETTINGS_SCHEMA_URL,
    keybindingsSchema: KEYBINDINGS_SCHEMA_URL,
  };
  return {
    "claude-code-hooks.schema.json": formatJson(hooks),
    "claude-code-settings.schema.json": formatJson(settings),
    "claude-code-keybindings.schema.json": formatJson(keybindings),
    "claude-code.source.json": formatJson(source),
  };
}

const check = process.argv.includes("--check");
const requested = process.argv.slice(2).find((arg) => !arg.startsWith("-"));
const sourceFile = join(CLAUDE_SCHEMAS, "claude-code.source.json");

const version = check
  ? (readJson(sourceFile).claudeCode as string)
  : (requested ?? (await stableVersion()));
const files = await build(version);

if (check) {
  let stale = false;
  for (const [name, content] of Object.entries(files)) {
    const path = join(CLAUDE_SCHEMAS, name);
    const current = existsSync(path) ? readFileSync(path, "utf8").replace(/\r\n/g, "\n") : "";
    if (current === content) continue;
    if (UNVERSIONED.has(name)) {
      console.warn(`warning: ${name} changed upstream (schemastore is unversioned); run sync to refresh`);
      continue;
    }
    console.error(`stale: ${name}`);
    stale = true;
  }
  if (stale) process.exit(1);
  console.log(`claude schemas: match Claude Code ${version}`);
} else {
  const readme = readFileSync(README, "utf8");
  if (!MARKER.test(readme)) throw new Error(`${README} has no claude-code-version marker`);
  for (const [name, content] of Object.entries(files)) writeFileSync(join(CLAUDE_SCHEMAS, name), content);
  writeFileSync(README, readme.replace(MARKER, `$1${version}$2`));
  console.log(`claude schemas: vendored Claude Code ${version}`);
}
