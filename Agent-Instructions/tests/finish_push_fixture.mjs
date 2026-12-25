// Shared fixture for the finish_push*_test.mjs files. Each file builds its own temporary
// repository and bare remote, so they can run at the same time.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const scriptDir = path.dirname(path.resolve(process.argv[1]));
const rootDir = path.dirname(scriptDir);
const finishPushScript = path.join(rootDir, "scripts", "finish-push.mjs");

function resolveAnt() {
  const fallback = path.join(os.homedir(), ".ant", "bin", "ant.exe");
  return fs.existsSync(fallback) ? fallback : "ant";
}

const antExe = resolveAnt();

export function git(cwd, args) {
  const res = spawnSync("git", ["-C", cwd, ...args], {
    encoding: "utf8",
    windowsHide: true,
  });
  assert.equal(res.status, 0, `git -C ${cwd} ${args.join(" ")} failed: ${res.stderr || res.stdout}`);
  return res.stdout.trim();
}

export function runFinish(args, cwd) {
  const res = spawnSync(antExe, [finishPushScript, ...args, "--repo", cwd], {
    encoding: "utf8",
    windowsHide: true,
  });
  let parsed = null;
  const out = (res.stdout || "").trim();
  if (out.startsWith("{")) {
    parsed = JSON.parse(out);
  }
  return { status: res.status, stdout: out, stderr: (res.stderr || "").trim(), json: parsed };
}

export function writeText(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content, "utf8");
}

export function createTempFixture() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), "finish-push-test-"));
  const remoteDir = path.join(base, "remote.git");
  const repoDir = path.join(base, "repo");
  fs.mkdirSync(remoteDir, { recursive: true });
  fs.mkdirSync(repoDir, { recursive: true });

  git(remoteDir, ["init", "--bare"]);
  git(repoDir, ["init", "-b", "main"]);
  git(repoDir, ["config", "user.name", "Test Runner"]);
  git(repoDir, ["config", "user.email", "testuser@users.noreply.github.com"]);
  git(repoDir, ["remote", "add", "origin", remoteDir]);

  writeText(path.join(repoDir, "README.md"), "# Demo Repo\n");
  writeText(path.join(repoDir, "AGENTS.md"), "# Demo Agents\n");
  writeText(path.join(repoDir, "docs", "tracked.log"), "kept tracked log\n");
  git(repoDir, ["add", "-A"]);
  git(repoDir, ["commit", "-m", "chore: initial commit"]);
  git(repoDir, ["push", "-u", "origin", "main"]);

  return { base, remoteDir, repoDir };
}

// Synthetic Rust target (debug + release intermediates + release .exe/.dll) and untracked logs.
export function seedBuildArtifacts(repoDir) {
  writeText(path.join(repoDir, "Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
  writeText(path.join(repoDir, ".gitignore"), "target/\n*.log\n!docs/tracked.log\n.next/\n");
  writeText(path.join(repoDir, "target", "debug", "junk.bin"), "x".repeat(4096));
  writeText(path.join(repoDir, "target", "release", "deps", "crate.rlib"), "y".repeat(2048));
  writeText(path.join(repoDir, "target", "release", "incremental", "cache.bin"), "z".repeat(1024));
  writeText(path.join(repoDir, "target", "release", "demo.pdb"), "p".repeat(1024));
  writeText(path.join(repoDir, "target", "release", "demo.exe"), "MZ-PRESERVED-BINARY");
  writeText(path.join(repoDir, "target", "release", "helper.dll"), "MZ-PRESERVED-DLL");
  fs.mkdirSync(path.join(repoDir, "target", "release", "examples"), { recursive: true });
  writeText(path.join(repoDir, ".next", "cache.bin"), "n".repeat(512));
  writeText(path.join(repoDir, "build-debug.log"), "temp log line\n");
  writeText(path.join(repoDir, "logs", "session.log"), "nested log line\n");
}

export function commitAndPush(repoDir, message) {
  git(repoDir, ["add", "-A"]);
  git(repoDir, ["commit", "-m", message]);
  git(repoDir, ["push", "origin", "main"]);
}
