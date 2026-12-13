import fs from "node:fs";
import path from "node:path";
import os from "node:os";

function parseArgs(argv) {
  const out = {
    profile: "default",
    token: "",
    bridge: "http://127.0.0.1:7842",
    serverName: "discord-antigravity",
    configPath: path.join(os.homedir(), ".gemini", "config", "mcp_config.json"),
    exportOnly: false,
    uninstall: false,
    offline: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--profile" && argv[i + 1]) out.profile = argv[++i];
    else if (a === "--token" && argv[i + 1]) out.token = argv[++i];
    else if (a === "--bridge" && argv[i + 1]) out.bridge = argv[++i];
    else if (a === "--server-name" && argv[i + 1]) out.serverName = argv[++i];
    else if (a === "--config" && argv[i + 1]) out.configPath = argv[++i];
    else if (a === "--export-only") out.exportOnly = true;
    else if (a === "--uninstall") out.uninstall = true;
    else if (a === "--offline") out.offline = true;
  }
  return out;
}

const opts = parseArgs(process.argv.slice(2));
const mcpDir = path.dirname(path.resolve(process.argv[1]));
const serverEntry = path.join(mcpDir, "src", "server.ts");
const antExe = path.join(os.homedir(), ".ant", "bin", "ant.exe");
const command = fs.existsSync(antExe) ? antExe : "ant";

const entry = {
  command,
  args: [serverEntry],
  env: {
    DISCORD_MCP_BRIDGE_URL: opts.bridge,
    DISCORD_MCP_TOKEN: opts.token || "<PASTE_PROFILE_OR_GUEST_TOKEN>",
    DISCORD_MCP_PROFILE: opts.profile,
  },
};

if (opts.exportOnly) {
  console.log(
    JSON.stringify({ mcpServers: { [opts.serverName]: entry } }, null, 2)
  );
  process.exit(0);
}

if (!opts.uninstall && !opts.token) {
  console.error("Missing --token <TOKEN> (or pass --export-only / --uninstall).");
  process.exit(1);
}

if (!opts.uninstall && !opts.offline) {
  try {
    const res = await fetch(`${opts.bridge.replace(/\/+$/, "")}/api/v1/context`, {
      headers: { Authorization: `Bearer ${opts.token}` },
      signal: AbortSignal.timeout(2500),
    });
    if (!res.ok) {
      console.warn(`Warning: bridge check returned HTTP ${res.status}. Installing anyway.`);
    } else {
      console.log("Bridge token verified against running Discord-Antigravity bot.");
    }
  } catch {
    console.warn("Note: bridge is not running right now; installing config offline.");
  }
}

let existing = { mcpServers: {} };
if (fs.existsSync(opts.configPath)) {
  const raw = fs.readFileSync(opts.configPath, "utf8");
  existing = JSON.parse(raw);
  if (!existing.mcpServers || typeof existing.mcpServers !== "object") {
    existing.mcpServers = {};
  }
  const backupPath = `${opts.configPath}.bak-${Date.now()}`;
  fs.copyFileSync(opts.configPath, backupPath);
  console.log(`Backed up existing mcp_config.json -> ${backupPath}`);
} else {
  fs.mkdirSync(path.dirname(opts.configPath), { recursive: true });
}

if (opts.uninstall) {
  delete existing.mcpServers[opts.serverName];
  fs.writeFileSync(opts.configPath, JSON.stringify(existing, null, 2) + "\n", "utf8");
  console.log(`Removed '${opts.serverName}' from ${opts.configPath}`);
  process.exit(0);
}

existing.mcpServers[opts.serverName] = entry;
fs.writeFileSync(opts.configPath, JSON.stringify(existing, null, 2) + "\n", "utf8");
console.log(`Installed '${opts.serverName}' (profile: ${opts.profile}) -> ${opts.configPath}`);
console.log("Restart or open a new Antigravity chat to load the MCP server.");
