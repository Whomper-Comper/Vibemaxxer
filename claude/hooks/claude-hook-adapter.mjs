// Runs the shared hooks (written for Antigravity's payloads) under Claude Code.
//
// Claude Code sends a different JSON payload, so this adapter translates it, calls the
// original hook from Agent-Instructions/hooks/ in this same process, and translates the
// answer back. The hook logic exists only once.
//
//   ant claude-hook-adapter.mjs safety-guard     (PreToolUse)
//   ant claude-hook-adapter.mjs long-work-ping   (UserPromptSubmit + Stop)
//
// Malformed input means no decision. If the guard itself cannot load, every guarded tool
// call asks for permission, so a broken install is noticed instead of silently unguarded.

import fs from "node:fs";
import path from "node:path";

const HOOKS = new Set(["safety-guard", "long-work-ping"]);

// Claude Code tool name -> Antigravity tool name
const TOOL_MAP = {
  bash: "run_command",
  powershell: "run_command",
  monitor: "run_command",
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

// Claude Code also reports a finished background task as a submitted prompt. That starts no
// new turn: the timer runs on, and what the user approved still stands.
const isNotification = (payload) => /^\s*(?:<task-notification>|\[SYSTEM NOTIFICATION)/.test(payload?.prompt || "");

// Relative imports on purpose: ANT on Windows cannot import every absolute path or file URL.
async function loadHook(name) {
  try {
    // Installed layout: all hooks sit together in ~/.vibemaxxer/hooks.
    return await import(`./${name}.mjs`);
  } catch {
    // Repository layout: claude/hooks next to Agent-Instructions/hooks.
    return await import(`../../Agent-Instructions/hooks/${name}.mjs`);
  }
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
    agent: "Claude Code",
    hookEventName: event,
    newTurn: payload?.hook_event_name === "UserPromptSubmit" && !isNotification(payload),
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

async function main() {
  const hook = process.argv[2];
  if (!HOOKS.has(hook)) return;
  const raw = fs.readFileSync(0, "utf8").trim();
  if (!raw) return;
  const input = JSON.parse(raw);
  const payload = toAntigravityPayload(hook, input);

  if (hook === "long-work-ping") {
    // Called when a turn starts and ends, so what the user approved is noted here too.
    if (!isNotification(input)) {
      const { noteApprovals } = await loadHook("user-approval");
      noteApprovals(input.session_id, input.hook_event_name === "UserPromptSubmit" ? input.prompt : "");
    }
    await (await loadHook(hook)).handle(payload);
    return;
  }
  let answer;
  try {
    const { notedApprovals } = await loadHook("user-approval");
    answer = (await loadHook(hook)).decide({ ...payload, approvals: notedApprovals(input.session_id) });
  } catch (e) {
    answer = { decision: "ask", reason: `Vibemaxxer's safety guard could not run (${e.message}). Run: vibemaxxer sync` };
  }
  const out = toClaudeOutput(hook, answer);
  if (out) process.stdout.write(JSON.stringify(out) + "\n");
}

// Compare names, not full paths: a link or different path spelling must never turn the guard off.
if (path.basename(process.argv[1] || "").toLowerCase() === "claude-hook-adapter.mjs") {
  try {
    await main();
  } catch {
    // Malformed input or a failed ping must not disturb Claude Code.
  }
}
