import assert from "node:assert/strict";
import { spawn, execSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const antExe = path.join(os.homedir(), ".ant", "bin", "ant.exe");
const mcpDir = path.resolve(path.dirname(process.argv[1]), "..");

// 1. Test install.mjs --export-only
const exportedRaw = execSync(
  `"${antExe}" "${path.join(mcpDir, "install.mjs")}" --profile alice --token test_tok_123 --export-only`,
  { encoding: "utf8" }
);
const exported = JSON.parse(exportedRaw);
assert.equal(exported.mcpServers["discord-antigravity"].env.DISCORD_MCP_PROFILE, "alice");
assert.equal(exported.mcpServers["discord-antigravity"].env.DISCORD_MCP_TOKEN, "test_tok_123");

// 2. Test install.mjs preserves existing mcp_config.json entries in a temp file
const tmpCfg = path.join(os.tmpdir(), `mcp_cfg_test_${Date.now()}.json`);
fs.writeFileSync(
  tmpCfg,
  JSON.stringify({ mcpServers: { existingServer: { command: "echo", args: ["ok"] } } }),
  "utf8"
);
execSync(
  `"${antExe}" "${path.join(mcpDir, "install.mjs")}" --profile default --token tok_default --offline --config "${tmpCfg}"`,
  { encoding: "utf8" }
);
const merged = JSON.parse(fs.readFileSync(tmpCfg, "utf8"));
assert.ok(merged.mcpServers.existingServer, "Existing MCP server must be preserved");
assert.equal(merged.mcpServers["discord-antigravity"].env.DISCORD_MCP_PROFILE, "default");
fs.rmSync(tmpCfg, { force: true });
for (const f of fs.readdirSync(os.tmpdir())) {
  if (f.startsWith(path.basename(tmpCfg) + ".bak-")) {
    fs.rmSync(path.join(os.tmpdir(), f), { force: true });
  }
}

// 3. Test stdio JSON-RPC 2.0 MCP server (initialize + tools/list)
await new Promise((resolve, reject) => {
  const proc = spawn(antExe, [path.join(mcpDir, "src", "server.ts")], {
    stdio: ["pipe", "pipe", "pipe"],
    env: { ...process.env, DISCORD_MCP_TOKEN: "test_token" },
  });

  const responses = [];
  let buf = "";
  const timer = setTimeout(() => {
    proc.kill();
    reject(new Error("MCP server test timed out"));
  }, 5000);

  proc.stdout.on("data", (chunk) => {
    buf += chunk.toString("utf8");
    let idx;
    while ((idx = buf.indexOf("\n")) !== -1) {
      const line = buf.slice(0, idx).trim();
      buf = buf.slice(idx + 1);
      if (!line) continue;
      responses.push(JSON.parse(line));
      if (responses.length === 2) {
        clearTimeout(timer);
        proc.kill();
        assert.equal(responses[0].id, 1);
        assert.equal(responses[0].result.serverInfo.name, "discord-antigravity-mcp");
        assert.equal(responses[1].id, 2);
        const toolNames = responses[1].result.tools.map((t) => t.name);
        assert.ok(toolNames.includes("get_mcp_context"));
        assert.ok(toolNames.includes("complete_task"));
        assert.ok(toolNames.includes("discord_notify_user"));
        resolve();
      }
    }
  });

  proc.stderr.on("data", (d) => {
    // surface unexpected stderr only on error
    const txt = d.toString("utf8").trim();
    if (txt) console.error("[MCP stderr]", txt);
  });

  proc.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: {} }) + "\n");
  proc.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/list", params: {} }) + "\n");
});

console.log("MCP_TESTS_PASSED: 3/3");
