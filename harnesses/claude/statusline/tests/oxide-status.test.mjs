/**
 * Oxide badge and fact line: one place that turns shell and RTK facts into the labels shared by the
 * --facts line and the Codex footer.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { oxideBadge, factsLine } from "../lib/oxide-status.mjs";

describe("oxide badge", () => {
  test("a release shows as oxide <release>, green", () => {
    assert.deepEqual(oxideBadge({ kind: "oxide", release: "be9d8e64" }), { text: "oxide be9d8e64", level: "success" });
    assert.deepEqual(oxideBadge({ kind: "oxide" }), { text: "oxide", level: "success" });
  });

  test("a configured path that is gone while Oxide is installed is stale, yellow", () => {
    assert.deepEqual(oxideBadge({ kind: "stale" }), { text: "oxide stale · restart", level: "warning" });
  });

  test("no Oxide at all is MISSING, red", () => {
    assert.deepEqual(oxideBadge({ kind: "missing" }), { text: "oxide MISSING", level: "danger" });
  });

  test("a non-Oxide shell or no shell fact shows no oxide badge", () => {
    assert.equal(oxideBadge({ kind: "other" }), undefined);
    assert.equal(oxideBadge(undefined), undefined);
  });
});

describe("facts line", () => {
  test("oxide and rtk joined by the separator, plain when color is off", () => {
    const line = factsLine({ shell: { kind: "oxide", release: "be9d8e64" }, rtk: { saved: 241000, pct: 23.4 } }, { color: false });
    assert.equal(line, "oxide be9d8e64 │ rtk ⇣241k 23%");
  });

  test("a missing RTK fact leaves only the oxide part", () => {
    assert.equal(factsLine({ shell: { kind: "missing" } }, { color: false }), "oxide MISSING");
  });

  test("nothing known still gives a line that says so", () => {
    assert.equal(factsLine({}, { color: false }), "oxide unknown");
  });

  test("color wraps the oxide badge in its level color", () => {
    const line = factsLine({ shell: { kind: "stale" } }, { color: true });
    assert.equal(line, "\x1b[33moxide stale · restart\x1b[0m");
  });
});
