import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { parseArgs, usageText } from "../scripts/finish-push/args.mjs";
import { pollCiRuns, resolveCommitSha } from "../scripts/finish-push/ci.mjs";
import { printHumanCi } from "../scripts/finish-push/output.mjs";
import { createTempFixture, git, runFinish } from "./finish_push_fixture.mjs";

function makeResponse(status, body, headers = {}) {
  const headerMap = new Map(Object.entries(headers).map(([k, v]) => [k.toLowerCase(), String(v)]));
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: (name) => headerMap.get(String(name).toLowerCase()) ?? null },
    async json() {
      return body;
    },
    async text() {
      return typeof body === "string" ? body : JSON.stringify(body);
    },
  };
}

function makeClock() {
  let now = 1000;
  const sleeps = [];
  return {
    nowFn: () => now,
    sleepFn: async (ms) => {
      sleeps.push(ms);
      now += ms;
    },
    sleeps,
  };
}

function captureConsoleLog(fn) {
  const lines = [];
  const orig = console.log;
  console.log = (...args) => lines.push(args.join(" "));
  try {
    fn();
  } finally {
    console.log = orig;
  }
  return lines.join("\n");
}

const SLUG = "testuser/demo-repo";
const SHA = "abcdef1234567890abcdef1234567890abcdef12";

// 1. Immediate pass + passing conclusions (success, skipped, neutral) + sleepFn(0) yield
{
  const clock = makeClock();
  const events = [];
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 100,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: async (ms) => {
      events.push(`sleep:${ms}`);
      await clock.sleepFn(ms);
    },
    fetchFn: async (url, opts) => {
      events.push("fetch");
      assert.equal(url, `https://api.github.com/repos/${SLUG}/actions/runs?head_sha=${SHA}&per_page=100`);
      assert.equal(opts.headers.Accept, "application/vnd.github+json");
      assert.equal(opts.headers["User-Agent"], "vibemaxxer-finish-push");
      assert.equal(opts.headers["X-GitHub-Api-Version"], "2022-11-28");
      assert.equal(opts.headers.Authorization, undefined);
      return makeResponse(200, {
        workflow_runs: [
          { id: 1, name: "CI", status: "completed", conclusion: "success", html_url: "https://github.com/testuser/demo-repo/actions/runs/1" },
          { id: 2, name: "Docs", status: "completed", conclusion: "skipped", html_url: "https://github.com/testuser/demo-repo/actions/runs/2" },
          { id: 3, name: "Lint", status: "completed", conclusion: "neutral", html_url: "https://github.com/testuser/demo-repo/actions/runs/3" },
        ],
      });
    },
  });
  assert.equal(events[0], "sleep:0", "must yield one timer tick before first fetch (ANT clock lag)");
  assert.equal(events[1], "fetch");
  assert.equal(res.ok, true);
  assert.equal(res.status, "passed");
  assert.equal(res.exitCode, 0);
  assert.equal(res.runs.length, 3);
  assert.deepEqual(res.failures, []);

  const text = captureConsoleLog(() =>
    printHumanCi({ status: res.status, commit: SHA, elapsed_secs: res.elapsedSecs, runs: res.runs, failures: res.failures })
  );
  assert.equal(text, "CI PASS (abcdef1): 3 workflow(s) passed (CI, Docs, Lint) (0s)");
}

// 2. Multi-poll: queued -> in_progress -> success (exit 0)
{
  const clock = makeClock();
  const sequence = [
    [{ id: 10, name: "Build", status: "queued", conclusion: null, html_url: "https://github.com/testuser/demo-repo/actions/runs/10" }],
    [{ id: 10, name: "Build", status: "in_progress", conclusion: null, html_url: "https://github.com/testuser/demo-repo/actions/runs/10" }],
    [{ id: 10, name: "Build", status: "completed", conclusion: "success", html_url: "https://github.com/testuser/demo-repo/actions/runs/10" }],
  ];
  let call = 0;
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 100,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async () => makeResponse(200, { workflow_runs: sequence[Math.min(call++, sequence.length - 1)] }),
  });
  assert.equal(call, 3);
  assert.equal(res.ok, true);
  assert.equal(res.status, "passed");
  assert.equal(res.exitCode, 0);
}

// 3. Failure with workflow / job / step / url extraction (exit 1)
{
  const clock = makeClock();
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 100,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async (url) => {
      if (url.includes("/actions/runs?")) {
        return makeResponse(200, {
          workflow_runs: [
            { id: 20, name: "Tests", status: "completed", conclusion: "success", html_url: "https://github.com/testuser/demo-repo/actions/runs/20" },
            { id: 21, name: "CI", status: "completed", conclusion: "failure", html_url: "https://github.com/testuser/demo-repo/actions/runs/21" },
          ],
        });
      }
      assert.equal(url, `https://api.github.com/repos/${SLUG}/actions/runs/21/jobs?per_page=100`);
      return makeResponse(200, {
        jobs: [
          {
            name: "clippy",
            status: "completed",
            conclusion: "success",
            html_url: "https://github.com/testuser/demo-repo/actions/runs/21/job/1",
            steps: [{ name: "Run clippy", conclusion: "success" }],
          },
          {
            name: "test-windows",
            status: "completed",
            conclusion: "failure",
            html_url: "https://github.com/testuser/demo-repo/actions/runs/21/job/2",
            steps: [
              { name: "Checkout", conclusion: "success" },
              { name: "Cargo test", conclusion: "failure" },
              { name: "Upload logs", conclusion: "skipped" },
            ],
          },
          {
            name: "no-step-job",
            status: "completed",
            conclusion: "failure",
            html_url: "https://github.com/testuser/demo-repo/actions/runs/21/job/3",
            steps: [{ name: "Setup", conclusion: "success" }],
          },
        ],
      });
    },
  });
  assert.equal(res.ok, false);
  assert.equal(res.status, "failed");
  assert.equal(res.exitCode, 1);
  assert.deepEqual(res.failures, [
    {
      workflow: "CI",
      job: "test-windows",
      step: "Cargo test",
      conclusion: "failure",
      url: "https://github.com/testuser/demo-repo/actions/runs/21/job/2",
    },
    {
      workflow: "CI",
      job: "no-step-job",
      step: null,
      conclusion: "failure",
      url: "https://github.com/testuser/demo-repo/actions/runs/21/job/3",
    },
  ]);

  const text = captureConsoleLog(() =>
    printHumanCi({ status: res.status, commit: SHA, elapsed_secs: res.elapsedSecs, runs: res.runs, failures: res.failures })
  );
  const lines = text.split("\n");
  assert.equal(lines[0], "CI FAIL (abcdef1): 1/2 passed, 1 failed (0s)");
  assert.equal(lines[1], "  - CI / test-windows / Cargo test (failure) -> https://github.com/testuser/demo-repo/actions/runs/21/job/2");
  assert.equal(lines[2], "  - CI / no-step-job (failure) -> https://github.com/testuser/demo-repo/actions/runs/21/job/3");
}

// 4. Cancelled and timed_out conclusions treated as fail (exit 1)
for (const conclusion of ["cancelled", "timed_out"]) {
  const clock = makeClock();
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 100,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async (url) => {
      if (url.includes("/actions/runs?")) {
        return makeResponse(200, {
          workflow_runs: [
            { id: 30, name: "Deploy", status: "completed", conclusion, html_url: "https://github.com/testuser/demo-repo/actions/runs/30" },
          ],
        });
      }
      return makeResponse(200, { jobs: [] });
    },
  });
  assert.equal(res.ok, false, `expected failure for ${conclusion}`);
  assert.equal(res.status, "failed");
  assert.equal(res.exitCode, 1);
  assert.equal(res.failures.length, 1);
  assert.equal(res.failures[0].conclusion, conclusion);
  assert.equal(res.failures[0].url, "https://github.com/testuser/demo-repo/actions/runs/30");
}

// 5a. Timeout while running (no prior failure) -> exit 3
{
  const clock = makeClock();
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 3,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async () =>
      makeResponse(200, {
        workflow_runs: [
          { id: 40, name: "Passed", status: "completed", conclusion: "success", html_url: "https://github.com/testuser/demo-repo/actions/runs/40" },
          { id: 41, name: "Slow", status: "in_progress", conclusion: null, html_url: "https://github.com/testuser/demo-repo/actions/runs/41" },
        ],
      }),
  });
  assert.equal(res.ok, false);
  assert.equal(res.status, "pending");
  assert.equal(res.exitCode, 3);
  const text = captureConsoleLog(() =>
    printHumanCi({ status: res.status, commit: SHA, elapsed_secs: res.elapsedSecs, runs: res.runs, failures: res.failures })
  );
  assert.equal(text, "CI PENDING (abcdef1): 1 running (Slow), 1/2 done after 0s");
}

// 5b. Timeout when a prior run already failed -> fetches failed job/step and returns exit 1
{
  const clock = makeClock();
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 3,
    pollMs: 1,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async (url) => {
      if (url.includes("/actions/runs?")) {
        return makeResponse(200, {
          workflow_runs: [
            { id: 50, name: "QuickFail", status: "completed", conclusion: "failure", html_url: "https://github.com/testuser/demo-repo/actions/runs/50" },
            { id: 51, name: "StillRunning", status: "in_progress", conclusion: null, html_url: "https://github.com/testuser/demo-repo/actions/runs/51" },
          ],
        });
      }
      return makeResponse(200, {
        jobs: [
          {
            name: "unit",
            status: "completed",
            conclusion: "failure",
            html_url: "https://github.com/testuser/demo-repo/actions/runs/50/job/9",
            steps: [{ name: "Run tests", conclusion: "failure" }],
          },
        ],
      });
    },
  });
  assert.equal(res.ok, false);
  assert.equal(res.status, "failed");
  assert.equal(res.exitCode, 1);
  assert.equal(res.failures.length, 1);
  assert.equal(res.failures[0].workflow, "QuickFail");
  assert.equal(res.failures[0].job, "unit");
  assert.equal(res.failures[0].step, "Run tests");
}

// 6. Nothing started (empty runs past noRunGraceMs) -> status "none", exit 3
{
  const clock = makeClock();
  let polls = 0;
  const res = await pollCiRuns({
    slug: SLUG,
    sha: SHA,
    timeoutMs: 100,
    pollMs: 2,
    noRunGraceMs: 5,
    env: {},
    nowFn: clock.nowFn,
    sleepFn: clock.sleepFn,
    fetchFn: async () => {
      polls++;
      return makeResponse(200, { workflow_runs: [] });
    },
  });
  assert.ok(polls >= 2);
  assert.equal(res.ok, false);
  assert.equal(res.status, "none");
  assert.equal(res.exitCode, 3);
  const text = captureConsoleLog(() =>
    printHumanCi({ status: res.status, commit: SHA, elapsed_secs: res.elapsedSecs, runs: res.runs, failures: res.failures })
  );
  assert.equal(text, "CI PENDING (abcdef1): no GitHub Actions runs started after 0s");
}

// 7. Private repo 404/401/403 without token vs with GITHUB_TOKEN (token never leaked)
{
  for (const status of [404, 401, 403]) {
    const clock = makeClock();
    const res = await pollCiRuns({
      slug: SLUG,
      sha: SHA,
      timeoutMs: 100,
      pollMs: 1,
      noRunGraceMs: 5,
      env: {},
      nowFn: clock.nowFn,
      sleepFn: clock.sleepFn,
      fetchFn: async () => makeResponse(status, { message: "Not Found" }),
    });
    assert.equal(res.status, "error");
    assert.equal(res.exitCode, 2);
    assert.match(res.error, /GITHUB_TOKEN/);
  }

  // Rate limit 403 -> exit 1
  {
    const clock = makeClock();
    const res = await pollCiRuns({
      slug: SLUG,
      sha: SHA,
      timeoutMs: 100,
      pollMs: 1,
      noRunGraceMs: 5,
      env: {},
      nowFn: clock.nowFn,
      sleepFn: clock.sleepFn,
      fetchFn: async () => makeResponse(403, { message: "API rate limit exceeded" }, { "x-ratelimit-remaining": "0" }),
    });
    assert.equal(res.status, "error");
    assert.equal(res.exitCode, 1);
    assert.match(res.error, /rate limit/i);
  }

  // With GITHUB_TOKEN -> sends Authorization header and succeeds
  const fakeToken = "ghp_TEST_REDACTED_TOKEN_VALUE_00000";
  {
    const clock = makeClock();
    let seenAuth = null;
    const res = await pollCiRuns({
      slug: SLUG,
      sha: SHA,
      timeoutMs: 100,
      pollMs: 1,
      noRunGraceMs: 5,
      env: { GITHUB_TOKEN: fakeToken },
      nowFn: clock.nowFn,
      sleepFn: clock.sleepFn,
      fetchFn: async (_url, opts) => {
        seenAuth = opts.headers.Authorization;
        return makeResponse(200, {
          workflow_runs: [{ id: 99, name: "PrivateCI", status: "completed", conclusion: "success", html_url: "https://github.com/testuser/demo-repo/actions/runs/99" }],
        });
      },
    });
    assert.equal(seenAuth, `Bearer ${fakeToken}`);
    assert.equal(res.ok, true);
    assert.equal(res.exitCode, 0);
    assert.ok(!JSON.stringify(res).includes(fakeToken), "token must never appear in result");
  }

  // With GH_TOKEN fallback + error redaction
  {
    const clock = makeClock();
    let seenAuth = null;
    const res = await pollCiRuns({
      slug: SLUG,
      sha: SHA,
      timeoutMs: 100,
      pollMs: 1,
      noRunGraceMs: 5,
      env: { GH_TOKEN: fakeToken },
      nowFn: clock.nowFn,
      sleepFn: clock.sleepFn,
      fetchFn: async (_url, opts) => {
        seenAuth = opts.headers.Authorization;
        throw new Error(`network fail with ${fakeToken}`);
      },
    });
    assert.equal(seenAuth, `Bearer ${fakeToken}`);
    assert.equal(res.status, "error");
    assert.equal(res.exitCode, 1);
    assert.ok(!JSON.stringify(res).includes(fakeToken), "token must never leak in error messages");
  }
}

// 8. Args parsing & usage
{
  const parsed = parseArgs(["ant", "finish-push.mjs", "ci", "--commit", "abc1234", "--timeout", "45", "--json"]);
  assert.equal(parsed.subcommand, "ci");
  assert.equal(parsed.commit, "abc1234");
  assert.equal(parsed.timeoutSecs, 45);
  assert.equal(parsed.json, true);

  const def = parseArgs(["ant", "finish-push.mjs", "ci"]);
  assert.equal(def.timeoutSecs, 110);
  assert.equal(def.commit, "");

  assert.throws(() => parseArgs(["ant", "finish-push.mjs", "ci", "--timeout", "0"]));
  assert.throws(() => parseArgs(["ant", "finish-push.mjs", "ci", "--timeout", "-5"]));
  assert.throws(() => parseArgs(["ant", "finish-push.mjs", "ci", "--timeout", "abc"]));
  assert.throws(() => parseArgs(["ant", "finish-push.mjs", "ci", "--timeout", "1.5"]));

  const help = usageText();
  assert.match(help, /\bci\b/);
  assert.match(help, /--commit/);
  assert.match(help, /--timeout/);
}

// 9. CLI subprocess checks + resolveCommitSha on temp fixture repo
const { base, repoDir } = createTempFixture();
try {
  // resolveCommitSha
  const headRes = resolveCommitSha(repoDir, "");
  assert.equal(headRes.ok, true);
  assert.match(headRes.sha, /^[0-9a-f]{40}$/);

  const refRes = resolveCommitSha(repoDir, "HEAD");
  assert.equal(refRes.ok, true);
  assert.equal(refRes.sha, headRes.sha);

  const hexFallback = resolveCommitSha(repoDir, "deadbeef1234");
  assert.equal(hexFallback.ok, true);
  assert.equal(hexFallback.sha, "deadbeef1234");

  const badRef = resolveCommitSha(repoDir, "not-a-real-ref");
  assert.equal(badRef.ok, false);

  // --help exits 0
  const helpRes = runFinish(["ci", "--help"], repoDir);
  assert.equal(helpRes.status, 0);
  assert.match(helpRes.stdout, /CI Options:/);

  // invalid --timeout exits 2
  for (const bad of ["0", "-5", "abc"]) {
    const res = runFinish(["ci", "--timeout", bad], repoDir);
    assert.equal(res.status, 2, `expected exit 2 for --timeout ${bad}`);
    const jsonRes = runFinish(["ci", "--timeout", bad, "--json"], repoDir);
    assert.equal(jsonRes.status, 2);
    assert.equal(jsonRes.json.ok, false);
  }

  // non-GitHub remote exits 2
  const nonGh = runFinish(["ci", "--json"], repoDir);
  assert.equal(nonGh.status, 2);
  assert.equal(nonGh.json.ok, false);
  assert.match(nonGh.json.error, /not a GitHub repository/i);

  // missing remote exits 2
  const missingRemote = runFinish(["ci", "--remote", "nope", "--json"], repoDir);
  assert.equal(missingRemote.status, 2);
  assert.equal(missingRemote.json.ok, false);
  assert.match(missingRemote.json.error, /not configured/i);

  // invalid --commit ref with a GitHub remote exits 2 (no network call)
  git(repoDir, ["remote", "add", "gh", "https://github.com/testuser/demo-repo.git"]);
  const badCommit = runFinish(["ci", "--remote", "gh", "--commit", "nonexistent-ref", "--json"], repoDir);
  assert.equal(badCommit.status, 2);
  assert.equal(badCommit.json.ok, false);
  assert.match(badCommit.json.error, /Invalid --commit ref/);

  console.log("FINISH_PUSH_CI_TESTS_PASSED: 9/9");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
