// Tests for the Claude Code side: the hook adapter and `sync.mjs --agent claude`.
// (sync_test.mjs covers what all agents share.)
// Runs the ORIGINAL Agent-Instructions hooks through the adapter, so it also
// catches drift between the shared hooks and the Claude Code adapter.
//
//   ant claude/tests/claude_adapter_test.mjs      (or: node claude/tests/claude_adapter_test.mjs)

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { ALLOWED_COMMANDS, ALLOWED_EDITS, ASK_COMMANDS, DENIED_COMMANDS, DENIED_EDITS } from "../../Agent-Instructions/tests/guard_cases.mjs";

const here = path.dirname(path.resolve(import.meta.filename ?? fileURLToPath(import.meta.url)));
const repoRoot = path.resolve(here, "..", "..");
const adapter = path.join(repoRoot, "claude", "hooks", "claude-hook-adapter.mjs");
const syncScript = path.join(repoRoot, "claude", "scripts", "sync-claude.mjs");

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log(`ok - ${name}`);
}

function runAdapter(hook, payload) {
  const res = spawnSync(process.execPath, [adapter, hook], { input: JSON.stringify(payload), encoding: "utf8" });
  assert.equal(res.status, 0, `adapter exited ${res.status}: ${res.stderr}`);
  const out = res.stdout.trim();
  return out ? JSON.parse(out) : null;
}

const bash = (command) => ({ hook_event_name: "PreToolUse", session_id: "t", cwd: repoRoot, tool_name: "Bash", tool_input: { command } });

const edit = (tool, file_path) => ({ hook_event_name: "PreToolUse", tool_name: tool, tool_input: { file_path } });
const decision = (out) => out?.hookSpecificOutput.permissionDecision ?? null;

test("every shared guard case gets the same decision as in Antigravity", () => {
  // "No decision" leaves Claude Code's own permissions in charge.
  for (const [expected, commands] of [[null, ALLOWED_COMMANDS], ["ask", ASK_COMMANDS], ["deny", DENIED_COMMANDS]]) {
    for (const cmd of commands) assert.equal(decision(runAdapter("safety-guard", bash(cmd))), expected, cmd);
  }
  for (const [expected, files] of [[null, ALLOWED_EDITS], ["deny", DENIED_EDITS]]) {
    for (const f of files) {
      for (const tool of ["Write", "Edit"]) assert.equal(decision(runAdapter("safety-guard", edit(tool, f))), expected, `${tool} ${f}`);
    }
  }
});

test("an 'ask' explains itself and names the hook event", () => {
  const out = runAdapter("safety-guard", bash("git push origin main"));
  assert.equal(out.hookSpecificOutput.hookEventName, "PreToolUse");
  assert.match(out.hookSpecificOutput.permissionDecisionReason, /push/i);
});

test("malformed input and unknown hooks never block", () => {
  for (const [hook, input] of [["safety-guard", "{not json"], ["nope", "{}"], ["safety-guard", ""]]) {
    const res = spawnSync(process.execPath, [adapter, hook], { input, encoding: "utf8" });
    assert.equal(res.status, 0);
    assert.equal(res.stdout.trim(), "");
  }
});

test("a guard that cannot load asks instead of allowing everything", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "vm guard "));
  fs.copyFileSync(adapter, path.join(dir, "claude-hook-adapter.mjs"));
  const run = () => spawnSync(process.execPath, [path.join(dir, "claude-hook-adapter.mjs"), "safety-guard"], { input: JSON.stringify(bash("git status")), encoding: "utf8" });
  assert.equal(decision(JSON.parse(run().stdout)), "ask", "guard missing");
  fs.writeFileSync(path.join(dir, "safety-guard.mjs"), "export function decide() { throw new Error('broken'); }\n");
  assert.equal(decision(JSON.parse(run().stdout)), "ask", "guard broken");
  fs.rmSync(dir, { recursive: true, force: true });
});

test("long-work-ping runs silently for UserPromptSubmit and Stop", () => {
  const sid = `adapter-test-${process.pid}`;
  assert.equal(runAdapter("long-work-ping", { hook_event_name: "UserPromptSubmit", session_id: sid, cwd: repoRoot }), null);
  const timer = path.join(os.tmpdir(), "antigravity-longwork", `${sid}.json`);
  assert.ok(fs.existsSync(timer), "UserPromptSubmit should start the long-work timer");
  assert.equal(runAdapter("long-work-ping", { hook_event_name: "Stop", session_id: sid, cwd: repoRoot }), null);
  assert.ok(!fs.existsSync(timer), "Stop should clear the long-work timer");
});

// Always a temporary home, so tests never touch the real ~/.claude or ~/.vibemaxxer.
function tempHome() {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "vm-claude-"));
  const dir = path.join(home, ".claude");
  fs.mkdirSync(dir);
  const run = (...extra) => spawnSync(process.execPath, [syncScript, "--home", home, "--runtime", "ant", "--no-backup", ...extra], { encoding: "utf8" });
  return { home, dir, run };
}

test("sync-claude installs into a temp ~/.claude, keeps user content, and is idempotent", () => {
  const { home, dir, run } = tempHome();
  fs.writeFileSync(path.join(dir, "CLAUDE.md"), "# My own notes\nkeep me\n\n<!-- vibemaxxer:start (managed by claude/scripts/sync-claude.mjs) -->\nold block\n<!-- vibemaxxer:end -->\n");
  fs.writeFileSync(
    path.join(dir, "settings.json"),
    JSON.stringify({
      model: "opus",
      hooks: {
        Stop: [
          { hooks: [{ type: "command", command: "my-own-hook" }] },
          // An install from before ~/.vibemaxxer: must be replaced, not doubled.
          { hooks: [{ type: "command", command: '"ant" "C:/Users/testuser/.claude/vibemaxxer/hooks/claude-hook-adapter.mjs" long-work-ping' }] },
        ],
      },
    })
  );

  for (let i = 0; i < 2; i++) assert.equal(run().status, 0);

  const md = fs.readFileSync(path.join(dir, "CLAUDE.md"), "utf8");
  assert.match(md, /keep me/);
  assert.equal(md.match(/vibemaxxer:start/g).length, 1, "managed block must not duplicate");
  assert.match(md, /@.*vibemaxxer\/AGENTS\.md/);
  assert.doesNotMatch(md, /old block/);

  const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  assert.equal(settings.model, "opus");
  const stopCmds = settings.hooks.Stop.flatMap((e) => e.hooks.map((h) => h.command));
  assert.ok(stopCmds.includes("my-own-hook"));
  assert.equal(stopCmds.filter((c) => c.includes("claude-hook-adapter.mjs")).length, 1);
  assert.equal(settings.hooks.PreToolUse.length, 1);

  for (const s of fs.readdirSync(path.join(repoRoot, "Agent-Instructions", "skills"))) {
    assert.ok(fs.existsSync(path.join(dir, "skills", s, "SKILL.md")), `skill ${s}`);
  }
  assert.ok(fs.existsSync(path.join(dir, "commands", "vm-organize-project.md")));
  assert.ok(fs.existsSync(path.join(dir, "vibemaxxer", "hooks", "safety-guard.mjs")));
  assert.ok(fs.existsSync(path.join(home, ".vibemaxxer", "scripts", "finish-push.mjs")));

  assert.equal(run("--uninstall").status, 0);
  const after = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  assert.deepEqual(after.hooks, { Stop: [{ hooks: [{ type: "command", command: "my-own-hook" }] }] });
  assert.doesNotMatch(fs.readFileSync(path.join(dir, "CLAUDE.md"), "utf8"), /vibemaxxer/);
  assert.ok(!fs.existsSync(path.join(dir, "skills", "bug-hunt")));
  fs.rmSync(home, { recursive: true, force: true });
});

test("the installed adapter works from the new and the previous location", () => {
  const { home, dir, run } = tempHome();
  assert.equal(run().status, 0);
  for (const hooks of [path.join(home, ".vibemaxxer", "hooks"), path.join(dir, "vibemaxxer", "hooks")]) {
    const res = spawnSync(process.execPath, [path.join(hooks, "claude-hook-adapter.mjs"), "safety-guard"], { input: JSON.stringify(bash("git push")), encoding: "utf8" });
    assert.equal(JSON.parse(res.stdout).hookSpecificOutput.permissionDecision, "ask", hooks);
  }
  fs.rmSync(home, { recursive: true, force: true });
});

console.log(`\n${passed} passed`);
