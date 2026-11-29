/** Verify compaction snapshots survive the event boundary and are scoped by session and harness. */
import { test, expect } from "bun:test";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { check as save } from "../../ai/shared/hooks/checks/compact-snapshot.mjs";
import { check as restore } from "../../ai/shared/hooks/checks/compact-restore.mjs";
import { snapshotDirectory, snapshotName } from "../../ai/shared/hooks/compact-state.mjs";

test("snapshot persists and restores only the same session and working directory", () => {
  const home = mkdtempSync(join(tmpdir(), "compact-state-"));
  const previous = process.env.CODEX_HOME;
  process.env.CODEX_HOME = home;
  try {
    const cwd = process.cwd();
    const base = { session_id: "../unsafe", cwd, transcript_path: "transcript" };
    expect(save({ ...base, hook_event_name: "PreCompact", trigger: "manual" }, { harness: "codex" })).toBeNull();
    const path = join(snapshotDirectory("codex"), snapshotName(base.session_id)!);
    const saved = JSON.parse(readFileSync(path, "utf8"));
    expect(saved.session_id).toBe(base.session_id);
    expect(saved.dirty_files.length).toBeLessThanOrEqual(100);
    const event = { ...base, hook_event_name: "SessionStart", source: "compact" };
    expect(restore(event, { harness: "codex" })?.context).toContain("Pre-compaction Git snapshot");
    expect(restore({ ...event, cwd: home }, { harness: "codex" })).toBeNull();
    expect(restore({ ...event, session_id: "other" }, { harness: "codex" })).toBeNull();
    expect(restore({ ...event, source: "startup" }, { harness: "codex" })).toBeNull();
  } finally {
    if (previous === undefined) delete process.env.CODEX_HOME; else process.env.CODEX_HOME = previous;
    rmSync(home, { recursive: true, force: true });
  }
});
