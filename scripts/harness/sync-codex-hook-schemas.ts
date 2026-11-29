import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { CODEX_DIR, formatJson } from "./lib.ts";
import { isManagedCodexSchemaFile, stageCodexSchemaFiles } from "./schema-sync-files.ts";

const API = "https://api.github.com/repos/openai/codex";
const GENERATED = "codex-rs/hooks/schema/generated";
const schemasDir = join(CODEX_DIR, "schemas");
const backupDir = join(CODEX_DIR, "schemas.previous");
const check = process.argv.includes("--check");
const requested = process.argv.slice(2).find((arg) => !arg.startsWith("-"));
const regex = /^rust-v(\d+\.\d+\.\d+(?:[-+][\w.-]+)?)$/;

if (!existsSync(schemasDir) && existsSync(backupDir)) renameSync(backupDir, schemasDir);
if (existsSync(schemasDir) && existsSync(backupDir)) {
  throw new Error(`both schema directory and previous backup exist; inspect ${backupDir} before retrying`);
}

async function fetchOk(url: string) {
  const response = await fetch(url, {
    headers: { Accept: "application/vnd.github+json", "User-Agent": "workstation-dotfiles" },
  });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return response;
}

async function latestTag() {
  const release = await (await fetchOk(`${API}/releases/latest`)).json();
  if (release.prerelease || !regex.test(release.tag_name ?? "")) {
    throw new Error(`latest release has unexpected stable tag: ${release.tag_name}`);
  }
  return release.tag_name as string;
}

async function makeSet(tag: string, recordedRevision?: string) {
  if (!regex.test(tag)) throw new Error(`expected a Codex release tag such as rust-v0.169.0, got ${tag}`);
  const revision = recordedRevision ?? (await (await fetchOk(`${API}/commits/${encodeURIComponent(tag)}`)).json()).sha;
  if (!/^[0-9a-f]{40}$/.test(revision ?? "")) throw new Error(`invalid immutable revision for ${tag}`);
  const entries = await (await fetchOk(`${API}/contents/${GENERATED}?ref=${revision}`)).json();
  if (!Array.isArray(entries)) throw new Error(`${tag} generated schemas endpoint is not a file list`);
  const files = entries
    .filter((entry: any) => entry.type === "file" && /^[a-z0-9-]+\.command\.(input|output)\.schema\.json$/.test(entry.name))
    .sort((a: any, b: any) => a.name.localeCompare(b.name));
  if (!files.some((file: any) => file.name === "session-start.command.input.schema.json") ||
      !files.some((file: any) => file.name === "session-start.command.output.schema.json")) {
    throw new Error(`${tag} does not contain the expected SessionStart command schemas`);
  }

  const output = new Map<string, string>();
  for (const file of files) {
    const value = await (await fetchOk(file.download_url)).json();
    if (!value || typeof value !== "object" || value.type !== "object" || !value.title) {
      throw new Error(`${tag}/${file.name} is not a JSON object schema`);
    }
    output.set(file.name, formatJson(value));
  }
  if (output.size !== files.length || output.size < 10) throw new Error(`${tag} schema set is unexpectedly small`);
  output.set("VERSION", `${tag}\n`);
  output.set("source.json", formatJson({
    repository: "openai/codex",
    tag,
    revision,
    path: GENERATED,
    files: files.map((file: any) => file.name),
  }));
  return output;
}

function compare(files: Map<string, string>) {
  let stale = false;
  for (const [name, content] of files) {
    const path = join(schemasDir, name);
    const current = existsSync(path) ? readFileSync(path, "utf8").replace(/\r\n/g, "\n") : "";
    if (current === content) continue;
    console.error(`stale: ai/harnesses/codex/schemas/${name}`);
    stale = true;
  }
  if (existsSync(schemasDir)) {
    for (const name of readdirSync(schemasDir)) {
      if (files.has(name) || !isManagedCodexSchemaFile(name)) continue;
      console.error(`stale extra: ai/harnesses/codex/schemas/${name}`);
      stale = true;
    }
  }
  return stale;
}

function commit(files: Map<string, string>) {
  const parent = join(CODEX_DIR, ".schema-sync-");
  const staging = mkdtempSync(parent);
  try {
    stageCodexSchemaFiles(schemasDir, staging, files);
    if (existsSync(schemasDir)) renameSync(schemasDir, backupDir);
    try {
      renameSync(staging, schemasDir);
    } catch (error) {
      if (existsSync(backupDir)) renameSync(backupDir, schemasDir);
      throw error;
    }
    if (existsSync(backupDir)) rmSync(backupDir, { recursive: true, force: true });
  } finally {
    if (existsSync(staging)) rmSync(staging, { recursive: true, force: true });
    if (existsSync(backupDir) && !existsSync(schemasDir)) renameSync(backupDir, schemasDir);
  }
}

const recordedPath = join(schemasDir, "VERSION");
const recorded = existsSync(recordedPath) ? readFileSync(recordedPath, "utf8").trim() : "";
const tag = check ? recorded : (requested ?? await latestTag());
if (!tag) throw new Error("schema VERSION is missing; run sync without --check");
const recordedSource = join(schemasDir, "source.json");
const revision = check && existsSync(recordedSource) ? JSON.parse(readFileSync(recordedSource, "utf8")).revision : undefined;
const files = await makeSet(tag, revision);
if (check) {
  if (compare(files)) process.exit(1);
  console.log(`Codex hook schemas match ${tag}`);
} else {
  commit(files);
  console.log(`Vendored ${files.size - 2} Codex hook schemas from ${tag}`);
}
