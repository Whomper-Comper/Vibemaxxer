#!/usr/bin/env ant
/**
 * finish-push.mjs — Fast, safe GitHub commit/push + post-push cleanup workflow for Antigravity agents.
 *
 * Deployed globally to: %USERPROFILE%\.vibemaxxer\scripts\finish-push.mjs
 * Source of truth     : Agent-Instructions/scripts/finish-push.mjs
 *
 * Subcommands:
 *   audit  Read-only repo status, hygiene check, and cleanup inventory (builds, logs, worktrees).
 *   push   Hygiene check, stage, commit (with agent-written title/summary), push, and post-push audit.
 *   ci     Wait for GitHub Actions runs on a commit (exit 0 pass, 1 fail, 3 pending/none).
 *   clean  Execute explicitly requested cleanup categories (--builds, --logs, --worktrees, --all).
 */

import { parseArgs, usageText } from "./finish-push/args.mjs";
import {
  isForbiddenSecretFile,
  isNoreplyEmail,
  runHygieneChecks,
  runScopedTests,
} from "./finish-push/checks.mjs";
import { pollCiRuns, resolveCommitSha } from "./finish-push/ci.mjs";
import { executeCleanup, runCleanupAudit, sanitizeAuditForOutput } from "./finish-push/cleanup.mjs";
import {
  emitFailure,
  emitOutput,
  printHumanAudit,
  printHumanCi,
  printHumanClean,
  printHumanPush,
} from "./finish-push/output.mjs";
import { buildCommitMessage, handleOptionalPr } from "./finish-push/publish.mjs";
import { parseGithubSlug, resolveRepoInfo } from "./finish-push/repo.mjs";
import { git, normRel, normSlashes } from "./finish-push/util.mjs";

function handleAudit(opts) {
  const info = resolveRepoInfo(opts.repo, opts.remote, opts.branch);
  const candidatePaths = info.statusEntries.map((e) => e.path);
  const hygiene = runHygieneChecks(info.repoRoot, candidatePaths, opts, info.authorEmail);
  const audit = runCleanupAudit(info.repoRoot);
  const noreplyOk = isNoreplyEmail(info.authorEmail);

  const report = {
    ok: true,
    action: "audit",
    repo: normSlashes(info.repoRoot),
    branch: info.branch || "(detached)",
    remote: info.remote,
    remote_exists: info.remoteExists,
    remote_url: info.remoteUrl,
    upstream: info.upstream || null,
    author_email: !info.authorEmail ? null : noreplyOk ? info.authorEmail : "(non-noreply redacted)",
    author_email_noreply: noreplyOk,
    status: {
      clean: info.statusEntries.length === 0,
      changed_count: info.statusEntries.filter((e) => !e.untracked).length,
      untracked_count: info.statusEntries.filter((e) => e.untracked).length,
      ahead: info.ahead,
      behind: info.behind,
      unpushed_commits: info.unpushedCommits,
      files: info.statusEntries.map((e) => `${e.xy} ${e.path}`),
    },
    hygiene,
    cleanup_audit: sanitizeAuditForOutput(audit),
  };

  emitOutput(report, opts, printHumanAudit);
}

function handlePush(opts) {
  const info = resolveRepoInfo(opts.repo, opts.remote, opts.branch);

  if (!info.branch) {
    emitFailure("HEAD is detached; checkout a branch or pass --branch <name>.", { action: "push" }, opts, 2);
  }
  if (!info.remoteExists) {
    emitFailure(`Remote '${info.remote}' is not configured in this repository.`, { action: "push", repo: normSlashes(info.repoRoot) }, opts, 2);
  }

  // Determine which files are in scope for staging/committing
  let scopeEntries = info.statusEntries;
  if (opts.noStage) {
    scopeEntries = info.statusEntries.filter((e) => e.staged);
  } else if (opts.paths.length > 0) {
    const normTargets = opts.paths.map((p) => normRel(p));
    scopeEntries = info.statusEntries.filter((e) => {
      const rp = normRel(e.path);
      return normTargets.some((t) => rp === t || rp.startsWith(t + "/"));
    });
  }

  const candidatePaths = scopeEntries.filter((e) => !e.deleted).map((e) => e.path);
  const hygiene = runHygieneChecks(info.repoRoot, candidatePaths, opts, info.authorEmail);
  if (!hygiene.ok) {
    emitFailure("Pre-push hygiene check failed. Fix findings before pushing.", { action: "push", hygiene }, opts, 1);
  }

  let testResult = null;
  if (opts.runTests) {
    testResult = runScopedTests(info.repoRoot);
    if (!testResult.ok) {
      emitFailure("Pre-push scoped tests failed (--test). Fix failing checks before pushing.", { action: "push", tests: testResult, hygiene }, opts, 1);
    }
  }

  const hasChangesToCommit = scopeEntries.length > 0;
  const msg = buildCommitMessage(opts);
  if (hasChangesToCommit && !msg.title) {
    emitFailure(
      "Commit title required when committing changes. Pass --title \"<summary>\" (plus optional --bullet / --body) or --message-file <path>.",
      { action: "push", pending_files: scopeEntries.length },
      opts,
      2
    );
  }

  const needSetUpstream = !info.upstream;
  const wantInlineClean = opts.cleanBuilds || opts.cleanLogs || opts.cleanWorktrees;

  if (opts.dryRun) {
    const audit = runCleanupAudit(info.repoRoot);
    const report = {
      ok: true,
      action: "push",
      dry_run: true,
      repo: normSlashes(info.repoRoot),
      branch: info.branch,
      remote: info.remote,
      remote_url: info.remoteUrl,
      hygiene,
      tests: testResult,
      commit: hasChangesToCommit
        ? { created: true, sha: null, title: msg.title, files: scopeEntries.map((e) => `${e.xy} ${e.path}`) }
        : { created: false, sha: null, title: null, note: "working tree clean" },
      push: {
        pushed: false,
        already_up_to_date: !hasChangesToCommit && info.ahead === 0 && Boolean(info.upstream),
        set_upstream: needSetUpstream,
        commits_pushed: info.ahead + (hasChangesToCommit ? 1 : 0),
      },
      pr: handleOptionalPr(info, msg, opts),
      cleanup_audit: sanitizeAuditForOutput(audit),
      cleanup_executed: wantInlineClean ? executeCleanup(info.repoRoot, audit, opts) : null,
    };
    emitOutput(report, opts, printHumanPush);
    return;
  }

  // 1. Stage & commit if there are changes in scope
  let commitResult = { created: false, sha: null, title: null, note: "working tree clean" };
  if (hasChangesToCommit) {
    if (!opts.noStage) {
      const addArgs = opts.paths.length > 0 ? ["add", "--", ...opts.paths] : ["add", "-A"];
      const addRes = git(info.repoRoot, addArgs);
      if (!addRes.ok) {
        emitFailure(`git add failed: ${addRes.stderr.trim()}`, { action: "push" }, opts, 1);
      }
    }

    // Defense in depth: re-check exact staged list before committing
    const stagedRes = git(info.repoRoot, ["diff", "--cached", "--name-only", "--diff-filter=ACMR"]);
    const stagedAddedOrModified = stagedRes.ok
      ? stagedRes.stdout.split(/\r?\n/).map((s) => normSlashes(s.trim())).filter(Boolean)
      : [];
    const blockedStaged = stagedAddedOrModified.filter((f) => isForbiddenSecretFile(f));
    if (blockedStaged.length > 0) {
      const unstageArgs = info.hasHead
        ? ["reset", "HEAD", "--", ...blockedStaged]
        : ["rm", "--cached", "--", ...blockedStaged];
      git(info.repoRoot, unstageArgs);
      emitFailure(
        `Blocked secret/policy file(s) from commit (unstaged automatically): ${blockedStaged.join(", ")}`,
        { action: "push", blocked_files: blockedStaged },
        opts,
        1
      );
    }

    const allStagedRes = git(info.repoRoot, ["diff", "--cached", "--name-only"]);
    const allStagedFiles = allStagedRes.ok
      ? allStagedRes.stdout.split(/\r?\n/).map((s) => normSlashes(s.trim())).filter(Boolean)
      : [];

    const diffCached = git(info.repoRoot, ["diff", "--cached", "--quiet"]);
    if (!diffCached.ok) {
      const commitRes = git(info.repoRoot, ["commit", "-F", "-"], { input: msg.full + "\n" });
      if (!commitRes.ok) {
        emitFailure(`git commit failed: ${(commitRes.stderr || commitRes.stdout).trim()}`, { action: "push" }, opts, 1);
      }
      const shaRes = git(info.repoRoot, ["rev-parse", "--short", "HEAD"]);
      commitResult = {
        created: true,
        sha: shaRes.ok ? shaRes.stdout.trim() : "",
        title: msg.title,
        files_committed: allStagedFiles.length,
      };
    } else {
      commitResult = { created: false, sha: null, title: null, note: "nothing staged after add" };
    }
  }

  // 2. Push to remote (never --force)
  const refreshed = resolveRepoInfo(info.repoRoot, info.remote, info.branch);
  const commitsToPush = refreshed.ahead;
  let pushResult;

  if (!commitResult.created && commitsToPush === 0 && Boolean(refreshed.upstream)) {
    pushResult = {
      pushed: false,
      already_up_to_date: true,
      set_upstream: false,
      commits_pushed: 0,
    };
  } else {
    const pushArgs = needSetUpstream
      ? ["push", "-u", info.remote, info.branch]
      : ["push", info.remote, info.branch];
    const pushRes = git(info.repoRoot, pushArgs);
    if (!pushRes.ok) {
      emitFailure(
        `git push failed: ${(pushRes.stderr || pushRes.stdout).trim()}`,
        { action: "push", commit: commitResult, remote: info.remote, branch: info.branch },
        opts,
        1
      );
    }
    pushResult = {
      pushed: true,
      already_up_to_date: false,
      set_upstream: needSetUpstream,
      commits_pushed: Math.max(commitsToPush, commitResult.created ? 1 : 0),
    };
  }

  // 3. Optional PR creation on feature branches (--pr)
  const prResult = handleOptionalPr(info, msg, opts);

  // 4. Post-push read-only cleanup audit (runs AFTER push so remote worktree containment is up to date)
  const audit = runCleanupAudit(info.repoRoot);
  let cleanupExecuted = null;
  if (wantInlineClean) {
    cleanupExecuted = executeCleanup(info.repoRoot, audit, opts);
  }

  const report = {
    ok: true,
    action: "push",
    dry_run: false,
    repo: normSlashes(info.repoRoot),
    branch: info.branch,
    remote: info.remote,
    remote_url: info.remoteUrl,
    hygiene,
    tests: testResult,
    commit: commitResult,
    push: pushResult,
    pr: prResult,
    cleanup_audit: sanitizeAuditForOutput(audit),
    cleanup_executed: cleanupExecuted,
  };

  emitOutput(report, opts, printHumanPush);
}

async function handleCi(opts) {
  const info = resolveRepoInfo(opts.repo, opts.remote, "");
  if (!info.remoteExists) {
    emitFailure(
      `Remote '${info.remote}' is not configured in this repository.`,
      { action: "ci", repo: normSlashes(info.repoRoot) },
      opts,
      2
    );
  }
  const slug = parseGithubSlug(info.remoteUrl);
  if (!slug) {
    emitFailure(
      `Remote '${info.remote}' (${info.remoteUrl}) is not a GitHub repository.`,
      { action: "ci", repo: normSlashes(info.repoRoot) },
      opts,
      2
    );
  }
  const shaRes = resolveCommitSha(info.repoRoot, opts.commit);
  if (!shaRes.ok) {
    emitFailure(shaRes.error, { action: "ci", repo: normSlashes(info.repoRoot), slug }, opts, 2);
  }

  const result = await pollCiRuns({
    slug,
    sha: shaRes.sha,
    timeoutMs: opts.timeoutSecs * 1000,
  });

  if (result.status === "error") {
    emitFailure(
      result.error,
      {
        action: "ci",
        status: "error",
        repo: normSlashes(info.repoRoot),
        slug,
        commit: shaRes.sha,
        elapsed_secs: result.elapsedSecs,
      },
      opts,
      result.exitCode
    );
  }

  const report = {
    ok: result.ok,
    action: "ci",
    status: result.status,
    repo: normSlashes(info.repoRoot),
    slug,
    commit: shaRes.sha,
    elapsed_secs: result.elapsedSecs,
    runs: result.runs,
    failures: result.failures,
  };

  emitOutput(report, opts, printHumanCi);
  if (result.exitCode !== 0) process.exit(result.exitCode);
}

function handleClean(opts) {
  if (!opts.cleanBuilds && !opts.cleanLogs && !opts.cleanWorktrees) {
    emitFailure(
      "Specify at least one cleanup category: --builds, --logs, --worktrees, or --all.",
      { action: "clean" },
      opts,
      2
    );
  }
  const info = resolveRepoInfo(opts.repo, opts.remote, opts.branch);
  const audit = runCleanupAudit(info.repoRoot);
  const cleanResult = executeCleanup(info.repoRoot, audit, opts);

  const report = {
    ok: cleanResult.preserved_exes_verified,
    action: "clean",
    repo: normSlashes(info.repoRoot),
    ...cleanResult,
  };

  emitOutput(report, opts, printHumanClean);
  if (!cleanResult.preserved_exes_verified) process.exit(1);
}

async function main() {
  let opts;
  try {
    opts = parseArgs(process.argv);
  } catch (err) {
    const wantsJson = process.argv.includes("--json");
    emitFailure(err.message, {}, { json: wantsJson }, 2);
  }

  if (opts.help || opts.subcommand === "help" || !opts.subcommand) {
    console.log(usageText());
    process.exit(opts.help || opts.subcommand === "help" ? 0 : 2);
  }

  try {
    if (opts.subcommand === "audit") handleAudit(opts);
    else if (opts.subcommand === "push") handlePush(opts);
    else if (opts.subcommand === "ci") await handleCi(opts);
    else if (opts.subcommand === "clean") handleClean(opts);
    else {
      emitFailure(`Unknown subcommand '${opts.subcommand}'. Expected: audit, push, ci, clean.`, {}, opts, 2);
    }
  } catch (err) {
    emitFailure(String(err && err.message ? err.message : err), { action: opts.subcommand }, opts, 1);
  }
}

main().catch((err) => {
  const wantsJson = process.argv.includes("--json");
  emitFailure(String(err && err.message ? err.message : err), {}, { json: wantsJson }, 1);
});
