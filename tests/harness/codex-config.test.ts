/** Validate the portable Codex configuration against its pinned upstream schema. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import Ajv from "ajv";
import { CODEX_CONFIG, SCHEMAS_DIR, readJson } from "../../scripts/harness/lib.ts";

const schema = readJson(join(SCHEMAS_DIR, "codex-config.schema.json"));
// Rust-specific numeric format annotations are not JSON Schema assertions. The schema's
// ordinary integer bounds still apply; Ajv does not understand these upstream annotations.
const validate = new Ajv({ strict: false, allErrors: true, validateFormats: false }).compile(schema);
const config = Bun.TOML.parse(readFileSync(CODEX_CONFIG, "utf8"));

describe("Codex config schema", () => {
  test("the checked-in configuration validates", () => {
    expect(validate(config) ? [] : validate.errors).toEqual([]);
  });

  test("rejects unknown configuration keys", () => {
    expect(validate({ ...config, nonexistent_config_key: true })).toBe(false);
  });
});
