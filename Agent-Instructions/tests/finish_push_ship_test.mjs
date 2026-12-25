import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { commitAndPush, createTempFixture, git, runFinish, seedBuildArtifacts, writeText } from "./finish_push_fixture.mjs";

const { base, repoDir } = createTempFixture();

try {
  seedBuildArtifacts(repoDir);
  commitAndPush(repoDir, "chore: seed");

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

  console.log("FINISH_PUSH_SHIP_TESTS_PASSED: 3/3");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
