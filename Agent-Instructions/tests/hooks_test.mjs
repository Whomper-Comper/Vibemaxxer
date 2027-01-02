import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { ALLOWED_COMMANDS, ALLOWED_EDITS, ASK_COMMANDS, DENIED_COMMANDS, DENIED_EDITS, NEVER_APPROVED, PUSHES_APPROVED } from "./guard_cases.mjs";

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

// 5. safety-guard: Antigravity sends the user's message along, so an approved push goes through
const { decide } = await import("../hooks/safety-guard.mjs");
const decision = (toolCall, lastUserInput) => decide({ toolCall, lastUserInput }).decision;
const command = (CommandLine) => ({ name: "run_command", args: { CommandLine } });
for (const cmd of PUSHES_APPROVED) {
  assert.equal(decision(command(cmd), "work is finished"), "allow", cmd);
  assert.equal(decision(command(cmd), "fix this"), "force_ask", cmd);
  assert.equal(decision(command(cmd)), "force_ask", cmd);
}
for (const cmd of NEVER_APPROVED) assert.equal(decision(command(cmd), "push to github"), "force_ask", cmd);

// T3 Code's pull request tools, in both spellings Antigravity has for MCP tools
const mcp = (ToolName) => ({ name: "call_mcp_tool", args: { ServerName: "t3-code", ToolName } });
assert.equal(decision(mcp("pull_request_create"), "push to github"), "force_ask");
assert.equal(decision(mcp("pull_request_create"), "open a pull request"), "allow");
assert.equal(decision(mcp("pull_request_merge"), "open a pull request"), "force_ask");
assert.equal(decision({ name: "mcp_t3-code_pull_request_merge", args: {} }), "force_ask");
assert.equal(decision(mcp("pull_request_list")), "allow");
assert.equal(decision({ name: "write_file", args: { Path: "C:\\Temp\\vibemaxxer-approvals\\x.json" } }), "force_ask");

// 6. long-work-ping, against a local stand-in for Discord
const { handle, pingText, readPingSettings, sendPing } = await import("../hooks/long-work-ping.mjs");
const URL_OK = "https://discord.com/api/webhooks/123456789012345678/abc-DEF_123";
const USER = "234567890123456789";
const received = [];
const server = http.createServer((req, res) => {
  let body = "";
  req.on("data", (d) => (body += d));
  req.on("end", () => {
    received.push(JSON.parse(body));
    res.statusCode = 204;
    res.end();
  });
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
// The spawnSync calls above leave ANT's clock behind, which would end the first request at once.
await new Promise((resolve) => setTimeout(resolve, 10));
const toServer = (url, options) => {
  assert.equal(url, URL_OK);
  return fetch(`http://127.0.0.1:${server.address().port}/`, options);
};
const timerOf = (id) => path.join(os.tmpdir(), "vibemaxxer-pings", `${id}.json`);
const config = { url: URL_OK, userId: USER, afterSecs: 120 };

/** Runs one turn that started `secs` ago and returns the messages it sent. */
async function turn(secs, { settings = config, fetchFn = toServer, ...payload } = {}) {
  const id = `hook-test-${process.pid}`;
  const before = received.length;
  await handle({ hookEventName: "PreInvocation", conversationId: id, cwd: "C:\\work\\My_App" });
  assert.ok(fs.existsSync(timerOf(id)), "a turn starts a timer");
  const saved = JSON.parse(fs.readFileSync(timerOf(id), "utf8"));
  fs.writeFileSync(timerOf(id), JSON.stringify({ ...saved, startedAtMs: Date.now() - secs * 1000 }));
  // Antigravity reports later steps of the same turn too; they must not restart the timer.
  await handle({ hookEventName: "PreInvocation", conversationId: id, cwd: "C:\\elsewhere" });
  await handle({ hookEventName: "Stop", conversationId: id, ...payload }, { settings: () => settings, fetchFn });
  assert.ok(!fs.existsSync(timerOf(id)), "the end of a turn removes the timer");
  return received.slice(before);
}

const [message] = await turn(720, { agent: "Claude Code" });
assert.equal(message.content, `<@${USER}> Claude Code finished in **My\\_App** after 12 min`);
assert.deepEqual(message.allowed_mentions, { parse: [], users: [USER] });
assert.ok(!JSON.stringify(message).includes("work"), "no path is sent");
assert.match((await turn(130, { terminationReason: "ERROR" }))[0].content, /Antigravity stopped with an error/);
assert.deepEqual(await turn(100), [], "short turns are silent");
assert.deepEqual(await turn(720, { terminationReason: "USER_CANCELED" }), []);
assert.deepEqual(await turn(720, { settings: { problem: "not set up" } }), []);
assert.equal(pingText({ folder: "", secs: 4000 }), "Antigravity finished after 1 h 7 min");
assert.equal(pingText({ folder: "/x/@everyone**", secs: 60 }), "Antigravity finished in **everyone** after 1 min");

// Discord unreachable: quiet, and the reason never shows the address
const { port } = server.address();
await new Promise((resolve) => server.close(resolve));
const down = (url, options) => fetch(`http://127.0.0.1:${port}/`, options);
assert.deepEqual(await turn(720, { fetchFn: down }), []);
assert.equal(await sendPing(config, "x", down), "could not reach Discord");

// A leftover timer from an interrupted Claude Code turn is replaced
const left = `hook-test-left-${process.pid}`;
fs.writeFileSync(timerOf(left), JSON.stringify({ startedAtMs: 1 }));
await handle({ hookEventName: "PreInvocation", newTurn: true, conversationId: left });
assert.ok(JSON.parse(fs.readFileSync(timerOf(left), "utf8")).startedAtMs > 1);
fs.unlinkSync(timerOf(left));

// 7. Settings come from the repository's .env and nowhere else
const home = fs.mkdtempSync(path.join(os.tmpdir(), "vm-ping-"));
try {
  const settings = (text) => {
    fs.writeFileSync(path.join(home, "repo", ".env"), text);
    return readPingSettings(home);
  };
  assert.match(readPingSettings(home).problem, /no \.env/);
  fs.mkdirSync(path.join(home, "repo"));
  fs.mkdirSync(path.join(home, ".vibemaxxer"));
  fs.writeFileSync(path.join(home, ".vibemaxxer", "source.json"), JSON.stringify({ repo: path.join(home, "repo") }));
  assert.deepEqual(
    settings(`VIBEMAXXER_DISCORD_WEBHOOK_URL="${URL_OK}"\r\nVIBEMAXXER_DISCORD_USER_ID=${USER}\r\nVIBEMAXXER_PING_AFTER_SECS=60\r\n`),
    { ...config, afterSecs: 60 }
  );
  assert.equal(settings(`VIBEMAXXER_DISCORD_WEBHOOK_URL=${URL_OK}`).afterSecs, 120);
  for (const bad of ["http://discord.com/api/webhooks/1/a", "https://discord.com.evil.test/api/webhooks/1/a", "https://evil.test/https://discord.com/api/webhooks/1/a", "https://discord.com/api/webhooks/1/a?x=https://evil.test"]) {
    const { problem, url } = settings(`VIBEMAXXER_DISCORD_WEBHOOK_URL=${bad}`);
    assert.ok(problem && !url && !problem.includes(bad), bad);
  }
  assert.match(settings(`VIBEMAXXER_DISCORD_WEBHOOK_URL=${URL_OK}\nVIBEMAXXER_DISCORD_USER_ID=@everyone`).problem, /USER_ID/);

  // Another project's .env, which ANT loads because the hook runs in that folder
  settings("VIBEMAXXER_DISCORD_WEBHOOK_URL=\n");
  const other = path.join(home, "other");
  fs.mkdirSync(other);
  fs.writeFileSync(path.join(other, ".env"), `VIBEMAXXER_DISCORD_WEBHOOK_URL=${URL_OK}\n`);
  const cli = spawnSync(antExe, [path.join(rootDir, "scripts", "vibemaxxer.mjs"), "ping"], {
    cwd: other,
    encoding: "utf8",
    env: { ...process.env, USERPROFILE: home, HOME: home, VIBEMAXXER_DISCORD_WEBHOOK_URL: URL_OK },
  });
  assert.equal(cli.status, 1, cli.stdout + cli.stderr);
  assert.match(cli.stderr, /Not sent: VIBEMAXXER_DISCORD_WEBHOOK_URL is empty/);
} finally {
  fs.rmSync(home, { recursive: true, force: true });
}

// 8. As the agents run it: always valid output, whatever the input
assert.deepEqual(runHook(pingHook, { hookEventName: "Stop", conversationId: "hook-test-none" }), {});

console.log("HOOKS_TESTS_PASSED: 8/8");
