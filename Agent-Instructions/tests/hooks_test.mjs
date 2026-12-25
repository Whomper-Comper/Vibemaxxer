import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { ALLOWED_COMMANDS, ALLOWED_EDITS, ASK_COMMANDS, DENIED_COMMANDS, DENIED_EDITS } from "./guard_cases.mjs";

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

// 1-3. safety-guard on commands: allow, ask, deny
for (const [expected, commands] of [
  ["allow", ALLOWED_COMMANDS],
  ["force_ask", ASK_COMMANDS],
  ["deny", DENIED_COMMANDS],
]) {
  for (const cmd of commands) {
    const res = runHook(safetyHook, { toolCall: { name: "run_command", args: { CommandLine: cmd } } });
    assert.equal(res.decision, expected, `Expected ${expected} for: ${cmd}`);
  }
}

// 4. safety-guard on file edits: protected files are denied, *.example* templates are not
for (const [expected, targets] of [
  ["deny", DENIED_EDITS],
  ["allow", ALLOWED_EDITS],
]) {
  for (const target of targets) {
    const res = runHook(safetyHook, { toolCall: { name: "edit_file", args: { Path: target } } });
    assert.equal(res.decision, expected, `Expected ${expected} for: ${target}`);
  }
}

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
