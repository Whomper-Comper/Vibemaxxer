// Tests for the Claude Code adapter layer (hooks adapter + sync-claude.mjs).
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

test("safe commands produce no decision (Claude Code's own permissions apply)", () => {
  for (const cmd of ["cargo test", "git status", 'git commit -m "mentions git push in a message"']) {
    assert.equal(runAdapter("safety-guard", bash(cmd)), null, cmd);
  }
});

test("git push becomes a Claude Code 'ask'", () => {
  const out = runAdapter("safety-guard", bash("git push origin main"));
  assert.equal(out.hookSpecificOutput.hookEventName, "PreToolUse");
  assert.equal(out.hookSpecificOutput.permissionDecision, "ask");
  assert.match(out.hookSpecificOutput.permissionDecisionReason, /push/i);
});

test("writing the immutable access policy is denied (Write tool)", () => {
  const out = runAdapter("safety-guard", {
    hook_event_name: "PreToolUse",
    tool_name: "Write",
    tool_input: { file_path: "C:/x/Discord-Antigravity-MCP/discord-bot/access-policy.toml", content: "x" },
  });
  assert.equal(out.hookSpecificOutput.permissionDecision, "deny");
});

test("editing an example policy is allowed (no decision)", () => {
  const out = runAdapter("safety-guard", {
    hook_event_name: "PreToolUse",
    tool_name: "Edit",
    tool_input: { file_path: "Discord-Antigravity-MCP/discord-bot/access-policy.example.toml" },
  });
  assert.equal(out, null);
});

test("shell redirect into the policy file is denied", () => {
  const out = runAdapter("safety-guard", bash("echo x > Discord-Antigravity-MCP/discord-bot/access-policy.toml"));
  assert.equal(out.hookSpecificOutput.permissionDecision, "deny");
});

test("malformed input and unknown hooks never block", () => {
  for (const [hook, input] of [["safety-guard", "{not json"], ["nope", "{}"], ["safety-guard", ""]]) {
    const res = spawnSync(process.execPath, [adapter, hook], { input, encoding: "utf8" });
    assert.equal(res.status, 0);
    assert.equal(res.stdout.trim(), "");
  }
});

test("long-work-ping runs silently for UserPromptSubmit and Stop", () => {
  const sid = `adapter-test-${process.pid}`;
  assert.equal(runAdapter("long-work-ping", { hook_event_name: "UserPromptSubmit", session_id: sid, cwd: repoRoot }), null);
  const timer = path.join(os.tmpdir(), "antigravity-longwork", `${sid}.json`);
  assert.ok(fs.existsSync(timer), "UserPromptSubmit should start the long-work timer");
  assert.equal(runAdapter("long-work-ping", { hook_event_name: "Stop", session_id: sid, cwd: repoRoot }), null);
  assert.ok(!fs.existsSync(timer), "Stop should clear the long-work timer");
});

test("sync-claude installs into a temp ~/.claude, keeps user content, and is idempotent", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "vm-claude-"));
  fs.writeFileSync(path.join(dir, "CLAUDE.md"), "# My own notes\nkeep me\n");
  fs.writeFileSync(
    path.join(dir, "settings.json"),
    JSON.stringify({ model: "opus", hooks: { Stop: [{ hooks: [{ type: "command", command: "my-own-hook" }] }] } })
  );
  const run = (...extra) => spawnSync(process.execPath, [syncScript, "--claude-dir", dir, "--runtime", "ant", "--no-backup", ...extra], { encoding: "utf8" });

  for (let i = 0; i < 2; i++) assert.equal(run().status, 0);

  const md = fs.readFileSync(path.join(dir, "CLAUDE.md"), "utf8");
  assert.match(md, /keep me/);
  assert.equal(md.match(/vibemaxxer:start/g).length, 1, "managed block must not duplicate");
  assert.match(md, /@.*vibemaxxer\/AGENTS\.md/);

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
  assert.ok(fs.existsSync(path.join(dir, "vibemaxxer", "scripts", "finish-push.mjs")));

  assert.equal(run("--uninstall").status, 0);
  const after = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  assert.deepEqual(after.hooks, { Stop: [{ hooks: [{ type: "command", command: "my-own-hook" }] }] });
  assert.doesNotMatch(fs.readFileSync(path.join(dir, "CLAUDE.md"), "utf8"), /vibemaxxer/);
  assert.ok(!fs.existsSync(path.join(dir, "skills", "bug-hunt")));
  fs.rmSync(dir, { recursive: true, force: true });
});

test("installed adapter finds the copied hooks next to it", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "vm-claude-"));
  spawnSync(process.execPath, [syncScript, "--claude-dir", dir, "--runtime", "ant", "--no-backup"], { encoding: "utf8" });
  const installed = path.join(dir, "vibemaxxer", "hooks", "claude-hook-adapter.mjs");
  const res = spawnSync(process.execPath, [installed, "safety-guard"], { input: JSON.stringify(bash("git push")), encoding: "utf8" });
  assert.equal(JSON.parse(res.stdout).hookSpecificOutput.permissionDecision, "ask");
  fs.rmSync(dir, { recursive: true, force: true });
});

console.log(`\n${passed} passed`);
