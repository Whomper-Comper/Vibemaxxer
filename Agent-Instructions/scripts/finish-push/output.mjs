// Printed and JSON results. Part of ../finish-push.mjs.

export function printHumanAudit(report) {
  console.log(`Repo    : ${report.repo}`);
  console.log(`Branch  : ${report.branch || "(detached)"} -> ${report.remote} (${report.remote_url || "no remote"})`);
  console.log(`Status  : ${report.status.changed_count} changed, ${report.status.untracked_count} untracked, ${report.status.ahead} ahead / ${report.status.behind} behind`);
  console.log(`Hygiene : built-in=${report.hygiene.built_in}, tesla=${report.hygiene.tesla}`);
  if (report.hygiene.errors.length > 0) {
    for (const e of report.hygiene.errors) console.log(`  [ERR ] (${e.rule}) ${e.path}: ${e.message}`);
  }
  if (report.hygiene.warnings.length > 0) {
    for (const w of report.hygiene.warnings) console.log(`  [WARN] (${w.rule}) ${w.path}: ${w.message}`);
  }
  printHumanCleanupSummary(report.cleanup_audit);
}

function printHumanCleanupSummary(c) {
  console.log(`Cleanup : builds=${c.builds.human} (${c.builds.count} item(s), ${c.builds.preserved_exes.length} release .exe/.dll preserved) | logs=${c.logs.human} (${c.logs.count} file(s)) | worktrees=${c.worktrees.removable.length} removable, ${c.worktrees.prunable.length} prunable, ${c.worktrees.skipped.length} skipped`);
  for (const b of c.builds.items.slice(0, 8)) {
    console.log(`  [build] ${b.path} (${b.human})`);
  }
  if (c.builds.items.length > 8) console.log(`  [build] ... and ${c.builds.items.length - 8} more`);
  for (const l of c.logs.items.slice(0, 8)) {
    console.log(`  [log  ] ${l.path} (${l.human})`);
  }
  for (const w of c.worktrees.removable) {
    console.log(`  [wt ok] ${w.path} (${w.branch} @ ${w.head})`);
  }
  for (const w of c.worktrees.skipped) {
    console.log(`  [wt ! ] ${w.path} — ${w.reason}`);
  }
}

export function printHumanPush(report) {
  const tag = report.dry_run ? "[DRY RUN] " : "";
  console.log(`${tag}Repo    : ${report.repo}`);
  console.log(`${tag}Target  : ${report.remote}/${report.branch} (${report.remote_url})`);
  console.log(`${tag}Hygiene : built-in=${report.hygiene.built_in}, tesla=${report.hygiene.tesla}`);
  if (report.commit.created) {
    console.log(`${tag}Commit  : ${report.commit.sha || "(planned)"} — ${report.commit.title}`);
  } else {
    console.log(`${tag}Commit  : none (${report.commit.note || "working tree clean"})`);
  }
  if (report.push.pushed) {
    console.log(`${tag}Push    : OK (${report.push.commits_pushed} commit(s) pushed)`);
  } else if (report.push.already_up_to_date) {
    console.log(`${tag}Push    : already up to date`);
  } else if (report.dry_run) {
    console.log(`${tag}Push    : planned -> git push ${report.push.set_upstream ? "-u " : ""}${report.remote} ${report.branch}`);
  }
  if (report.tests) {
    console.log(`${tag}Tests   : ${report.tests.ok ? "PASS" : "FAIL"} (${report.tests.summary || ""})`);
  }
  if (report.pr) {
    if (report.pr.url) console.log(`${tag}PR      : ${report.pr.existing ? "existing" : "created"} -> ${report.pr.url}`);
    else if (report.pr.skipped) console.log(`${tag}PR      : skipped (${report.pr.reason})`);
    else if (report.pr.error) console.log(`${tag}PR      : error (${report.pr.error})`);
  }
  if (report.cleanup_audit) {
    printHumanCleanupSummary(report.cleanup_audit);
  }
  if (report.cleanup_executed) {
    printHumanClean(report.cleanup_executed);
  }
}

export function printHumanClean(clean) {
  const tag = clean.dry_run ? "[DRY RUN] " : "";
  console.log(`${tag}Reclaimed: ${clean.reclaimed_human} (builds: ${clean.builds_removed.length}, logs: ${clean.logs_removed.length}, worktrees: ${clean.worktrees_removed.length}, pruned: ${clean.worktrees_pruned})`);
  if (clean.preserved_exes.length > 0) {
    console.log(`${tag}Preserved EXEs (${clean.preserved_exes_verified ? "verified" : "CHECK FAILED"}): ${clean.preserved_exes.join(", ")}`);
  }
  if (clean.skipped_locked.length > 0) {
    for (const s of clean.skipped_locked) console.log(`  [locked] ${s.path}: ${s.error}`);
  }
  if (clean.skipped_worktrees.length > 0) {
    for (const w of clean.skipped_worktrees) console.log(`  [wt kept] ${w.path} — ${w.reason}`);
  }
}

export function printHumanCi(report) {
  const shortSha = String(report.commit || "").slice(0, 7);
  if (report.status === "passed") {
    const names = report.runs.map((r) => r.name).join(", ");
    console.log(`CI PASS (${shortSha}): ${report.runs.length} workflow(s) passed (${names}) (${report.elapsed_secs}s)`);
    return;
  }
  if (report.status === "failed") {
    const total = report.runs.length;
    const passed = report.runs.filter((r) => r.status === "completed" && ["success", "skipped", "neutral"].includes(r.conclusion)).length;
    const failed = report.runs.filter((r) => r.status === "completed" && !["success", "skipped", "neutral"].includes(r.conclusion)).length;
    console.log(`CI FAIL (${shortSha}): ${passed}/${total} passed, ${failed} failed (${report.elapsed_secs}s)`);
    for (const f of report.failures || []) {
      const label = [f.workflow, f.job, f.step].filter(Boolean).join(" / ");
      const tail = f.url ? ` -> ${f.url}` : "";
      console.log(`  - ${label} (${f.conclusion})${tail}`);
    }
    return;
  }
  if (report.status === "pending") {
    const runningRuns = report.runs.filter((r) => r.status !== "completed");
    const done = report.runs.length - runningRuns.length;
    const names = runningRuns.map((r) => r.name).join(", ");
    console.log(`CI PENDING (${shortSha}): ${runningRuns.length} running (${names}), ${done}/${report.runs.length} done after ${report.elapsed_secs}s`);
    return;
  }
  console.log(`CI PENDING (${shortSha}): no GitHub Actions runs started after ${report.elapsed_secs}s`);
}

export function emitOutput(obj, opts, humanFn) {
  if (opts.json) {
    process.stdout.write(JSON.stringify(obj) + "\n");
  } else {
    humanFn(obj);
  }
}

export function emitFailure(message, details, opts, exitCode = 1) {
  if (opts.json) {
    process.stdout.write(JSON.stringify({ ok: false, error: message, ...details }) + "\n");
  } else {
    console.error(`ERROR: ${message}`);
    if (details && details.hygiene) {
      for (const e of details.hygiene.errors || []) {
        console.error(`  [ERR ] (${e.rule}) ${e.path}: ${e.message}`);
      }
    }
  }
  process.exit(exitCode);
}
