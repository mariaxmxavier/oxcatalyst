import { describe, expect, test } from "bun:test";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
import {
  OUT_DIR,
  ROOT,
  assertCleanUpstream,
  ensureOkfFrontmatter,
  guardOutput,
  itemName,
  prefixFrontmatterName,
  readPinned,
  referenceIndex,
  renameUserVisible,
  resolveUpstream,
  rewriteReferences,
  scrubMachinePaths,
  vendoredPath,
  walkFiles,
} from "../../scripts/harness/sync-ruflo-assets.ts";

const SCRIPT = join(ROOT, "scripts/harness/sync-ruflo-assets.ts");
const upstream = resolveUpstream();
const run = (args: string[]) =>
  Bun.spawnSync([process.execPath, SCRIPT, ...args], { cwd: ROOT, stdout: "pipe", stderr: "pipe" });
const output = (result: { stdout: Uint8Array; stderr: Uint8Array }) =>
  `${Buffer.from(result.stdout)}${Buffer.from(result.stderr)}`;
const SLOW = 180_000;
const scratch = () => mkdtempSync(join(tmpdir(), "ruflo-assets-"));
/** The `name:` value inside a Markdown frontmatter block, or undefined. */
const frontmatterName = (text: string): string | undefined => {
  const end = text.startsWith("---\n") ? text.indexOf("\n---", 4) : -1;
  if (end < 0) return undefined;
  return /^name:\s*["']?([^"'\n]+?)["']?\s*$/m.exec(text.slice(0, end))?.[1];
};
/** A xavier- name cited in a code span, a double-quoted string or as a slash command (group 1, 2 or 3). */
const NAME_REFERENCE = /`(xavier-[a-z][a-z0-9-]*)`|"(xavier-[a-z][a-z0-9-]*)"|(?:^|[\s(`])\/(xavier-[a-z][a-z0-9-]*)/gm;

describe("user-visible rename", () => {
  test("renames display words and keeps identifiers, URLs and package specs", () => {
    expect(renameUserVisible("Ruflo MCP server, RUFLO console, ruflo tools.")).toBe(
      "Xavier MCP server, XAVIER console, xavier tools.",
    );
    expect(renameUserVisible("ruflo-core plugin, mcp__ruflo__memory_store, ruflo@3.80.12")).toBe(
      "ruflo-core plugin, mcp__ruflo__memory_store, ruflo@3.80.12",
    );
    expect(renameUserVisible("see https://github.com/ruvnet/ruflo for details")).toBe(
      "see https://github.com/ruvnet/ruflo for details",
    );
  });
});

describe("machine path and secret guards", () => {
  test("upstream Codespaces paths become a placeholder", () => {
    expect(scrubMachinePaths("cd /workspaces/ruv-FANN/src and /workspaces/my-project")).toBe(
      "cd <project-root>/src and <project-root>",
    );
  });

  test("guard rejects machine paths and secret-shaped tokens", () => {
    expect(() => guardOutput("x.md", "see /home/alice/project")).toThrow(/machine path/);
    expect(() => guardOutput("x.md", "see C:\\Users\\alice\\x")).toThrow(/machine path/);
    expect(() => guardOutput("x.md", `key ${"sk-"}${"a".repeat(24)}`)).toThrow(/secret/);
    expect(() => guardOutput("x.md", "a task-management note")).not.toThrow();
  });
});

describe("OKF concept frontmatter", () => {
  test("adds frontmatter with a type to a Markdown file that has none", () => {
    const text = ensureOkfFrontmatter("agents/x.md", "# Release Helper\n\nDoes releases.\n");
    expect(text.startsWith("---\ntype: Agent\n")).toBe(true);
    expect(text).toContain('title: "Release Helper"');
    expect(text).toContain("resource: /ai/shared/ruflo/agents/x.md");
    expect(text.endsWith("# Release Helper\n\nDoes releases.\n")).toBe(true);
  });

  test("keeps an existing type and only fills missing keys", () => {
    const source = "---\nname: x\ntype: developer\n---\n\n# X\n";
    const text = ensureOkfFrontmatter("commands/x.md", source);
    expect(text).toContain("\ntype: developer\n");
    expect(text).not.toContain("type: Command");
    expect(text).toContain('title: "x"');
  });
});

describe("pinned upstream", () => {
  test("reads the revision and version from UPSTREAM.md", () => {
    const pinned = readPinned(join(ROOT, "ai/shared/ruflo/UPSTREAM.md"));
    expect(pinned.revision).toMatch(/^[0-9a-f]{40}$/);
    expect(pinned.version).toBe("3.80.12");
  });
});

describe("upstream checkout state", () => {
  /** A throwaway git repository whose files are committed, so the pinned HEAD is well defined. */
  const gitRepo = (files: Record<string, string>, ignore = "") => {
    const dir = scratch();
    const git = (...args: string[]) => {
      const result = Bun.spawnSync(
        ["git", "-C", dir, "-c", "user.email=test@example.invalid", "-c", "user.name=test", "-c", "commit.gpgsign=false", ...args],
        { stdout: "pipe", stderr: "pipe" },
      );
      if (result.exitCode !== 0) throw new Error(`git ${args.join(" ")}: ${Buffer.from(result.stderr)}`);
    };
    git("init", "-q");
    for (const [rel, text] of Object.entries({ ...files, ".gitignore": ignore })) {
      mkdirSync(dirname(join(dir, rel)), { recursive: true });
      writeFileSync(join(dir, rel), text);
    }
    git("add", "-A");
    git("commit", "-q", "-m", "pinned");
    return { dir, git };
  };
  const SOURCE = { ".claude/agents/core/coder.md": "# Coder\n" };

  test("a clean checkout is accepted", () => {
    const { dir } = gitRepo(SOURCE);
    try {
      expect(() => assertCleanUpstream(dir)).not.toThrow();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("an untracked file under a vendored folder is refused and named", () => {
    const { dir } = gitRepo(SOURCE);
    try {
      writeFileSync(join(dir, ".claude/agents/core/local.md"), "# Local\n");
      expect(() => assertCleanUpstream(dir)).toThrow(/local\.md/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("a modified tracked file under a vendored folder is refused", () => {
    const { dir } = gitRepo(SOURCE);
    try {
      writeFileSync(join(dir, ".claude/agents/core/coder.md"), "# Edited\n");
      expect(() => assertCleanUpstream(dir)).toThrow(/coder\.md/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("an ignored file under a vendored folder is refused, because the walk would vendor it", () => {
    const { dir } = gitRepo(SOURCE, "*.local.md\n");
    try {
      writeFileSync(join(dir, ".claude/agents/core/secret.local.md"), "# Ignored\n");
      expect(() => assertCleanUpstream(dir)).toThrow(/secret\.local\.md/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("an ignored build file in a plugin folder that the sync never reads does not block it", () => {
    const { dir } = gitRepo({ ...SOURCE, "plugins/x/.claude-plugin/plugin.json": "{}\n" }, "dist/\n");
    try {
      mkdirSync(join(dir, "plugins/x/dist"), { recursive: true });
      writeFileSync(join(dir, "plugins/x/dist/tui.mjs"), "// build output\n");
      expect(() => assertCleanUpstream(dir)).not.toThrow();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("an untracked plugin manifest is refused, because the sync reads it", () => {
    const { dir } = gitRepo(SOURCE);
    try {
      mkdirSync(join(dir, "plugins/y/.codex-plugin"), { recursive: true });
      writeFileSync(join(dir, "plugins/y/.codex-plugin/plugin.json"), "{}\n");
      expect(() => assertCleanUpstream(dir)).toThrow(/plugin\.json/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("changes outside the vendored folders do not block the sync", () => {
    const { dir } = gitRepo({ ...SOURCE, "NOTES.txt": "scratch\n" });
    try {
      writeFileSync(join(dir, "NOTES.txt"), "edited\n");
      writeFileSync(join(dir, "scratch-untracked.txt"), "untracked\n");
      expect(() => assertCleanUpstream(dir)).not.toThrow();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("--check", () => {
  test("passes on the committed output", () => {
    const result = run(["--check"]);
    expect(result.exitCode, output(result)).toBe(0);
  }, SLOW);

  test("fails when a vendored file is modified", () => {
    const dir = scratch();
    try {
      cpSync(OUT_DIR, dir, { recursive: true });
      const target = join(dir, "statusline.mjs");
      writeFileSync(target, `${readFileSync(target, "utf8")}\n// drift\n`);
      const result = run(["--check", "--out", dir]);
      expect(result.exitCode).not.toBe(0);
      expect(output(result)).toContain("statusline.mjs");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, SLOW);

  test("fails when an unexpected file appears in a managed folder", () => {
    const dir = scratch();
    try {
      cpSync(OUT_DIR, dir, { recursive: true });
      writeFileSync(join(dir, "helpers", "unexpected.sh"), "echo hi\n");
      const result = run(["--check", "--out", dir]);
      expect(result.exitCode).not.toBe(0);
      expect(output(result)).toContain("unexpected.sh");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, SLOW);

  test.skipIf(!upstream)("a fresh sync reproduces the committed output", () => {
    const dir = scratch();
    try {
      const written = run(["--out", dir]);
      expect(written.exitCode, output(written)).toBe(0);
      expect(readFileSync(join(dir, "manifest.json"), "utf8")).toBe(
        readFileSync(join(OUT_DIR, "manifest.json"), "utf8"),
      );
      expect(run(["--check", "--out", dir]).exitCode).toBe(0);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, SLOW);
});

describe("committed output", () => {
  test("contains no machine paths or secrets", () => {
    const files = walkFiles(OUT_DIR);
    expect(files.length).toBeGreaterThan(300);
    for (const file of files) {
      const bytes = readFileSync(join(OUT_DIR, file));
      if (bytes.includes(0)) continue;
      expect(() => guardOutput(file, bytes.toString("utf8"))).not.toThrow();
    }
  });

  test("manifest records the pinned revision and a sha256 per file, with no timestamps", () => {
    const manifest = JSON.parse(readFileSync(join(OUT_DIR, "manifest.json"), "utf8"));
    expect(manifest.upstream.revision).toBe(readPinned(join(ROOT, "ai/shared/ruflo/UPSTREAM.md")).revision);
    expect(JSON.stringify(manifest)).not.toMatch(/timestamp|generated_at|\d{4}-\d{2}-\d{2}T/);
    for (const hash of Object.values<string>(manifest.files)) expect(hash).toMatch(/^[0-9a-f]{64}$/);
  });

  test("no index.md under agents/, and every other managed folder has one", () => {
    const files = walkFiles(OUT_DIR);
    expect(files.some((file) => file.startsWith("agents/") && file.endsWith("index.md"))).toBe(false);
    const folders = new Set(files.map((file) => file.split("/").slice(0, -1).join("/")).filter(Boolean));
    for (const folder of folders) {
      if (folder === "agents" || folder.startsWith("agents/")) continue;
      expect(existsSync(join(OUT_DIR, folder, "index.md")), folder).toBe(true);
    }
  });
});

describe("xavier- prefix for vendored items", () => {
  test("prefixes agent and command files and skill folders, and leaves documentation, helpers and the statusline alone", () => {
    expect(vendoredPath("agents/core/coder.md")).toBe("agents/core/xavier-coder.md");
    expect(vendoredPath("commands/swarm/swarm-init.md")).toBe("commands/swarm/xavier-swarm-init.md");
    expect(vendoredPath("skills/swarm-orchestration/SKILL.md")).toBe("skills/xavier-swarm-orchestration/SKILL.md");
    expect(vendoredPath("skills/swarm-orchestration/reference/a.md")).toBe(
      "skills/xavier-swarm-orchestration/reference/a.md",
    );
    expect(vendoredPath("commands/swarm/README.md")).toBe("commands/swarm/README.md");
    expect(vendoredPath("agents/MIGRATION_SUMMARY.md")).toBe("agents/MIGRATION_SUMMARY.md");
    expect(vendoredPath("helpers/quick-start.sh")).toBe("helpers/quick-start.sh");
    expect(vendoredPath("statusline.mjs")).toBe("statusline.mjs");
  });

  test("never prefixes twice", () => {
    expect(vendoredPath("agents/core/xavier-coder.md")).toBe("agents/core/xavier-coder.md");
    expect(vendoredPath("skills/xavier-stream-chain/SKILL.md")).toBe("skills/xavier-stream-chain/SKILL.md");
  });

  test("prefixes the frontmatter name of an item, quoted or not, once", () => {
    expect(prefixFrontmatterName("---\nname: coder\ndescription: x\n---\n# A\n")).toBe(
      "---\nname: xavier-coder\ndescription: x\n---\n# A\n",
    );
    expect(prefixFrontmatterName("---\nname: 'Swarm Custom Action'\n---\n")).toBe(
      "---\nname: 'xavier-Swarm Custom Action'\n---\n",
    );
    expect(prefixFrontmatterName("---\nname: xavier-coder\n---\n")).toBe("---\nname: xavier-coder\n---\n");
    expect(prefixFrontmatterName("# no frontmatter\n")).toBe("# no frontmatter\n");
  });
});

describe("cross-reference rewriting", () => {
  const index = referenceIndex([
    { rel: "agents/core/coder.md", name: "coder" },
    { rel: "agents/core/tester.md", name: "tester" },
    { rel: "agents/core/planner.md", name: "planner" },
    { rel: "agents/MIGRATION_SUMMARY.md" },
    { rel: "commands/swarm/swarm-init.md", name: "swarm-init" },
    { rel: "commands/swarm/swarm.md", name: "swarm" },
    { rel: "skills/swarm-orchestration/SKILL.md", name: "swarm-orchestration" },
    { rel: "skills/swarm-orchestration/reference.md" },
    { rel: "skills/stream-chain/SKILL.md", name: "stream-chain" },
    { rel: "helpers/quick-start.sh" },
  ]);

  test("rewrites relative links to renamed items and keeps their shape", () => {
    const text =
      "[coder](coder.md) [init](../../commands/swarm/swarm-init.md#usage) [ext](https://example.com/coder.md) [top](#top) [doc](docs/API.md)";
    expect(rewriteReferences(text, "agents/core/planner.md", index)).toBe(
      "[coder](xavier-coder.md) [init](../../commands/swarm/xavier-swarm-init.md#usage) [ext](https://example.com/coder.md) [top](#top) [doc](docs/API.md)",
    );
  });

  test("rewrites links between skill folders, including the folder the source lives in", () => {
    const text = "[stream](../stream-chain/SKILL.md) [ref](reference.md) [missing](../missing/SKILL.md)";
    expect(rewriteReferences(text, "skills/swarm-orchestration/SKILL.md", index)).toBe(
      "[stream](../xavier-stream-chain/SKILL.md) [ref](reference.md) [missing](../missing/SKILL.md)",
    );
  });

  test("rewrites code spans, quoted names, slash commands and hyphenated names, and nothing else", () => {
    const text =
      "Run `/swarm-init` then `coder`; ask the \"tester\" and `swarm` and the coder. Use swarm-init, not coder.\n" +
      "See https://github.com/ruvnet/ruflo/swarm-init and xavier-coder.";
    expect(rewriteReferences(text, "agents/core/planner.md", index)).toBe(
      "Run `/xavier-swarm-init` then `xavier-coder`; ask the \"xavier-tester\" and `swarm` and the coder. " +
        "Use xavier-swarm-init, not coder.\n" +
        "See https://github.com/ruvnet/ruflo/swarm-init and xavier-coder.",
    );
  });

  test("leaves lines that call an upstream tool or CLI alone", () => {
    const text =
      "npx claude-flow swarm swarm-init --topology mesh\n" +
      "mcp__ruflo__agent_spawn({ type: \"coder\" }) runs swarm-init";
    expect(rewriteReferences(text, "agents/core/planner.md", index)).toBe(text);
  });

  test("rewrites a skill or command named inside a path written in prose", () => {
    expect(
      rewriteReferences(
        "see skills/swarm-orchestration/SKILL.md and commands/swarm/swarm-init.md",
        "agents/core/planner.md",
        index,
      ),
    ).toBe("see skills/xavier-swarm-orchestration/SKILL.md and commands/swarm/xavier-swarm-init.md");
  });

  test("item names come from the frontmatter for agents and from the folder or file for the rest", () => {
    expect(itemName("agents/goal/agent.md", "---\nname: sublinear-goal-planner\n---\n")).toBe("sublinear-goal-planner");
    expect(itemName("commands/swarm/swarm-init.md", "# x")).toBe("swarm-init");
    expect(itemName("skills/stream-chain/SKILL.md", "")).toBe("stream-chain");
    expect(itemName("skills/stream-chain/extra.md", "")).toBeUndefined();
    expect(itemName("agents/MIGRATION_SUMMARY.md", "")).toBeUndefined();
  });
});

describe("committed item names", () => {
  const committed = walkFiles(OUT_DIR);
  const itemFiles = committed.filter((rel) => /^(agents|commands|skills)\//.test(rel));

  test("every committed item path already carries the prefix, and documentation is untouched", () => {
    for (const rel of itemFiles) expect(vendoredPath(rel), rel).toBe(rel);
    expect(committed).toContain("agents/MIGRATION_SUMMARY.md");
    expect(committed.some((rel) => /^commands\/.*\/README\.md$/.test(rel))).toBe(true);
  });

  test("every committed agent, command and skill name starts with xavier-", () => {
    const named = itemFiles
      .map((rel) => itemName(rel, readFileSync(join(OUT_DIR, rel), "utf8")))
      .filter((name): name is string => Boolean(name));
    expect(named.length).toBeGreaterThan(250); // 107 agents, 153 commands and 38 skills at the pinned revision
    for (const name of named) expect(name.startsWith("xavier-"), name).toBe(true);
  });

  test("no committed name collides with an ai/shared agent or skill", () => {
    const shared = new Set<string>();
    const agentsDir = join(ROOT, "ai/shared/agents");
    for (const file of readdirSync(agentsDir).filter((file) => file.endsWith(".md"))) {
      const name = itemName(`agents/${file}`, readFileSync(join(agentsDir, file), "utf8"));
      if (name) shared.add(name);
      shared.add(file.replace(/\.md$/, ""));
    }
    const commandsDir = join(ROOT, "ai/shared/commands");
    for (const rel of walkFiles(commandsDir).filter((rel) => rel.endsWith(".md") && rel !== "index.md")) {
      const text = readFileSync(join(commandsDir, rel), "utf8");
      shared.add(posix.basename(rel, ".md"));
      const name = frontmatterName(text);
      if (name) shared.add(name);
    }
    for (const dir of readdirSync(join(ROOT, "ai/shared/skills"), { withFileTypes: true })) {
      if (dir.isDirectory()) shared.add(dir.name);
    }
    const vendored = itemFiles
      .map((rel) => itemName(rel, readFileSync(join(OUT_DIR, rel), "utf8")))
      .filter((name): name is string => Boolean(name));
    expect(vendored.filter((name) => shared.has(name))).toEqual([]);
  });

  test("every relative link inside the vendored item folders resolves, except upstream placeholders", () => {
    const placeholders = new Set([
      "link",
      "./shortcuts.md",
      "./templates.md",
      "docs/ADVANCED.md",
      "docs/API_REFERENCE.md",
      "docs/TROUBLESHOOTING.md",
      "docs/CONFIGURATION.md",
      "docs/CICD.md",
      "../../docs/sparc-methodology.md",
      "../../docs/swarm-patterns.md",
      "../memory-management/SKILL.md",
      "../related-skill-1/",
      "../related-skill-2/",
      "resources/examples/",
      "<project-root>/.claude/commands/analysis/bottleneck-detect.md",
      "<project-root>/.claude/commands/analysis/performance-report.md",
      "<project-root>/.claude/commands/analysis/performance-bottlenecks.md",
      "../verification/README.md",
    ]);
    const broken: string[] = [];
    for (const rel of itemFiles.filter((rel) => rel.endsWith(".md"))) {
      const text = readFileSync(join(OUT_DIR, rel), "utf8");
      for (const [, target] of text.matchAll(/\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g)) {
        if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("#") || target.startsWith("/")) continue;
        const path = target.split("#")[0];
        if (!path) continue;
        const resolved = posix.normalize(posix.join(posix.dirname(rel), path));
        if (resolved.startsWith("..")) continue;
        if (!existsSync(join(OUT_DIR, resolved)) && !placeholders.has(target)) broken.push(`${rel} -> ${target}`);
      }
    }
    expect(broken).toEqual([]);
  });

  test("every xavier- name that a vendored item cites in code, quotes or as a slash command resolves to a vendored item or file", () => {
    const managed = walkFiles(OUT_DIR).filter(
      (rel) => /^(agents|commands|skills|helpers)\//.test(rel) && rel.endsWith(".md"),
    );
    const known = new Set<string>();
    for (const rel of managed) {
      const text = readFileSync(join(OUT_DIR, rel), "utf8");
      known.add(posix.basename(rel, ".md"));
      const name = frontmatterName(text);
      if (name) known.add(name);
      const folder = /^skills\/([^/]+)\/SKILL\.md$/.exec(rel)?.[1];
      if (folder) known.add(folder);
    }
    const unresolved: string[] = [];
    for (const rel of managed) {
      const text = readFileSync(join(OUT_DIR, rel), "utf8");
      for (const match of text.matchAll(NAME_REFERENCE)) {
        const name = match[1] ?? match[2] ?? match[3];
        if (!known.has(name)) unresolved.push(`${rel} -> ${name}`);
      }
    }
    expect(unresolved).toEqual([]);
  });
});
