// Claude Code <-> Antigravity hook adapter.
//
// Claude Code sends a different JSON payload to hooks than Antigravity does.
// Instead of forking the hook logic (which would drift), this
// adapter translates the Claude Code payload into the Antigravity shape, runs
// the ORIGINAL hook from Agent-Instructions/hooks/, and translates its answer
// back. Hook changes are picked up on the next sync-claude run.
//
// Usage (wired by claude/scripts/sync-claude.mjs into ~/.claude/settings.json):
//   ant claude-hook-adapter.mjs safety-guard     (PreToolUse)
//   ant claude-hook-adapter.mjs long-work-ping   (UserPromptSubmit + Stop)
//
// Never blocks Claude Code on adapter errors: malformed input -> no decision.

import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

// ANT on Windows returns "/C:/..." from fileURLToPath, which path.resolve turns
// into "C:\\C:\\..."; import.meta.filename is correct in both ANT and Node.
const SELF = path.resolve(import.meta.filename ?? fileURLToPath(import.meta.url));

const HOOKS = new Set(["safety-guard", "long-work-ping"]);

// Claude Code tool name -> Antigravity tool name
const TOOL_MAP = {
  bash: "run_command",
  powershell: "run_command",
  write: "write_file",
  edit: "edit_file",
  multiedit: "edit_file",
  notebookedit: "edit_file",
};

// Claude Code hook event -> Antigravity hook event
const EVENT_MAP = {
  UserPromptSubmit: "PreInvocation",
  Stop: "Stop",
  SubagentStop: "Stop",
};

export function resolveHookScript(name, adapterDir) {
  // Installed layout: ~/.claude/vibemaxxer/hooks/{adapter, safety-guard.mjs, ...}
  // Repo layout:      claude/hooks/adapter + Agent-Instructions/hooks/*.mjs
  const candidates = [
    path.join(adapterDir, `${name}.mjs`),
    path.join(adapterDir, "..", "..", "Agent-Instructions", "hooks", `${name}.mjs`),
  ];
  return candidates.find((p) => fs.existsSync(p)) || null;
}

export function toAntigravityPayload(hook, payload) {
  if (hook === "safety-guard") {
    const tool = String(payload?.tool_name || "").toLowerCase();
    const input = payload?.tool_input || {};
    const name = TOOL_MAP[tool] || tool;
    const args = {};
    if (name === "run_command") args.CommandLine = String(input.command || "");
    else args.Path = String(input.file_path || input.notebook_path || input.path || "");
    return { toolCall: { name, args } };
  }
  const event = EVENT_MAP[payload?.hook_event_name] || payload?.hook_event_name || "";
  return {
    hookEventName: event,
    conversationId: payload?.session_id || "default",
    cwd: payload?.cwd || "",
    workspacePaths: payload?.cwd ? [payload.cwd] : [],
    // Claude Code's Stop has no termination reason; a normal end of turn
    // corresponds to Antigravity's NO_TOOL_CALL.
    terminationReason: "NO_TOOL_CALL",
  };
}

// Antigravity decision -> Claude Code hook output (or null = no opinion).
// "allow" deliberately maps to null so Claude Code's own permission prompts
// still apply; the guard should only ever tighten, never auto-approve.
export function toClaudeOutput(hook, agOutput) {
  if (hook !== "safety-guard" || !agOutput) return null;
  const map = { deny: "deny", force_ask: "ask", ask: "ask" };
  const decision = map[agOutput.decision];
  if (!decision) return null;
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: decision,
      permissionDecisionReason: String(agOutput.reason || "Vibemaxxer safety guard"),
    },
  };
}

function runOriginal(script, agPayload) {
  const res = spawnSync(process.execPath, [script], {
    input: JSON.stringify(agPayload),
    encoding: "utf8",
    timeout: 4500,
    windowsHide: true,
  });
  const line = String(res.stdout || "").trim().split(/\r?\n/).pop() || "";
  try {
    return JSON.parse(line);
  } catch {
    return null;
  }
}

function main() {
  const hook = process.argv[2];
  if (!HOOKS.has(hook)) process.exit(0);
  const raw = fs.readFileSync(0, "utf8").trim();
  if (!raw) process.exit(0);
  const payload = JSON.parse(raw);
  const adapterDir = path.dirname(SELF);
  const script = resolveHookScript(hook, adapterDir);
  if (!script) process.exit(0);
  const out = toClaudeOutput(hook, runOriginal(script, toAntigravityPayload(hook, payload)));
  if (out) process.stdout.write(JSON.stringify(out) + "\n");
}

const samePath = (a, b) => (process.platform === "win32" ? a.toLowerCase() === b.toLowerCase() : a === b);
const isEntry = process.argv[1] && samePath(path.resolve(process.argv[1]), SELF);
if (isEntry) {
  try {
    main();
  } catch {
    // Never break Claude Code tool execution on adapter errors.
  }
  process.exit(0);
}
