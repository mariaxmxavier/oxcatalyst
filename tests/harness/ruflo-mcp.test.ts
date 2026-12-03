/** Check the shared Ruflo MCP launcher and its wiring into Claude Code and Codex. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { CODEX_DIR, readJson } from "../../scripts/harness/lib.ts";
import { RUFLO_VERSION, rufloCommand } from "../../ai/shared/mcp/ruflo/start.mjs";

const ROOT = join(import.meta.dir, "../..");
const MCP_DIR = join(ROOT, "ai/shared/mcp/ruflo");

describe("Ruflo MCP launcher", () => {
  test("uses the pinned npm release, through the shell only on Windows", () => {
    const args = ["-y", `ruflo@${RUFLO_VERSION}`, "mcp", "start"];
<<<<<<< HEAD
    expect(rufloCommand("win32")).toEqual({ command: `npx ${args.join(" ")}`, args: [], shell: true });
    expect(rufloCommand("linux")).toEqual({ command: "npx", args, shell: false });
    expect(RUFLO_VERSION).toMatch(/^\d+\.\d+\.\d+$/);
  });

=======
    // On Windows the whole command goes to the shell as one string: args with shell set trigger DEP0190.
    expect(rufloCommand({}, "win32")).toEqual({
      command: `npx -y ruflo@${RUFLO_VERSION} mcp start`,
      args: [],
      shell: true,
    });
    expect(rufloCommand({}, "linux")).toEqual({ command: "npx", args, shell: false });
    expect(RUFLO_VERSION).toMatch(/^\d+\.\d+\.\d+$/);
  });

  test("prefers the Xavier-bundled Ruflo CLI without a shell", () => {
    const cmd = rufloCommand({ XAVIER_RUFLO_CLI: "/opt/xavier/ruflo/cli.js" }, "win32");
    expect(cmd).toEqual({ command: process.execPath, args: ["/opt/xavier/ruflo/cli.js", "mcp", "start"], shell: false });
  });
>>>>>>> xavier/a-assets
});

describe("Ruflo MCP wiring", () => {
  test("Claude plugin runs start.mjs from its plugin root", () => {
    const mcp = readJson(join(MCP_DIR, ".mcp.json")) as any;
    expect(mcp.mcpServers.ruflo).toEqual({ command: "node", args: ["${CLAUDE_PLUGIN_ROOT}/start.mjs"] });
    expect((readJson(join(MCP_DIR, ".claude-plugin/plugin.json")) as any).name).toBe("ruflo-mcp");
  });

  test("Codex config starts the linked launcher", () => {
    const config = Bun.TOML.parse(readFileSync(join(CODEX_DIR, "config.toml"), "utf8")) as any;
    const server = config.mcp_servers.ruflo;
    expect(server.command).toBe("node");
    expect(server.args[1]).toContain('"mcp/ruflo/start.mjs"');
    expect(server.args[1]).toContain("m.main()");
    expect(readFileSync(join(CODEX_DIR, "harness.toml"), "utf8")).toContain('name = "mcp/ruflo"');
  });
});
