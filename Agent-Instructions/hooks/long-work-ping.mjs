import fs from "node:fs";
import path from "node:path";
import os from "node:os";

function emit(obj) {
  process.stdout.write(JSON.stringify(obj) + "\n");
}

function readThresholdSecs() {
  const envVal = Number(process.env.LONG_WORK_THRESHOLD_SECS);
  if (Number.isFinite(envVal) && envVal > 0) return envVal;

  const policyCandidates = [
    path.join(os.homedir(), "Downloads", "Vibecode-QOL", "Discord-Antigravity-MCP", "discord-bot", "access-policy.toml"),
  ];
  for (const p of policyCandidates) {
    try {
      if (fs.existsSync(p)) {
        const raw = fs.readFileSync(p, "utf8");
        const m = raw.match(/^\s*long_work_threshold_secs\s*=\s*(\d+)/m);
        if (m) {
          const parsed = Number(m[1]);
          if (Number.isFinite(parsed) && parsed > 0) return parsed;
        }
      }
    } catch {
      // fallback to default
    }
  }
  return 120;
}

function readBridgeUrl() {
  const envUrl = process.env.DISCORD_MCP_BRIDGE_URL;
  if (envUrl) return envUrl.replace(/\/+$/, "");

  const policyPath = path.join(
    os.homedir(),
    "Downloads",
    "Vibecode-QOL",
    "Discord-Antigravity-MCP",
    "discord-bot",
    "access-policy.toml"
  );
  try {
    if (fs.existsSync(policyPath)) {
      const raw = fs.readFileSync(policyPath, "utf8");
      const m = raw.match(/^\s*bridge_bind\s*=\s*"([^"]+)"/m);
      if (m && m[1]) return `http://${m[1].trim()}`;
    }
  } catch {
    // fallback
  }
  return "http://127.0.0.1:7842";
}

// Starts the timer when a turn begins and pings the local Discord bridge when a long one ends.
export async function handle(payload) {
  const event = payload?.hookEventName || "";
  const convId = String(payload?.conversationId || "default").replace(/[^a-zA-Z0-9_-]/g, "_");
  const timerDir = path.join(os.tmpdir(), "antigravity-longwork");
  const timerFile = path.join(timerDir, `${convId}.json`);

  if (event === "PreInvocation") {
    if (!fs.existsSync(timerFile)) {
      fs.mkdirSync(timerDir, { recursive: true });
      fs.writeFileSync(
        timerFile,
        JSON.stringify({
          startedAtMs: Date.now(),
          workspace: payload?.workspacePaths?.[0] || payload?.cwd || "",
        }),
        "utf8"
      );
    }
    return;
  }

  if (event === "Stop") {
    let startedAtMs = 0;
    let workspace = payload?.workspacePaths?.[0] || payload?.cwd || "";
    if (fs.existsSync(timerFile)) {
      try {
        const saved = JSON.parse(fs.readFileSync(timerFile, "utf8"));
        startedAtMs = Number(saved.startedAtMs || 0);
        if (saved.workspace) workspace = saved.workspace;
      } catch {
        // ignore
      }
      try {
        fs.unlinkSync(timerFile);
      } catch {
        // ignore
      }
    }

    const reason = String(payload?.terminationReason || "NO_TOOL_CALL");
    const shouldCheckReason =
      reason === "NO_TOOL_CALL" || reason === "ERROR" || reason === "MAX_INVOCATIONS";

    if (startedAtMs > 0 && shouldCheckReason) {
      const elapsedSecs = Math.floor((Date.now() - startedAtMs) / 1000);
      const threshold = readThresholdSecs();
      if (elapsedSecs >= threshold) {
        const bridgeUrl = readBridgeUrl();
        try {
          await fetch(`${bridgeUrl}/api/v1/notify`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              conversationId: payload?.conversationId || null,
              workspace,
              elapsedSecs,
              terminationReason: reason,
              source: "stop_hook",
            }),
            signal: AbortSignal.timeout(1500),
          });
        } catch {
          // Bot offline; fail silently so agent Stop is never delayed/blocked
        }
      }
    }
    return;
  }
}

async function main() {
  try {
    const raw = fs.readFileSync(0, "utf8").trim();
    if (raw) await handle(JSON.parse(raw));
  } catch {
    // A failed ping must never disturb the agent.
  }
  emit({});
}

if (path.basename(process.argv[1] || "").toLowerCase() === "long-work-ping.mjs") await main();
