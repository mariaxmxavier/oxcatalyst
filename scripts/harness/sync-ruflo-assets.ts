/**
 * Vendor the Ruflo assets that Xavier installs, from the pinned upstream checkout.
 *
 *   bun run sync:ruflo-assets     regenerate ai/shared/ruflo from the pinned checkout
 *   bun run check:ruflo-assets    fail on any drift between the vendored files and their source
 *
 * Options: --out <dir> (default ai/shared/ruflo), --upstream <dir> (default: RUFLO_UPSTREAM_DIR,
 * else xavier-cli/upstream/ruflo beside this repository or beside its main checkout).
 *
 * Copied from the upstream .claude tree: agents, commands, skills, helpers and statusline.mjs.
 * Copied from the upstream plugin folders: .claude-plugin/plugin.json and .codex-plugin/plugin.json.
 * Transforms: user-visible "ruflo" becomes "xavier" in descriptions and display fields only,
 * upstream Codespaces paths become <project-root>, and Markdown concepts gain OKF frontmatter.
 * The output is refused if it contains a machine path or a secret-shaped token.
 *
 * --check with the source checkout present regenerates the output in memory and compares it with
 * the folder. Without the checkout it verifies the folder against manifest.json only and says so.
 * Nothing is written until every file has been generated. The upstream HEAD must equal the pin, and
 * the checkout is refused when a file the sync reads is untracked, modified, deleted or ignored.
 */
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, posix, resolve } from "node:path";
import { formatJson } from "./lib.ts";

export const ROOT = resolve(import.meta.dir, "../..");
export const OUT_DIR = join(ROOT, "ai/shared/ruflo");
const UPSTREAM_MD = join(OUT_DIR, "UPSTREAM.md");
const MANIFEST = "manifest.json";
const MANAGED = ["agents", "commands", "skills", "helpers", "plugins", "statusline.mjs", MANIFEST];
const SKIPPED_NAMES = new Set([".LOCKED", ".DS_Store", "Thumbs.db", "node_modules", ".git"]);
const RESOURCE_PREFIX = "/ai/shared/ruflo/";
const DISPLAY_KEYS = new Set(["description", "displayName", "title", "shortDescription", "longDescription"]);
const PLUGIN_MANIFEST = /(^|\/)\.(claude|codex)-plugin\/plugin\.json$/;
/** Every vendored agent, command and skill carries this prefix so it cannot collide with ai/shared. */
export const ITEM_PREFIX = "xavier-";
const IDENTIFIER = /^[A-Za-z][A-Za-z0-9]*(?:-[A-Za-z0-9]+)*$/;
/** README.md and ALL-CAPS reports (MIGRATION_SUMMARY.md, COMMAND_COMPLIANCE_REPORT.md) are documentation. */
const DOC_FILE = /^[A-Z][A-Z0-9_]*\.md$/;

export type Pinned = { revision: string; version: string };

const RENAME_WORD = /(?<![\w\-/.:@])(ruflo|Ruflo|RUFLO)(?![\w\-@/]|\.\w)/g;
const RENAMED: Record<string, string> = { ruflo: "xavier", Ruflo: "Xavier", RUFLO: "XAVIER" };
const PROJECT_PATH = /\/workspaces\/[^\s/"'`)\]>]+/g;
const MACHINE_PATHS = [
  /(?<![A-Za-z0-9])[A-Za-z]:[\\/]+(?:Users|repos)[\\/]/i,
  /\/home\/[A-Za-z0-9._-]+/,
  /\/Users\/[A-Za-z0-9._-]+/,
  /\/workspaces\//,
];
const SECRETS = [
  /(?<![A-Za-z0-9])sk-[A-Za-z0-9_-]{20,}/,
  /ghp_[A-Za-z0-9]{20,}/,
  /AKIA[0-9A-Z]{16}/,
  /-----BEGIN [A-Z ]*PRIVATE KEY-----/,
  /xox[abprs]-[A-Za-z0-9-]{10,}/,
];

/** Display words become Xavier; identifiers, URLs, package specs and MCP tool IDs are untouched. */
export function renameUserVisible(text: string): string {
  return text.replace(RENAME_WORD, (word) => RENAMED[word] ?? word);
}

/** Upstream Codespaces checkout paths become a placeholder so no workspace path is vendored. */
export function scrubMachinePaths(text: string): string {
  return text.replace(PROJECT_PATH, "<project-root>");
}

/** Throws when an output file carries a machine path or a secret-shaped token. */
export function guardOutput(path: string, text: string): void {
  if (MACHINE_PATHS.some((pattern) => pattern.test(text))) throw new Error(`${path}: machine path in output`);
  if (SECRETS.some((pattern) => pattern.test(text))) throw new Error(`${path}: secret-shaped token in output`);
}

export function readPinned(path = UPSTREAM_MD): Pinned {
  const text = readFileSync(path, "utf8");
  const revision = /\|\s*Pinned revision\s*\|\s*`([0-9a-f]{40})`/.exec(text)?.[1];
  const version = /\|\s*Version\s*\|\s*([0-9][^\s|]*)\s*\|/.exec(text)?.[1];
  if (!revision || !version) throw new Error(`${path}: pinned revision and version not found`);
  return { revision, version };
}

function gitCommonDir(): string | undefined {
  const result = spawnSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  return result.status === 0 ? result.stdout.trim() : undefined;
}

/** The source checkout, or undefined when it is not on this machine. */
export function resolveUpstream(): string | undefined {
  const candidates = [process.env.RUFLO_UPSTREAM_DIR, join(ROOT, "..", "xavier-cli", "upstream", "ruflo")];
  const common = gitCommonDir();
  if (common) candidates.push(join(dirname(common), "..", "xavier-cli", "upstream", "ruflo"));
  return candidates
    .filter((dir): dir is string => Boolean(dir))
    .map((dir) => resolve(dir))
    .find((dir) => existsSync(join(dir, ".claude", "agents")));
}

function upstreamHead(dir: string): string {
  const result = spawnSync("git", ["-C", dir, "rev-parse", "HEAD"], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`cannot read the upstream revision in ${dir}: ${result.stderr.trim()}`);
  return result.stdout.trim();
}

/** Upstream folders that the sync reads from the working tree. */
const VENDORED_SOURCES = [".claude", ".claude-plugin", ".codex-plugin", "plugins", "plugin"];

/** Whether the sync reads an upstream file: the folders and manifests collectSources() picks up. */
function isSourceFile(rel: string): boolean {
  if (rel === ".claude/statusline.mjs") return true;
  if (/^\.claude\/(agents|commands|skills|helpers)\//.test(rel)) return true;
  return PLUGIN_MANIFEST.test(rel);
}

/**
 * The sync reads the upstream working tree, not the pinned commit, so an untracked, modified,
 * deleted or ignored file that the sync reads would be vendored under the pinned revision. Refuse
 * such a checkout. Other changes, such as ignored build output in a plugin folder, do not affect
 * the output and are allowed.
 */
export function assertCleanUpstream(dir: string): void {
  const result = spawnSync(
    "git",
    ["-C", dir, "status", "--porcelain", "--ignored", "--untracked-files=all", "--", ...VENDORED_SOURCES],
    { encoding: "utf8" },
  );
  if (result.status !== 0) throw new Error(`cannot read the upstream working tree in ${dir}: ${result.stderr.trim()}`);
  const relevant: string[] = [];
  for (const line of result.stdout.split("\n").filter(Boolean)) {
    const path = line.slice(3).split(" -> ").pop()!.replace(/^"(.*)"$/, "$1");
    if (!path.endsWith("/")) {
      if (isSourceFile(path)) relevant.push(path);
      continue;
    }
    // A collapsed directory (for example an ignored folder): inspect the files it holds.
    const folder = path.slice(0, -1);
    if (SKIPPED_NAMES.has(basename(folder))) continue;
    for (const { rel } of walk(join(dir, folder), folder, false)) if (isSourceFile(rel)) relevant.push(rel);
  }
  if (relevant.length === 0) return;
  throw new Error(
    `upstream checkout ${dir} has uncommitted or ignored files the sync reads; ` +
      `commit, move or remove them before syncing:\n${relevant.slice(0, 20).join("\n")}`,
  );
}

/**
 * Every regular file below dir as a posix relative path, in sorted order. Symbolic links fail
 * when strict; plugin discovery skips them because upstream plugin folders link back to .claude.
 */
function walk(dir: string, prefix = "", strict = true): { rel: string; abs: string }[] {
  if (!existsSync(dir)) throw new Error(`${dir} is missing`);
  const found: { rel: string; abs: string }[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
    if (SKIPPED_NAMES.has(entry.name)) continue;
    const abs = join(dir, entry.name);
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (lstatSync(abs).isSymbolicLink()) {
      if (strict) throw new Error(`${rel}: symbolic links are not vendored`);
      continue;
    }
    if (entry.isDirectory()) found.push(...walk(abs, rel, strict));
    else if (entry.isFile()) found.push({ rel, abs });
  }
  return found;
}

/** Relative posix paths of every regular file below dir, skipping dotfile-only noise such as .LOCKED. */
export function walkFiles(dir: string): string[] {
  return walk(dir).map((file) => file.rel);
}

function pluginManifests(upstream: string): Map<string, string> {
  const sources = new Map<string, string>();
  for (const dir of ["plugins", "plugin"]) {
    if (!existsSync(join(upstream, dir))) continue;
    for (const { rel, abs } of walk(join(upstream, dir), dir, false)) {
      if (PLUGIN_MANIFEST.test(rel)) sources.set(dir === "plugins" ? rel : `plugins/${rel}`, abs);
    }
  }
  for (const rel of [".claude-plugin/plugin.json", ".codex-plugin/plugin.json"]) {
    const abs = join(upstream, rel);
    if (existsSync(abs)) sources.set(`plugins/root/${rel}`, abs);
  }
  return sources;
}

/** Output path (relative to the vendored folder) mapped to the upstream file it comes from. */
function collectSources(upstream: string): Map<string, string> {
  const sources = new Map<string, string>();
  for (const folder of ["agents", "commands", "skills", "helpers"]) {
    for (const { rel, abs } of walk(join(upstream, ".claude", folder), folder)) sources.set(rel, abs);
  }
  sources.set("statusline.mjs", join(upstream, ".claude", "statusline.mjs"));
  for (const [rel, abs] of pluginManifests(upstream)) sources.set(rel, abs);
  return sources;
}

function conceptType(rel: string): string {
  if (rel.startsWith("agents/")) return "Agent";
  if (rel.startsWith("commands/")) return "Command";
  if (rel.startsWith("skills/")) return rel.endsWith("/SKILL.md") ? "Skill" : "Skill Reference";
  return "Documentation";
}

const frontmatterEnd = (lines: string[]) =>
  lines[0]?.trimEnd() === "---" ? lines.findIndex((line, index) => index > 0 && line.trimEnd() === "---") : -1;

/** Value of a top-level frontmatter key, including folded or literal block scalars. */
function frontmatterField(text: string, key: string): string | undefined {
  const lines = text.split("\n");
  const end = frontmatterEnd(lines);
  if (end < 0) return undefined;
  const fields = lines.slice(1, end);
  const start = fields.findIndex((line) => line.startsWith(`${key}:`));
  if (start < 0) return undefined;
  let value = fields[start].slice(key.length + 1).trim();
  if (value === "" || /^[|>]/.test(value)) {
    const block: string[] = [];
    for (let i = start + 1; i < fields.length; i++) {
      if (/^[A-Za-z_][\w-]*:/.test(fields[i])) break;
      block.push(fields[i].trim());
    }
    value = block.filter(Boolean).join(" ");
  }
  return value.replace(/^(["'])(.*)\1$/, "$2");
}

const oneLine = (value: string) => value.replace(/\s+/g, " ").trim().slice(0, 160);

function firstParagraph(body: string): string | undefined {
  return body
    .split("\n")
    .map((line) => line.trim())
    .find((line) => line && !line.startsWith("#") && line !== "---");
}

/** Makes a Markdown file an OKF concept, filling only the keys it lacks. */
export function ensureOkfFrontmatter(path: string, text: string): string {
  const lines = text.split("\n");
  const end = frontmatterEnd(lines);
  const body = end < 0 ? text : lines.slice(end + 1).join("\n");
  const existing = end < 0 ? [] : lines.slice(1, end).filter((line) => /^[A-Za-z_][\w-]*:/.test(line));
  const keys = new Set(existing.map((line) => line.slice(0, line.indexOf(":"))));
  const heading = /^#\s+(.+)$/m.exec(body)?.[1]?.trim();
  const title = frontmatterField(text, "name") ?? heading ?? basename(path).replace(/\.md$/, "");
  const additions: string[] = [];
  if (!keys.has("type")) additions.push(`type: ${conceptType(path)}`);
  if (!keys.has("title")) additions.push(`title: ${JSON.stringify(title)}`);
  if (!keys.has("description")) {
    additions.push(`description: ${JSON.stringify(oneLine(firstParagraph(body) ?? title))}`);
  }
  if (!keys.has("resource")) additions.push(`resource: ${RESOURCE_PREFIX}${path}`);
  if (end < 0) return `---\n${additions.join("\n")}\n---\n\n${text}`;
  if (additions.length === 0) return text;
  return [...lines.slice(0, end), ...additions, ...lines.slice(end)].join("\n");
}

/** Renames only the description values inside a Markdown frontmatter block. */
function renameFrontmatterDescriptions(text: string): string {
  const lines = text.split("\n");
  const end = frontmatterEnd(lines);
  if (end < 0) return text;
  let inDescription = false;
  for (let i = 1; i < end; i++) {
    if (/^[A-Za-z_][\w-]*:/.test(lines[i])) inDescription = lines[i].startsWith("description:");
    if (inDescription) lines[i] = renameUserVisible(lines[i]);
  }
  return lines.join("\n");
}

function renameDisplayFields(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(renameDisplayFields);
  if (!value || typeof value !== "object") return value;
  const out: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(value)) {
    if (DISPLAY_KEYS.has(key) && typeof item === "string") out[key] = renameUserVisible(item);
    else if (key === "keywords" && Array.isArray(item)) out[key] = item.map((word) => (word === "ruflo" ? "xavier" : word));
    else out[key] = renameDisplayFields(item);
  }
  return out;
}

const prefixed = (name: string) => (name.startsWith(ITEM_PREFIX) ? name : `${ITEM_PREFIX}${name}`);

/** Agent, command and skill files: the items that carry the prefix. Documentation is not an item. */
function isItemFile(rel: string): boolean {
  const name = basename(rel);
  return (
    (rel.startsWith("agents/") || rel.startsWith("commands/")) &&
    name.endsWith(".md") &&
    name !== "index.md" &&
    !DOC_FILE.test(name)
  );
}

const isSkillEntry = (rel: string) => /^skills\/[^/]+\/SKILL\.md$/.test(rel);

/** The vendored path of an upstream path: items and skill folders gain the prefix, nothing else moves. */
export function vendoredPath(rel: string): string {
  const parts = rel.split("/");
  if (parts[0] === "skills" && parts.length >= 3) return ["skills", prefixed(parts[1]), ...parts.slice(2)].join("/");
  if (isItemFile(rel)) return [...parts.slice(0, -1), prefixed(parts[parts.length - 1])].join("/");
  return rel;
}

/** The name an item is referenced by: the frontmatter name of an agent, the file of a command, the folder of a skill. */
export function itemName(rel: string, text: string): string | undefined {
  if (isSkillEntry(rel)) return rel.split("/")[1];
  if (!isItemFile(rel)) return undefined;
  if (rel.startsWith("agents/")) return frontmatterField(text, "name") ?? basename(rel, ".md");
  return basename(rel, ".md");
}

/** Sets the frontmatter name of an item to its prefixed form, keeping the quote style. */
export function prefixFrontmatterName(text: string): string {
  const lines = text.split("\n");
  const end = frontmatterEnd(lines);
  if (end < 0) return text;
  const at = lines.slice(1, end).findIndex((line) => /^name:/.test(line));
  if (at < 0) return text;
  const line = at + 1;
  const match = /^name:\s*(["']?)(.*?)\1\s*$/.exec(lines[line]);
  if (!match) return text;
  const [, quote, value] = match;
  lines[line] = `name: ${quote}${prefixed(value)}${quote}`;
  return lines.join("\n");
}

export type ReferenceIndex = {
  /** Upstream file path to its vendored path, for every file whose path changes. */
  renamed: Map<string, string>;
  /** Names of the skill folders that carry the prefix. */
  skillFolders: Set<string>;
  /** Every item name a reference can use. */
  names: Set<string>;
  /** Names that a quoted or code-span reference may use: agent and skill names, and hyphenated command names. */
  quotable: Set<string>;
  /** Category folders under agents/ and commands/. They group items and are not items themselves. */
  categories: Set<string>;
};

/** Builds the reference index from every vendored source path and, for items, its name. */
export function referenceIndex(entries: { rel: string; name?: string }[]): ReferenceIndex {
  const index: ReferenceIndex = {
    renamed: new Map(),
    skillFolders: new Set(),
    names: new Set(),
    quotable: new Set(),
    categories: new Set(),
  };
  for (const { rel, name } of entries) {
    const next = vendoredPath(rel);
    if (next !== rel) index.renamed.set(rel, next);
    const folder = /^skills\/([^/]+)\//.exec(rel)?.[1];
    if (folder) index.skillFolders.add(folder);
    if (name && IDENTIFIER.test(name)) {
      index.names.add(name);
      if (!rel.startsWith("commands/")) index.quotable.add(name);
    }
  }
  for (const { rel } of entries) {
    const parts = rel.split("/");
    if (parts[0] === "agents" || parts[0] === "commands") for (const c of parts.slice(1, -1)) index.categories.add(c);
  }
  return index;
}

/** The vendored target of an upstream path, which is a file or a skill folder. */
function renamedTarget(path: string, index: ReferenceIndex): string {
  const folder = /^skills\/([^/]+)(\/.*)?$/.exec(path);
  if (folder && index.skillFolders.has(folder[1])) return `skills/${prefixed(folder[1])}${folder[2] ?? ""}`;
  return index.renamed.get(path) ?? path;
}

/** Rewrites one Markdown link target, keeping its relative form, anchor and trailing slash. */
function rewriteLink(target: string, from: string, to: string, index: ReferenceIndex): string {
  if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("#") || target.startsWith("/")) return target;
  const hash = target.indexOf("#");
  const path = hash < 0 ? target : target.slice(0, hash);
  const anchor = hash < 0 ? "" : target.slice(hash);
  if (!path) return target;
  const resolved = posix.normalize(posix.join(posix.dirname(from), path));
  if (resolved.startsWith("..")) return target;
  const next = renamedTarget(resolved, index);
  if (next === resolved) return target;
  let out = posix.relative(posix.dirname(to), next) || ".";
  if (path.startsWith("./") && !out.startsWith("..")) out = `./${out}`;
  if (path.endsWith("/") && !out.endsWith("/")) out += "/";
  return out + anchor;
}

/**
 * Rewrites references to renamed items in one vendored file, given its upstream path: Markdown link
 * targets, code spans and double-quoted names, slash commands, and hyphenated names. Single common
 * words in prose are not rewritten, since they cannot be told apart from ordinary English. URLs and
 * MCP tool identifiers are left alone.
 */
export function rewriteReferences(text: string, from: string, index: ReferenceIndex): string {
  const to = vendoredPath(from);
  const reference = new RegExp(
    [
      String.raw`\]\((?<target>[^)\s]+)(?<title>\s+"[^"\n]*")?\)`,
      String.raw`(?<url>https?:\/\/[^\s)\]>"'\x60]+)`,
      String.raw`\x60(?<span>[^\x60\n]+)\x60`,
      String.raw`"(?<quoted>[^"\n]+)"`,
      String.raw`(?<![A-Za-z0-9_@.\-])(?<slash>\/?)(?<bare>[A-Za-z][A-Za-z0-9]*(?:-[A-Za-z0-9]+)*)(?![A-Za-z0-9_@\-])`,
    ].join("|"),
    "g",
  );
  return text.replace(reference, (match, ...rest: unknown[]) => {
    const groups = rest[rest.length - 1] as Record<string, string | undefined>;
    const input = rest[rest.length - 2] as string;
    const offset = rest[rest.length - 3] as number;
    if (groups.target !== undefined) {
      return `](${rewriteLink(groups.target, from, to, index)}${groups.title ?? ""})`;
    }
    if (groups.url !== undefined || TOOL_LINE.test(lineAt(input, offset))) return match;
    if (groups.span !== undefined || groups.quoted !== undefined) {
      const word = (groups.span ?? groups.quoted) as string;
      const next = renameWord(word, index, "quoted");
      if (next === word) return match;
      return groups.span !== undefined ? `\`${next}\`` : `"${next}"`;
    }
    const word = `${groups.slash ?? ""}${groups.bare}`;
    const next = input[offset + match.length];
    if (groups.slash) return next === "/" ? match : renameWord(word, index, "slash");
    return renameWord(word, index, input[offset - 1] === "/" ? "path" : "prose");
  });
}

/**
 * Lines that call an upstream tool (a CLI such as npx claude-flow, or an mcp__ tool call, or a flag)
 * take identifiers the upstream runtime defines, so their names are left as they are.
 */
const TOOL_LINE = /\b(npx|npm|bunx|claude-flow|claude-code-flow|agentic-flow|ruflo|ruv-swarm)\b|mcp__|\s--[a-z]/;

function lineAt(text: string, offset: number): string {
  const start = text.lastIndexOf("\n", offset - 1) + 1;
  const end = text.indexOf("\n", offset);
  return text.slice(start, end < 0 ? text.length : end);
}

/**
 * Prefixes a name when the reference form allows it. A slash command ("/name") is always a reference;
 * a path segment or a prose word needs a hyphenated name; a quoted or code-span name needs an agent or
 * skill name, since command names such as "memory-usage" are also ordinary words in data.
 */
function renameWord(word: string, index: ReferenceIndex, context: "slash" | "path" | "prose" | "quoted"): string {
  const slash = word.startsWith("/");
  const name = slash ? word.slice(1) : word;
  if (!index.names.has(name)) return word;
  if (context === "slash" || slash) return `${slash ? "/" : ""}${prefixed(name)}`;
  if (index.categories.has(name)) return word;
  const eligible = context === "quoted" ? index.quotable.has(name) : name.includes("-");
  if (!eligible) return word;
  return `${slash ? "/" : ""}${prefixed(name)}`;
}

function transformFile(rel: string, source: Buffer, index: ReferenceIndex): Buffer {
  if (source.includes(0)) return source;
  const target = vendoredPath(rel);
  let text = source.toString("utf8");
  if (PLUGIN_MANIFEST.test(rel)) text = formatJson(renameDisplayFields(JSON.parse(text)));
  if (isItemFile(rel) || isSkillEntry(rel)) text = prefixFrontmatterName(text);
  if (rel.endsWith(".md")) text = rewriteReferences(text, rel, index);
  text = scrubMachinePaths(text);
  if (rel.endsWith(".md")) text = ensureOkfFrontmatter(target, renameFrontmatterDescriptions(text));
  guardOutput(target, text);
  return Buffer.from(text, "utf8");
}

/** Folder index.md files for every folder below the managed trees, except agents/ (as in ai/shared/agents). */
function indexFiles(files: Map<string, Buffer>): Map<string, Buffer> {
  const folders = new Map<string, { markdown: string[]; subfolders: Set<string> }>();
  const folder = (path: string) => {
    if (!folders.has(path)) folders.set(path, { markdown: [], subfolders: new Set() });
    return folders.get(path)!;
  };
  for (const rel of files.keys()) {
    if (rel.startsWith("agents/")) continue;
    const parts = rel.split("/");
    for (let depth = 1; depth < parts.length; depth++) {
      const info = folder(parts.slice(0, depth).join("/"));
      if (depth < parts.length - 1) info.subfolders.add(parts[depth]);
      else if (rel.endsWith(".md")) info.markdown.push(parts[depth]);
    }
  }
  const indexes = new Map<string, Buffer>();
  for (const [path, info] of folders) {
    const bullets = [...info.markdown].sort().map((name) => {
      const rel = `${path}/${name}`;
      const description = frontmatterField(files.get(rel)!.toString("utf8"), "description") ?? name;
      return `* [${name}](${name}) - ${oneLine(description)}`;
    });
    const subfolders = [...info.subfolders].sort().map((name) => `* [${name}/](${name}/index.md) - Subfolder.`);
    const text = `# ${basename(path)}\n\n${[...bullets, ...subfolders].join("\n")}${bullets.length + subfolders.length ? "\n" : ""}`;
    guardOutput(`${path}/index.md`, text);
    indexes.set(`${path}/index.md`, Buffer.from(text, "utf8"));
  }
  return indexes;
}

const digest = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

/** The complete expected folder: transformed files, folder indexes and the manifest. */
export function buildOutput(upstream: string, pinned: Pinned): Map<string, Buffer> {
  const files = new Map<string, Buffer>();
  const sources = [...collectSources(upstream)].sort(([a], [b]) => (a < b ? -1 : 1));
  for (const [rel] of sources) {
    if (basename(rel) === "index.md") throw new Error(`${rel}: index.md is reserved for generated folder indexes`);
  }
  const index = referenceIndex(
    sources.map(([rel, abs]) => ({
      rel,
      name: isItemFile(rel) || isSkillEntry(rel) ? itemName(rel, readFileSync(abs, "utf8")) : undefined,
    })),
  );
  for (const [rel, abs] of sources) {
    const target = vendoredPath(rel);
    if (files.has(target)) throw new Error(`${rel}: ${target} is already produced by another upstream file`);
    files.set(target, transformFile(rel, readFileSync(abs), index));
  }
  for (const [rel, bytes] of indexFiles(files)) files.set(rel, bytes);
  const hashes: Record<string, string> = {};
  for (const rel of [...files.keys()].sort()) hashes[rel] = digest(files.get(rel)!);
  const manifest = {
    generator: "scripts/harness/sync-ruflo-assets.ts",
    upstream: { repository: "https://github.com/ruvnet/ruflo", revision: pinned.revision, version: pinned.version },
    files: hashes,
  };
  files.set(MANIFEST, Buffer.from(formatJson(manifest), "utf8"));
  return files;
}

/** Managed files currently in outDir, keyed by relative path. */
function readManaged(outDir: string): Map<string, Buffer> {
  const found = new Map<string, Buffer>();
  for (const top of MANAGED) {
    const abs = join(outDir, top);
    if (!existsSync(abs)) continue;
    if (lstatSync(abs).isFile()) found.set(top, readFileSync(abs));
    else for (const { rel, abs: file } of walk(abs, top)) found.set(rel, readFileSync(file));
  }
  return found;
}

function compareWithSource(expected: Map<string, Buffer>, outDir: string): string[] {
  const actual = readManaged(outDir);
  const problems: string[] = [];
  for (const [rel, bytes] of expected) {
    if (!actual.has(rel)) problems.push(`missing: ${rel}`);
    else if (!actual.get(rel)!.equals(bytes)) problems.push(`changed: ${rel}`);
  }
  for (const rel of actual.keys()) if (!expected.has(rel)) problems.push(`unexpected: ${rel}`);
  return problems;
}

/** Without the source checkout: the folder must match its own manifest and pass the guards. */
function verifyAgainstManifest(outDir: string): string[] {
  const actual = readManaged(outDir);
  const manifestBytes = actual.get(MANIFEST);
  if (!manifestBytes) return [`missing: ${MANIFEST}`];
  const manifest = JSON.parse(manifestBytes.toString("utf8")) as { files: Record<string, string> };
  const problems: string[] = [];
  for (const [rel, hash] of Object.entries(manifest.files)) {
    const bytes = actual.get(rel);
    if (!bytes) problems.push(`missing: ${rel}`);
    else if (digest(bytes) !== hash) problems.push(`changed: ${rel}`);
    else if (!bytes.includes(0)) guardOutput(rel, bytes.toString("utf8"));
  }
  for (const rel of actual.keys()) if (rel !== MANIFEST && !(rel in manifest.files)) problems.push(`unexpected: ${rel}`);
  return problems;
}

function write(outDir: string, expected: Map<string, Buffer>): void {
  for (const top of MANAGED) rmSync(join(outDir, top), { recursive: true, force: true });
  for (const [rel, bytes] of expected) {
    const abs = join(outDir, rel);
    mkdirSync(dirname(abs), { recursive: true });
    writeFileSync(abs, bytes);
  }
}

function parseArgs(argv: string[]) {
  const options: { check: boolean; out?: string; upstream?: string } = { check: false };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--check") options.check = true;
    else if (arg === "--out" || arg === "--upstream") {
      const value = argv[++i];
      if (!value) throw new Error(`${arg} needs a directory`);
      if (arg === "--out") options.out = value;
      else options.upstream = value;
    } else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

export function main(argv: string[]): number {
  const options = parseArgs(argv);
  const outDir = resolve(options.out ?? OUT_DIR);
  const pinned = readPinned();
  const upstream = options.upstream ? resolve(options.upstream) : resolveUpstream();
  if (!upstream) {
    if (!options.check) throw new Error("source checkout not found: set RUFLO_UPSTREAM_DIR or pass --upstream");
    const problems = verifyAgainstManifest(outDir);
    if (problems.length) return fail(problems);
    console.log("ruflo assets: source checkout not found; verified the folder against manifest.json only");
    return 0;
  }
  const head = upstreamHead(upstream);
  if (head !== pinned.revision) {
    throw new Error(`upstream is at ${head}, UPSTREAM.md pins ${pinned.revision}; update the pin after validation`);
  }
  assertCleanUpstream(upstream);
  const expected = buildOutput(upstream, pinned);
  if (!options.check) {
    write(outDir, expected);
    console.log(`ruflo assets: wrote ${expected.size} files from ${pinned.revision.slice(0, 7)}`);
    return 0;
  }
  const problems = compareWithSource(expected, outDir);
  if (problems.length) return fail(problems);
  console.log(`ruflo assets: ${expected.size} files match ${pinned.revision.slice(0, 7)}`);
  return 0;
}

function fail(problems: string[]): number {
  for (const problem of problems) console.error(problem);
  console.error(`ruflo assets: ${problems.length} problem(s); run bun run sync:ruflo-assets to regenerate`);
  return 1;
}

if (import.meta.main) {
  try {
    process.exit(main(process.argv.slice(2)));
  } catch (error) {
    console.error(`sync-ruflo-assets: ${(error as Error).message}`);
    process.exit(1);
  }
}
