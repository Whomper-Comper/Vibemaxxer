import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { createTempFixture, git, runFinish, seedBuildArtifacts, writeText } from "./finish_push_fixture.mjs";

const { base, remoteDir, repoDir } = createTempFixture();

try {
  // 4. Uncommitted source change next to build output and logs
  writeText(path.join(repoDir, "src", "app.ts"), "export const x = 1;\n");
  writeText(path.join(repoDir, ".env.example"), "API_KEY=YOUR_KEY\n");
  seedBuildArtifacts(repoDir);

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

  console.log("FINISH_PUSH_TESTS_PASSED: 4/4");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
