// Pings the user on Discord when an agent finishes a long turn.
//
// Settings come only from the .env in the Vibemaxxer repository. ANT loads the .env of the
// folder it runs in into process.env, so another project could otherwise redirect the ping.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const WEBHOOK = /^https:\/\/discord\.com\/api\/webhooks\/\d+\/[\w-]+$/;
const DEFAULT_PING_AFTER_SECS = 120;
const SEND_TIMEOUT_MS = 2000; // Antigravity ends the hook after 4 s.
const REASONS = {
  NO_TOOL_CALL: "finished",
  ERROR: "stopped with an error",
  MAX_INVOCATIONS: "reached its step limit",
};

function parseEnv(text) {
  const values = {};
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(/^\s*(\w+)\s*=\s*(.*?)\s*$/);
    if (m) values[m[1]] = m[2].replace(/^(["'])(.*)\1$/, "$2");
  }
  return values;
}

/** Reads the settings. `problem` says why pings are off; it never contains a value from .env. */
export function readPingSettings(home = os.homedir()) {
  let env;
  try {
    const { repo } = JSON.parse(fs.readFileSync(path.join(home, ".vibemaxxer", "source.json"), "utf8"));
    env = parseEnv(fs.readFileSync(path.join(repo, ".env"), "utf8"));
  } catch {
    return { problem: "no .env found in the Vibemaxxer repository" };
  }
  const url = env.VIBEMAXXER_DISCORD_WEBHOOK_URL || "";
  const userId = env.VIBEMAXXER_DISCORD_USER_ID || "";
  if (!url) return { problem: "VIBEMAXXER_DISCORD_WEBHOOK_URL is empty in .env" };
  if (!WEBHOOK.test(url)) return { problem: "VIBEMAXXER_DISCORD_WEBHOOK_URL is not a https://discord.com/api/webhooks/... address" };
  if (userId && !/^\d{15,22}$/.test(userId)) return { problem: "VIBEMAXXER_DISCORD_USER_ID is not a Discord user ID (a long number)" };
  const after = Number(env.VIBEMAXXER_PING_AFTER_SECS);
  return { url, userId, afterSecs: after > 0 ? after : DEFAULT_PING_AFTER_SECS };
}

/** Sends `text`, mentioning only the configured user. Returns null, or why it failed. */
export async function sendPing(settings, text, fetchFn = fetch) {
  const { url, userId } = settings;
  try {
    const res = await fetchFn(url, {
      method: "POST",
      headers: { "Content-Type": "application/json", "User-Agent": "Vibemaxxer/1.0" },
      body: JSON.stringify({
        content: `${userId ? `<@${userId}> ` : ""}${text}`.slice(0, 1900),
        allowed_mentions: { parse: [], users: userId ? [userId] : [] },
      }),
      signal: AbortSignal.timeout(SEND_TIMEOUT_MS),
    });
    return res.ok ? null : `Discord answered ${res.status}`;
  } catch {
    // The error text could contain the webhook address, which is a secret.
    return "could not reach Discord";
  }
}

function formatDuration(secs) {
  const mins = Math.round(secs / 60);
  if (mins < 1) return `${Math.round(secs)} s`;
  return mins < 60 ? `${mins} min` : `${Math.floor(mins / 60)} h ${mins % 60} min`;
}

/** Only the folder's name is sent, without characters that Discord would format. */
function projectName(folder) {
  return path.basename(String(folder || "").replace(/\\/g, "/")).replace(/[^\p{L}\p{N} ._()-]/gu, "").replace(/_/g, "\\_");
}

export function pingText({ agent = "Antigravity", folder, secs, reason = "NO_TOOL_CALL" }) {
  const project = projectName(folder);
  return `${agent} ${REASONS[reason]}${project ? ` in **${project}**` : ""} after ${formatDuration(secs)}`;
}

/** Starts a timer when a turn begins; when a long one ends, sends the ping. */
export async function handle(payload, { settings = readPingSettings, fetchFn = fetch } = {}) {
  const id = String(payload?.conversationId || "default").replace(/[^a-zA-Z0-9_-]/g, "_");
  const timer = path.join(os.tmpdir(), "vibemaxxer-pings", `${id}.json`);
  const folder = payload?.workspacePaths?.[0] || payload?.cwd || "";

  if (payload?.hookEventName === "PreInvocation") {
    // Antigravity reports every step of a turn. Claude Code reports a new prompt, and says
    // nothing when the user interrupts, so there an existing timer is a leftover.
    if (!payload.newTurn && fs.existsSync(timer)) return;
    fs.mkdirSync(path.dirname(timer), { recursive: true });
    fs.writeFileSync(timer, JSON.stringify({ startedAtMs: Date.now(), folder }));
    return;
  }
  if (payload?.hookEventName !== "Stop" || !fs.existsSync(timer)) return;

  const started = fs.readFileSync(timer, "utf8");
  fs.unlinkSync(timer);
  const { startedAtMs, folder: startFolder } = JSON.parse(started);
  const reason = payload.terminationReason || "NO_TOOL_CALL";
  if (!REASONS[reason]) return;
  const config = settings();
  const secs = (Date.now() - startedAtMs) / 1000;
  if (config.problem || !(secs >= config.afterSecs)) return;
  await sendPing(config, pingText({ agent: payload.agent, folder: startFolder || folder, secs, reason }), fetchFn);
}

if (path.basename(process.argv[1] || "").toLowerCase() === "long-work-ping.mjs") {
  try {
    const raw = fs.readFileSync(0, "utf8").trim();
    if (raw) await handle(JSON.parse(raw));
  } catch {
    // A failed ping must never disturb the agent.
  }
  process.stdout.write("{}\n");
}
