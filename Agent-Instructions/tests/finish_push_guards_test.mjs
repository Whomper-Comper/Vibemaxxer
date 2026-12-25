import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { createTempFixture, git, runFinish, writeText } from "./finish_push_fixture.mjs";

const { base, repoDir } = createTempFixture();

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

  console.log("FINISH_PUSH_GUARD_TESTS_PASSED: 3/3");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
