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

function git(cwd, args) {
  const res = spawnSync("git", ["-C", cwd, ...args], {
    encoding: "utf8",
    windowsHide: true,
  });
  assert.equal(res.status, 0, `git -C ${cwd} ${args.join(" ")} failed: ${res.stderr || res.stdout}`);
  return res.stdout.trim();
}

function runFinish(args, cwd) {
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

function writeText(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content, "utf8");
}

function createTempFixture() {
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

const fixture = createTempFixture();
const { base, remoteDir, repoDir } = fixture;

try {
  // 1. Missing --title rejects commit cleanly without touching remote
  writeText(path.join(repoDir, "src", "app.ts"), "export const x = 1;\n");
  const missingTitle = runFinish(["push", "--skip-hygiene", "--json"], repoDir);
  assert.notEqual(missingTitle.status, 0, "Expected non-zero exit when --title is missing");
  assert.equal(missingTitle.json.ok, false);
  assert.match(missingTitle.json.error, /Commit title required/i);

  // 2. --dry-run does not stage, commit, or push, while returning cleanup audit
  const dryRun = runFinish(
    ["push", "--title", "feat(demo): add app", "--bullet", "Add src/app.ts", "--dry-run", "--skip-hygiene", "--json"],
    repoDir
  );
  assert.equal(dryRun.status, 0, `dry-run failed: ${dryRun.stderr || dryRun.stdout}`);
  assert.equal(dryRun.json.ok, true);
  assert.equal(dryRun.json.dry_run, true);
  assert.equal(dryRun.json.push.pushed, false);
  assert.equal(git(repoDir, ["diff", "--cached", "--name-only"]), "", "dry-run must not stage files");

  // 3. Secret/policy blocklist blocks .env, access-policy.toml, and *.key (but allows .env.example)
  writeText(path.join(repoDir, ".env"), "SECRET_KEY=placeholder\n");
  const blockedEnv = runFinish(
    ["push", "--title", "test: block env", "--skip-hygiene", "--json"],
    repoDir
  );
  assert.notEqual(blockedEnv.status, 0, "Expected .env to be blocked");
  assert.equal(blockedEnv.json.ok, false);
  assert.ok(blockedEnv.json.hygiene.errors.some((e) => e.path === ".env"));
  fs.unlinkSync(path.join(repoDir, ".env"));

  writeText(path.join(repoDir, "access-policy.toml"), "mode = 'local'\n");
  const blockedPolicy = runFinish(
    ["push", "--title", "test: block policy", "--skip-hygiene", "--json"],
    repoDir
  );
  assert.notEqual(blockedPolicy.status, 0, "Expected access-policy.toml to be blocked");
  fs.unlinkSync(path.join(repoDir, "access-policy.toml"));

  writeText(path.join(repoDir, ".env.example"), "API_KEY=YOUR_KEY\n");

  // 4. Create synthetic Rust target (debug + release intermediates + preserved release .exe/.dll) and untracked logs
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

  // 5. Full push with title & bullets — commits, pushes to bare remote, audits cleanup without deleting anything yet
  const pushRes = runFinish(
    [
      "push",
      "--title",
      "feat(demo): add app and example config",
      "--bullet",
      "Add src/app.ts entrypoint",
      "--bullet",
      "Add .env.example template and Cargo manifest",
      "--skip-hygiene",
      "--json",
    ],
    repoDir
  );
  assert.equal(pushRes.status, 0, `push failed: ${pushRes.stderr || pushRes.stdout}`);
  assert.equal(pushRes.json.ok, true);
  assert.equal(pushRes.json.commit.created, true);
  assert.equal(pushRes.json.push.pushed, true);
  assert.equal(pushRes.json.cleanup_executed, null, "default push must not auto-clean");
  assert.equal(pushRes.json.cleanup_audit.has_candidates, true);
  assert.equal(pushRes.json.cleanup_audit.ask_user, true);

  // Verify exact commit title & bullets arrived on bare remote
  const remoteMsg = git(remoteDir, ["log", "-1", "--pretty=%B", "main"]);
  assert.ok(remoteMsg.includes("feat(demo): add app and example config"));
  assert.ok(remoteMsg.includes("- Add src/app.ts entrypoint"));
  assert.ok(remoteMsg.includes("- Add .env.example template and Cargo manifest"));

  // Confirm default push did NOT delete builds or logs yet
  assert.ok(fs.existsSync(path.join(repoDir, "target", "debug", "junk.bin")));
  assert.ok(fs.existsSync(path.join(repoDir, "build-debug.log")));
  assert.ok(
    pushRes.json.cleanup_audit.builds.preserved_exes.some((e) => e.path === "target/release/demo.exe"),
    "audit must identify preserved release .exe"
  );
  // 0 B empty target/release/examples must be filtered out of build items
  assert.ok(
    !pushRes.json.cleanup_audit.builds.items.some((i) => i.path === "target/release/examples"),
    "0 B empty build directories should be omitted from cleanup_audit.builds.items"
  );

  // 6. Create 3 worktrees: (a) clean & pushed, (b) dirty, (c) clean with unpushed commit
  const wtClean = path.join(base, "wt-clean-pushed");
  const wtDirty = path.join(base, "wt-dirty");
  const wtUnpushed = path.join(base, "wt-unpushed");

  git(repoDir, ["worktree", "add", "-b", "feat-pushed", wtClean, "HEAD"]);
  git(repoDir, ["worktree", "add", "-b", "feat-dirty", wtDirty, "HEAD"]);
  writeText(path.join(wtDirty, "dirty.txt"), "uncommitted work\n");
  git(repoDir, ["worktree", "add", "-b", "feat-unpushed", wtUnpushed, "HEAD"]);
  writeText(path.join(wtUnpushed, "local-only.txt"), "not pushed yet\n");
  git(wtUnpushed, ["add", "local-only.txt"]);
  git(wtUnpushed, ["commit", "-m", "wip: local-only commit"]);

  // Audit classifies worktrees accurately
  const wtAudit = runFinish(["audit", "--skip-hygiene", "--json"], repoDir);
  assert.equal(wtAudit.status, 0);
  assert.equal(wtAudit.json.cleanup_audit.worktrees.removable.length, 1);
  assert.ok(wtAudit.json.cleanup_audit.worktrees.removable[0].path.endsWith("wt-clean-pushed"));
  assert.equal(wtAudit.json.cleanup_audit.worktrees.skipped.length, 2);

  // 7. Clean --all removes surgical builds, untracked logs, and ONLY the clean pushed worktree
  const cleanRes = runFinish(["clean", "--all", "--json"], repoDir);
  assert.equal(cleanRes.status, 0, `clean failed: ${cleanRes.stderr || cleanRes.stdout}`);
  assert.equal(cleanRes.json.ok, true);
  assert.equal(cleanRes.json.preserved_exes_verified, true);
  assert.ok(cleanRes.json.reclaimed_bytes > 0);

  // Surgical build assertions: debug & intermediates gone, release .exe & .dll intact!
  assert.ok(!fs.existsSync(path.join(repoDir, "target", "debug")), "target/debug should be removed");
  assert.ok(!fs.existsSync(path.join(repoDir, "target", "release", "deps")), "target/release/deps should be removed");
  assert.ok(!fs.existsSync(path.join(repoDir, "target", "release", "demo.pdb")), "target/release/demo.pdb should be removed");
  assert.ok(!fs.existsSync(path.join(repoDir, ".next")), ".next cache should be removed");
  assert.equal(
    fs.readFileSync(path.join(repoDir, "target", "release", "demo.exe"), "utf8"),
    "MZ-PRESERVED-BINARY",
    "target/release/demo.exe must be preserved intact"
  );
  assert.equal(
    fs.readFileSync(path.join(repoDir, "target", "release", "helper.dll"), "utf8"),
    "MZ-PRESERVED-DLL",
    "target/release/helper.dll must be preserved intact"
  );

  // Log cleanup assertions: untracked logs removed, tracked docs/tracked.log preserved!
  assert.ok(!fs.existsSync(path.join(repoDir, "build-debug.log")), "untracked root log should be removed");
  assert.ok(!fs.existsSync(path.join(repoDir, "logs", "session.log")), "untracked nested log should be removed");
  assert.equal(
    fs.readFileSync(path.join(repoDir, "docs", "tracked.log"), "utf8"),
    "kept tracked log\n",
    "tracked .log file must never be deleted"
  );

  // Worktree cleanup assertions: only wt-clean-pushed removed; dirty & unpushed untouched!
  assert.ok(!fs.existsSync(wtClean), "clean pushed worktree should be removed");
  assert.ok(fs.existsSync(wtDirty), "dirty worktree must remain intact");
  assert.ok(fs.existsSync(wtUnpushed), "unpushed worktree must remain intact");
  assert.equal(cleanRes.json.worktrees_removed.length, 1);
  assert.equal(cleanRes.json.worktrees_pruned, true);

  // 8. Clean repo with already-pushed HEAD returns already_up_to_date cleanly
  const noopPush = runFinish(["push", "--skip-hygiene", "--json"], repoDir);
  assert.equal(noopPush.status, 0, `noop push failed: ${noopPush.stderr || noopPush.stdout}`);
  assert.equal(noopPush.json.ok, true);
  assert.equal(noopPush.json.commit.created, false);
  assert.equal(noopPush.json.push.already_up_to_date, true);

  // Clean repo with existing unpushed local commit pushes cleanly without --title
  writeText(path.join(repoDir, "src", "second.ts"), "export const y = 2;\n");
  git(repoDir, ["add", "src/second.ts"]);
  git(repoDir, ["commit", "-m", "feat(demo): second commit"]);
  const existingCommitPush = runFinish(["push", "--skip-hygiene", "--json"], repoDir);
  assert.equal(existingCommitPush.status, 0);
  assert.equal(existingCommitPush.json.commit.created, false);
  assert.equal(existingCommitPush.json.push.pushed, true);
  assert.equal(existingCommitPush.json.push.commits_pushed, 1);

  // 9. Personal-email guard warns by default (without echoing raw email) and fails under --strict-email
  git(repoDir, ["config", "user.email", "someone-personal@example.com"]);
  const emailAudit = runFinish(["audit", "--skip-hygiene", "--json"], repoDir);
  assert.equal(emailAudit.status, 0);
  assert.equal(emailAudit.json.author_email_noreply, false);
  assert.ok(!emailAudit.stdout.includes("someone-personal@example.com"), "audit must never echo raw personal email");
  assert.ok(emailAudit.json.hygiene.warnings.some((w) => w.rule === "built-in/author-email"));

  const strictEmailFail = runFinish(["push", "--strict-email", "--skip-hygiene", "--json"], repoDir);
  assert.notEqual(strictEmailFail.status, 0, "--strict-email must block non-noreply email");
  assert.ok(strictEmailFail.json.hygiene.errors.some((e) => e.rule === "built-in/author-email"));
  git(repoDir, ["config", "user.email", "testuser@users.noreply.github.com"]);

  // 10. "work is finished" path: push --clean-builds --pr (on main) auto-cleans builds while preserving .exe and leaving logs intact
  writeText(path.join(repoDir, "src", "third.ts"), "export const z = 3;\n");
  writeText(path.join(repoDir, "target", "debug", "new-junk.bin"), "q".repeat(2048));
  writeText(path.join(repoDir, "keep-until-asked.log"), "do not delete yet\n");
  const shipPush = runFinish(
    ["push", "--title", "feat(demo): third commit", "--clean-builds", "--pr", "--skip-hygiene", "--json"],
    repoDir
  );
  assert.equal(shipPush.status, 0, `ship push failed: ${shipPush.stderr || shipPush.stdout}`);
  assert.equal(shipPush.json.push.pushed, true);
  assert.equal(shipPush.json.pr.skipped, true, "--pr on main should skip gracefully");
  assert.ok(shipPush.json.cleanup_executed !== null);
  assert.equal(shipPush.json.cleanup_executed.preserved_exes_verified, true);
  assert.ok(!fs.existsSync(path.join(repoDir, "target", "debug")), "--clean-builds must remove target/debug");
  assert.ok(fs.existsSync(path.join(repoDir, "target", "release", "demo.exe")), "release .exe must stay intact");
  assert.ok(fs.existsSync(path.join(repoDir, "keep-until-asked.log")), "--clean-builds must NOT delete logs before asking");

  console.log("FINISH_PUSH_TESTS_PASSED: 10/10");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
