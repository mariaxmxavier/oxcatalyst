/**
 * Facts adapter tests: git in a throwaway repository, RTK through an injected exec and a temp
 * cache file, and the rule that gatherFacts never throws.
 */
import { test, describe, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gatherFacts } from "../facts.mjs";
import { readGitFacts } from "../lib/git.mjs";
import { parseGain, readRtkFacts, RTK_CACHE_TTL_MS } from "../lib/rtk.mjs";

const GAIN = JSON.stringify({ summary: { total_saved: 241000, avg_savings_pct: 23.4, total_commands: 12 } });

/** A fake exec: `handlers[file]` gives the stdout, or throws when it is an Error. Records calls. */
function fakeExec(handlers) {
  const calls = [];
  const exec = async (file, args, options) => {
    calls.push({ file, args, options });
    const handler = handlers[file];
    if (handler instanceof Error) throw handler;
    if (typeof handler === "function") return handler(args, options);
    if (handler === undefined) throw new Error(`no fake for ${file}`);
    return handler;
  };
  return { exec, calls };
}

let scratch;
let repo;

function git(cwd, args) {
  return execFileSync("git", ["-C", cwd, ...args], { encoding: "utf8", windowsHide: true }).trim();
}

before(() => {
  scratch = mkdtempSync(join(tmpdir(), "statusline-facts-"));
  repo = join(scratch, "repo");
  execFileSync("git", ["init", "-q", "-b", "main", repo], { windowsHide: true });
  writeFileSync(join(repo, "a.txt"), "one\ntwo\n");
  git(repo, ["add", "a.txt"]);
  git(repo, ["-c", "user.name=test", "-c", "user.email=test@example.invalid", "commit", "-q", "-m", "init"]);
  writeFileSync(join(repo, "a.txt"), "one\nthree\nfour\n");
  git(repo, ["remote", "add", "origin", "git@github.com:acme/widgets.git"]);
});

after(() => {
  rmSync(scratch, { recursive: true, force: true });
});

describe("readGitFacts", () => {
  test("reads branch, origin URL and diff totals from a real repository", async () => {
    const facts = await readGitFacts(repo, { timeoutMs: 5000 });
    assert.deepEqual(facts, {
      branch: "main",
      remoteUrl: "git@github.com:acme/widgets.git",
      diff: { added: 2, removed: 1 },
    });
  });

  test("a folder outside any repository gives undefined", async () => {
    const plain = join(scratch, "plain");
    writeFileSync(join(scratch, "marker.txt"), "x");
    const { exec } = fakeExec({ git: new Error("not a repository") });
    assert.equal(await readGitFacts(plain, { exec }), undefined);
  });

  test("a detached HEAD falls back to the short sha", async () => {
    const { exec } = fakeExec({
      git: (args) => {
        if (args.includes("branch")) return "\n";
        if (args.includes("rev-parse")) return "abc1234\n";
        if (args.includes("--numstat")) return "";
        throw new Error("no remote");
      },
    });
    const facts = await readGitFacts("/fake/repo", { exec });
    assert.equal(facts.branch, "@abc1234");
    assert.equal(facts.remoteUrl, undefined);
    assert.deepEqual(facts.diff, { added: 0, removed: 0 });
  });

  test("git runs with optional locks off and prompts off", async () => {
    const { exec, calls } = fakeExec({ git: "main\n" });
    await readGitFacts("/fake/repo", { exec, timeoutMs: 300 });
    assert.ok(calls.length > 0);
    for (const call of calls) {
      assert.equal(call.options.env.GIT_OPTIONAL_LOCKS, "0");
      assert.equal(call.options.env.GIT_TERMINAL_PROMPT, "0");
      assert.equal(call.options.timeout, 300);
      assert.equal(call.args[0], "-C");
      assert.equal(call.args[1], "/fake/repo");
    }
  });
});

describe("parseGain", () => {
  test("reads total_saved and avg_savings_pct from the summary", () => {
    assert.deepEqual(parseGain(GAIN), { saved: 241000, pct: 23.4 });
  });

  test("bad JSON, a missing summary or non-numeric fields give undefined", () => {
    assert.equal(parseGain("not json"), undefined);
    assert.equal(parseGain("{}"), undefined);
    assert.equal(parseGain('{"summary":{"total_saved":"5","avg_savings_pct":1}}'), undefined);
  });
});

describe("readRtkFacts", () => {
  test("runs OXIDE_RTK_PATH with gain -f json and parses the result", async () => {
    const cacheFile = join(scratch, "rtk-a.json");
    const { exec, calls } = fakeExec({ "C:/oxide/rtk.exe": GAIN });
    const rtk = await readRtkFacts({
      env: { OXIDE_RTK_PATH: "C:/oxide/rtk.exe" },
      exec,
      cacheFile,
      now: 1000,
    });
    assert.deepEqual(rtk, { saved: 241000, pct: 23.4 });
    assert.equal(calls[0].file, "C:/oxide/rtk.exe");
    assert.deepEqual(calls[0].args, ["gain", "-f", "json"]);
    assert.ok(calls[0].options.timeout <= 800);
  });

  test("without OXIDE_RTK_PATH it falls back to rtk on PATH", async () => {
    const { exec, calls } = fakeExec({ rtk: GAIN });
    await readRtkFacts({ env: {}, exec, cacheFile: join(scratch, "rtk-b.json"), now: 1 });
    assert.equal(calls[0].file, "rtk");
  });

  test("a success is cached for 60 seconds, then refreshed", async () => {
    const cacheFile = join(scratch, "rtk-c.json");
    const { exec, calls } = fakeExec({ rtk: GAIN });
    const env = {};
    await readRtkFacts({ env, exec, cacheFile, now: 10_000 });
    await readRtkFacts({ env, exec, cacheFile, now: 10_000 + RTK_CACHE_TTL_MS - 1 });
    assert.equal(calls.length, 1, "second call inside the TTL reads the cache");
    const again = await readRtkFacts({ env, exec, cacheFile, now: 10_000 + RTK_CACHE_TTL_MS });
    assert.equal(calls.length, 2, "after the TTL the executable runs again");
    assert.deepEqual(again, { saved: 241000, pct: 23.4 });
  });

  test("a failure is cached too, so a missing RTK does not run every refresh", async () => {
    const cacheFile = join(scratch, "rtk-d.json");
    const { exec, calls } = fakeExec({ rtk: new Error("ENOENT") });
    const first = await readRtkFacts({ env: {}, exec, cacheFile, now: 5000 });
    const second = await readRtkFacts({ env: {}, exec, cacheFile, now: 6000 });
    assert.equal(first, undefined);
    assert.equal(second, undefined);
    assert.equal(calls.length, 1);
  });

  test("a cache entry for another executable is never served", async () => {
    const cacheFile = join(scratch, "rtk-f.json");
    const first = fakeExec({ "C:/one/rtk.exe": GAIN });
    await readRtkFacts({ env: { OXIDE_RTK_PATH: "C:/one/rtk.exe" }, exec: first.exec, cacheFile, now: 1000 });
    const second = fakeExec({ "C:/two/rtk.exe": new Error("ENOENT") });
    const rtk = await readRtkFacts({ env: { OXIDE_RTK_PATH: "C:/two/rtk.exe" }, exec: second.exec, cacheFile, now: 2000 });
    assert.equal(rtk, undefined, "the other binary's cached success is not reused");
    assert.equal(second.calls.length, 1, "the second binary actually ran");
  });

  test("a corrupt cache file is ignored", async () => {
    const cacheFile = join(scratch, "rtk-e.json");
    writeFileSync(cacheFile, "{broken");
    const { exec, calls } = fakeExec({ rtk: GAIN });
    const rtk = await readRtkFacts({ env: {}, exec, cacheFile, now: 1 });
    assert.equal(calls.length, 1);
    assert.deepEqual(rtk, { saved: 241000, pct: 23.4 });
    assert.ok(existsSync(cacheFile));
  });
});

describe("gatherFacts", () => {
  test("returns git and rtk facts side by side", async () => {
    const { exec } = fakeExec({
      git: (args) => {
        if (args.includes("branch")) return "dev\n";
        if (args.includes("--numstat")) return "1\t0\tx.txt\n";
        return "";
      },
      rtk: GAIN,
    });
    const facts = await gatherFacts("/fake/repo", {
      timeoutMs: 500,
      env: {},
      exec,
      cacheFile: join(scratch, "gather-a.json"),
      now: 1,
    });
    assert.equal(facts.git.branch, "dev");
    assert.deepEqual(facts.git.diff, { added: 1, removed: 0 });
    assert.deepEqual(facts.rtk, { saved: 241000, pct: 23.4 });
  });

  test("every failing adapter becomes a missing fact", async () => {
    const { exec } = fakeExec({ git: new Error("no git"), rtk: new Error("no rtk") });
    const facts = await gatherFacts("/nowhere", { env: {}, exec, cacheFile: join(scratch, "gather-b.json"), now: 1 });
    assert.deepEqual(facts, {});
  });

  test("an undefined cwd does not throw", async () => {
    const { exec } = fakeExec({ rtk: new Error("no rtk") });
    const facts = await gatherFacts(undefined, { env: {}, exec, cacheFile: join(scratch, "gather-c.json"), now: 1 });
    assert.deepEqual(facts, {});
  });

  test("a real repository and a missing RTK give git facts only", async () => {
    const facts = await gatherFacts(repo, {
      timeoutMs: 5000,
      env: { OXIDE_RTK_PATH: join(scratch, "no-such-rtk.exe") },
      cacheFile: join(scratch, "gather-d.json"),
      now: 1,
    });
    assert.equal(facts.git.branch, "main");
    assert.equal(facts.rtk, undefined);
  });
});

describe("shell facts", () => {
  const OXIDE = "C:\\Users\\dudax\\.oxide\\releases\\oxide-90e8382eb625a141\\bin\\bash.exe";

  test("CLAUDE_CODE_GIT_BASH_PATH under .oxide/releases is reported as oxide with its release", async () => {
    const { exec } = fakeExec({ git: new Error("x"), rtk: new Error("x") });
    const facts = await gatherFacts("/x", { env: { CLAUDE_CODE_GIT_BASH_PATH: OXIDE }, exists: () => true, exec, cacheFile: join(scratch, "sh-a.json"), now: 1 });
    assert.deepEqual(facts.shell, { kind: "oxide", release: "oxide-90e8382eb625a141" });
  });

  test("another bash is reported as other, and no variable omits the fact", async () => {
    const { exec } = fakeExec({ git: new Error("x"), rtk: new Error("x") });
    const other = await gatherFacts("/x", { env: { CLAUDE_CODE_GIT_BASH_PATH: "C:\\Program Files\\Git\\bin\\bash.exe" }, exists: () => true, exec, cacheFile: join(scratch, "sh-b.json"), now: 1 });
    assert.deepEqual(other.shell, { kind: "other" });
    const none = await gatherFacts("/x", { env: {}, exec, cacheFile: join(scratch, "sh-c.json"), now: 1 });
    assert.equal(none.shell, undefined);
  });

  test("the stable oxide launcher is oxide, and a configured path that does not exist is missing", async () => {
    const { exec } = fakeExec({ git: new Error("x"), rtk: new Error("x") });
    const stable = "C:\\Users\\dudax\\.oxide\\oxide\\bash.exe";
    const ok = await gatherFacts("/x", { env: { CLAUDE_CODE_GIT_BASH_PATH: stable }, exists: () => true, exec, cacheFile: join(scratch, "sh-f.json"), now: 1, home: scratch });
    assert.deepEqual(ok.shell, { kind: "oxide" });
    const gone = await gatherFacts("/x", { env: { CLAUDE_CODE_GIT_BASH_PATH: OXIDE }, exists: () => false, exec, cacheFile: join(scratch, "sh-g.json"), now: 1, home: scratch });
    assert.deepEqual(gone.shell, { kind: "missing" });
  });

  test("a deleted release path with an Oxide install present is stale, with none it is missing", async () => {
    const { exec } = fakeExec({ git: new Error("x"), rtk: new Error("x") });
    const home = "C:\\Users\\dudax";
    const env = { CLAUDE_CODE_GIT_BASH_PATH: OXIDE };
    const installJson = JSON.stringify({ schema: 1, active: { id: "oxide-be9d8e6418f3120c" } });
    const present = new Set([`${home}\\.oxide\\releases\\oxide-be9d8e6418f3120c\\bin\\bash.exe`.replaceAll("\\", "/")]);
    const exists = (p) => present.has(String(p).replaceAll("\\", "/"));
    const readText = () => installJson;
    const active = await gatherFacts("/x", { env, exists, home, readText, exec, cacheFile: join(scratch, "sh-h.json"), now: 1 });
    assert.deepEqual(active.shell, { kind: "stale" });
    present.clear();
    present.add(`${home}\\.oxide\\oxide\\bash.exe`.replaceAll("\\", "/"));
    const stable = await gatherFacts("/x", { env, exists, home, readText: () => { throw new Error("no install.json"); }, exec, cacheFile: join(scratch, "sh-i.json"), now: 1 });
    assert.deepEqual(stable.shell, { kind: "stale" });
    present.clear();
    const none = await gatherFacts("/x", { env, exists, home, readText, exec, cacheFile: join(scratch, "sh-j.json"), now: 1 });
    assert.deepEqual(none.shell, { kind: "missing" });
  });

  test("tool counts come from the per-session state file the PostToolUse hook writes", async () => {
    const { exec } = fakeExec({ git: new Error("x"), rtk: new Error("x") });
    writeFileSync(join(scratch, "oxcatalyst-shell-usage-sess1.json"), JSON.stringify({ bash: 2, powershell: 1 }));
    const facts = await gatherFacts("/x", { env: {}, exec, cacheFile: join(scratch, "sh-d.json"), now: 1, sessionId: "sess1", stateDir: scratch });
    assert.deepEqual(facts.tools, { bash: 2, powershell: 1 });
    const missing = await gatherFacts("/x", { env: {}, exec, cacheFile: join(scratch, "sh-e.json"), now: 1, sessionId: "nope", stateDir: scratch });
    assert.equal(missing.tools, undefined);
  });
});

describe("rtk cache", () => {
  test("the cache lives 10 seconds so the number follows new savings", () => {
    assert.equal(RTK_CACHE_TTL_MS, 10_000);
  });
});
