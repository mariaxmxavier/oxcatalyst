/**
 * Stdin parsing tests: parseInput is the pure half of the stdin adapter.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { parseInput } from "../lib/stdin.mjs";

describe("parseInput", () => {
  test("parses a JSON object", () => {
    assert.deepEqual(parseInput('{"a":1,"b":{"c":true}}'), { a: 1, b: { c: true } });
  });

  test("strips a leading UTF-8 BOM", () => {
    assert.deepEqual(parseInput("﻿{\"session_id\":\"x\"}"), { session_id: "x" });
    assert.deepEqual(parseInput("﻿{}"), {});
  });

  test("arrays are not objects", () => {
    assert.equal(parseInput("[1,2]"), undefined);
    assert.equal(parseInput("[]"), undefined);
  });

  test("scalars and null are not objects", () => {
    assert.equal(parseInput("null"), undefined);
    assert.equal(parseInput("42"), undefined);
    assert.equal(parseInput('"text"'), undefined);
  });

  test("garbage, empty and missing input give undefined", () => {
    assert.equal(parseInput("not json"), undefined);
    assert.equal(parseInput("{"), undefined);
    assert.equal(parseInput(""), undefined);
    assert.equal(parseInput("   "), undefined);
    assert.equal(parseInput(undefined), undefined);
    assert.equal(parseInput(null), undefined);
  });
});
