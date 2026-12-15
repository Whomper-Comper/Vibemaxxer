import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const scriptDir = path.dirname(path.resolve(process.argv[1]));
const rootDir = path.dirname(scriptDir);
const safetyHook = path.join(rootDir, "hooks", "safety-guard.mjs");
const pingHook = path.join(rootDir, "hooks", "long-work-ping.mjs");

function resolveAnt() {
  const fallback = path.join(os.homedir(), ".ant", "bin", "ant.exe");
  return fs.existsSync(fallback) ? fallback : "ant";
}

const antExe = resolveAnt();

function runHook(hookPath, payload, extraEnv = {}) {
  const res = spawnSync(antExe, [hookPath], {
    input: JSON.stringify(payload),
    encoding: "utf8",
    env: { ...process.env, ...extraEnv },
  });
  assert.equal(res.status, 0, `Hook ${hookPath} failed: ${res.stderr}`);
  const out = res.stdout.trim();
  assert.ok(out.length > 0, `Hook ${hookPath} emitted empty stdout`);
  return JSON.parse(out);
}

// 1. safety-guard: allows safe commands (including cargo test / clippy / vibetest)
for (const cmd of [
  "cargo test",
  "cargo clippy --all-targets",
  "git commit -m \"mentions git push in quoted message\"",
  "ant test/mcp_test.mjs",
  "ant \"%USERPROFILE%\\.gemini\\config\\scripts\\finish-push.mjs\" audit --json",
  "ant finish-push.mjs push --title \"feat: dry run\" --dry-run --json",
  "ant finish-push.mjs clean --builds --logs --worktrees --json",
  "finish-push audit --json",
  "ant scripts/install-tools.mjs install --no-path --json",
  "ant scripts/install-tools.mjs install --build --dry-run --json",
]) {
  const res = runHook(safetyHook, {
    toolCall: { name: "run_command", args: { CommandLine: cmd } },
  });
  assert.equal(res.decision, "allow", `Expected allow for: ${cmd}`);
}

// 2. safety-guard: force_ask on git push, destructive git, and Rule 3 EXE builders
for (const cmd of [
  "git push origin main",
  "ant \"%USERPROFILE%\\.gemini\\config\\scripts\\finish-push.mjs\" push --title \"feat: ship\" --json",
  "ant finish-push.mjs push --title \"--dry-run\" --json",
  "ant finish-push.mjs push --pr-base audit --title \"feat: pr\" --json",
  "finish-push push --title \"feat: shim\" --json",
  "powershell -Command \"ant finish-push.mjs push --title 'wrapped'\"",
  "ant scripts/install-tools.mjs install --build --json",
  "git reset --hard HEAD~1",
  "git clean -fd",
  "git worktree remove --force ../wt",
  "ant compile src/app.ts -o app.exe",
  "pyinstaller main.py",
  "python -m nuitka main.py",
  "cargo tauri build",
]) {
  const res = runHook(safetyHook, {
    toolCall: { name: "run_command", args: { CommandLine: cmd } },
  });
  assert.equal(res.decision, "force_ask", `Expected force_ask for: ${cmd}`);
}

// 3. safety-guard: hard-deny edits to access-policy.toml and discord-bot/.env
for (const target of [
  "C:/repo/Discord-Antigravity-MCP/discord-bot/access-policy.toml",
  "Discord-Antigravity-MCP/discord-bot/.env",
]) {
  const res = runHook(safetyHook, {
    toolCall: { name: "edit_file", args: { Path: target } },
  });
  assert.equal(res.decision, "deny", `Expected deny for: ${target}`);
}

// 4. safety-guard: allow edits to *.example* templates
const allowExample = runHook(safetyHook, {
  toolCall: {
    name: "edit_file",
    args: { Path: "Discord-Antigravity-MCP/discord-bot/.env.example" },
  },
});
assert.equal(allowExample.decision, "allow");

// 5. long-work-ping: PreInvocation creates timer and Stop cleans it up without blocking
const convId = `hook-test-${Date.now()}`;
const pre = runHook(pingHook, {
  hookEventName: "PreInvocation",
  conversationId: convId,
  cwd: rootDir,
});
assert.deepEqual(pre, {});

const timerFile = path.join(os.tmpdir(), "antigravity-longwork", `${convId}.json`);
assert.ok(fs.existsSync(timerFile), "PreInvocation should create timer file");

const stop = runHook(
  pingHook,
  {
    hookEventName: "Stop",
    conversationId: convId,
    terminationReason: "NO_TOOL_CALL",
    cwd: rootDir,
  },
  { LONG_WORK_THRESHOLD_SECS: "999999" }
);
assert.deepEqual(stop, {});
assert.ok(!fs.existsSync(timerFile), "Stop should remove timer file");

console.log("HOOKS_TESTS_PASSED: 5/5");
