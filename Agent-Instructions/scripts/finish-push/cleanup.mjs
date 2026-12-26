// Finds and removes build output, logs and pushed worktrees. Part of ../finish-push.mjs.

import fs from "node:fs";
import path from "node:path";
import { getTrackedFiles, hasTrackedUnder } from "./repo.mjs";
import { formatBytes, git, isInsideDir, normKey, normRel, normSlashes } from "./util.mjs";

const SKIP_WALK_DIRS = new Set([
  ".git",
  "node_modules",
  ".venv",
  "venv",
  ".backups",
  ".worktrees",
]);

const UNTRACKED_BUILD_CACHE_DIRS = new Set([
  ".next",
  ".nuxt",
  ".turbo",
  ".parcel-cache",
  "__pycache__",
  ".pytest_cache",
  ".mypy_cache",
  ".ruff_cache",
  "coverage",
]);

const RUST_RELEASE_INTERMEDIATE_DIRS = new Set([
  "deps",
  "build",
  "incremental",
  ".fingerprint",
  "examples",
]);

const RUST_RELEASE_INTERMEDIATE_EXTS = new Set([
  ".pdb",
  ".rlib",
  ".d",
  ".lib",
  ".exp",
  ".rmeta",
]);

const LOG_TMP_DIRS = new Set(["", "logs", ".logs", "tmp", "temp"]);

function measurePathSize(absPath) {
  let total = 0;
  const stack = [absPath];
  while (stack.length > 0) {
    const current = stack.pop();
    let st;
    try {
      st = fs.lstatSync(current);
    } catch {
      continue;
    }
    if (st.isSymbolicLink()) continue;
    if (st.isFile()) {
      total += st.size;
    } else if (st.isDirectory()) {
      let entries;
      try {
        entries = fs.readdirSync(current);
      } catch {
        continue;
      }
      for (const name of entries) {
        stack.push(path.join(current, name));
      }
    }
  }
  return total;
}

function isUntrackedLogFilename(filename, parentRelLower) {
  const lc = filename.toLowerCase();
  if (lc.endsWith(".log") || /\.log\.\d+$/.test(lc) || lc.includes(".log.")) {
    return true;
  }
  if (
    lc.startsWith("npm-debug.log") ||
    lc.startsWith("yarn-debug.log") ||
    lc.startsWith("yarn-error.log") ||
    lc.startsWith("pnpm-debug.log") ||
    lc.startsWith("ant-debug.log") ||
    lc === "baseline-tests.log"
  ) {
    return true;
  }
  if (lc.endsWith(".tmp") && LOG_TMP_DIRS.has(parentRelLower)) {
    return true;
  }
  return false;
}

function auditBuildsAndLogs(repoRoot, trackedSet) {
  const buildItems = [];
  const preservedExes = [];
  const logItems = [];

  function inspectRustTarget(targetAbs, targetRel) {
    // 1. target/debug (safe to remove if no tracked files inside)
    const debugAbs = path.join(targetAbs, "debug");
    const debugRel = normSlashes(path.join(targetRel, "debug"));
    if (fs.existsSync(debugAbs)) {
      try {
        const st = fs.lstatSync(debugAbs);
        if (!st.isSymbolicLink() && st.isDirectory() && !hasTrackedUnder(trackedSet, debugRel)) {
          const bytes = measurePathSize(debugAbs);
          if (bytes > 0) {
            buildItems.push({
              path: debugRel,
              abs: debugAbs,
              kind: "rust-debug",
              isDir: true,
              bytes,
              human: formatBytes(bytes),
            });
          }
        }
      } catch {
        // Skip unreadable entries
      }
    }

    // 2. target/release — strictly surgical, preserving *.exe and *.dll
    const releaseAbs = path.join(targetAbs, "release");
    const releaseRel = normSlashes(path.join(targetRel, "release"));
    if (fs.existsSync(releaseAbs)) {
      let entries = [];
      try {
        const rst = fs.lstatSync(releaseAbs);
        if (!rst.isSymbolicLink() && rst.isDirectory()) {
          entries = fs.readdirSync(releaseAbs);
        }
      } catch {
        entries = [];
      }
      for (const name of entries) {
        const childAbs = path.join(releaseAbs, name);
        const childRel = normSlashes(path.join(releaseRel, name));
        let st;
        try {
          st = fs.lstatSync(childAbs);
        } catch {
          continue;
        }
        if (st.isSymbolicLink()) continue;
        const lc = name.toLowerCase();
        if (st.isFile() && (lc.endsWith(".exe") || lc.endsWith(".dll"))) {
          preservedExes.push({ path: childRel, abs: childAbs, bytes: st.size, human: formatBytes(st.size) });
          continue;
        }
        if (st.isDirectory() && RUST_RELEASE_INTERMEDIATE_DIRS.has(lc)) {
          if (!hasTrackedUnder(trackedSet, childRel)) {
            const bytes = measurePathSize(childAbs);
            if (bytes > 0) {
              buildItems.push({
                path: childRel,
                abs: childAbs,
                kind: "rust-release-intermediate",
                isDir: true,
                bytes,
                human: formatBytes(bytes),
              });
            }
          }
        } else if (st.isFile()) {
          const ext = path.extname(lc);
          if (RUST_RELEASE_INTERMEDIATE_EXTS.has(ext) && !trackedSet.has(normRel(childRel)) && st.size > 0) {
            buildItems.push({
              path: childRel,
              abs: childAbs,
              kind: "rust-release-intermediate",
              isDir: false,
              bytes: st.size,
              human: formatBytes(st.size),
            });
          }
        }
      }
    }
  }

  function walk(dirAbs, relDir, depth) {
    if (depth > 4) return;
    let entries;
    try {
      entries = fs.readdirSync(dirAbs);
    } catch {
      return;
    }

    const parentRelLower = normSlashes(relDir).toLowerCase();

    for (const name of entries) {
      const childAbs = path.join(dirAbs, name);
      const childRel = relDir ? normSlashes(path.join(relDir, name)) : name;
      let st;
      try {
        st = fs.lstatSync(childAbs);
      } catch {
        continue;
      }
      if (st.isSymbolicLink()) continue;

      const lc = name.toLowerCase();
      if (st.isDirectory()) {
        if (SKIP_WALK_DIRS.has(lc)) continue;

        if (lc === "target") {
          const isCargoTarget =
            fs.existsSync(path.join(dirAbs, "Cargo.toml")) ||
            fs.existsSync(path.join(childAbs, "debug")) ||
            fs.existsSync(path.join(childAbs, "release")) ||
            fs.existsSync(path.join(childAbs, "CACHEDIR.TAG"));
          if (isCargoTarget) {
            inspectRustTarget(childAbs, childRel);
            continue;
          }
        }

        if (UNTRACKED_BUILD_CACHE_DIRS.has(lc)) {
          if (!hasTrackedUnder(trackedSet, childRel)) {
            const bytes = measurePathSize(childAbs);
            if (bytes > 0) {
              buildItems.push({
                path: childRel,
                abs: childAbs,
                kind: "build-cache",
                isDir: true,
                bytes,
                human: formatBytes(bytes),
              });
            }
          }
          continue;
        }

        if (lc === "dist") {
          let distEntries = [];
          try {
            distEntries = fs.readdirSync(childAbs);
          } catch {
            distEntries = [];
          }
          for (const dName of distEntries) {
            if (!dName.toLowerCase().startsWith("stage-")) continue;
            const stageAbs = path.join(childAbs, dName);
            const stageRel = normSlashes(path.join(childRel, dName));
            try {
              const sst = fs.lstatSync(stageAbs);
              if (!sst.isSymbolicLink() && sst.isDirectory() && !hasTrackedUnder(trackedSet, stageRel)) {
                const bytes = measurePathSize(stageAbs);
                if (bytes > 0) {
                  buildItems.push({
                    path: stageRel,
                    abs: stageAbs,
                    kind: "stage-dist",
                    isDir: true,
                    bytes,
                    human: formatBytes(bytes),
                  });
                }
              }
            } catch {
              // Skip
            }
          }
          continue;
        }

        walk(childAbs, childRel, depth + 1);
      } else if (st.isFile() && depth <= 3) {
        if (!trackedSet.has(normRel(childRel)) && isUntrackedLogFilename(name, parentRelLower)) {
          logItems.push({
            path: childRel,
            abs: childAbs,
            bytes: st.size,
            human: formatBytes(st.size),
          });
        }
      }
    }
  }

  walk(repoRoot, "", 0);

  buildItems.sort((a, b) => b.bytes - a.bytes || a.path.localeCompare(b.path));
  logItems.sort((a, b) => b.bytes - a.bytes || a.path.localeCompare(b.path));
  preservedExes.sort((a, b) => a.path.localeCompare(b.path));

  const buildBytes = buildItems.reduce((sum, i) => sum + i.bytes, 0);
  const logBytes = logItems.reduce((sum, i) => sum + i.bytes, 0);

  return {
    builds: {
      count: buildItems.length,
      bytes: buildBytes,
      human: formatBytes(buildBytes),
      items: buildItems,
      preserved_exes: preservedExes,
    },
    logs: {
      count: logItems.length,
      bytes: logBytes,
      human: formatBytes(logBytes),
      items: logItems,
    },
  };
}

function parseWorktreePorcelain(stdout) {
  const blocks = [];
  let current = null;
  for (const rawLine of stdout.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) {
      if (current) {
        blocks.push(current);
        current = null;
      }
      continue;
    }
    if (line.startsWith("worktree ")) {
      if (current) blocks.push(current);
      current = {
        path: path.resolve(line.slice("worktree ".length).trim()),
        head: "",
        branch: "",
        detached: false,
        bare: false,
        locked: false,
        prunable: false,
      };
    } else if (current) {
      if (line.startsWith("HEAD ")) {
        current.head = line.slice("HEAD ".length).trim();
      } else if (line.startsWith("branch ")) {
        current.branch = line.slice("branch ".length).trim().replace(/^refs\/heads\//, "");
      } else if (line === "detached") {
        current.detached = true;
      } else if (line === "bare") {
        current.bare = true;
      } else if (line === "locked" || line.startsWith("locked ")) {
        current.locked = true;
      } else if (line === "prunable" || line.startsWith("prunable ")) {
        current.prunable = true;
      }
    }
  }
  if (current) blocks.push(current);
  return blocks;
}

function auditWorktrees(repoRoot) {
  const res = git(repoRoot, ["worktree", "list", "--porcelain"]);
  if (!res.ok) {
    return { removable: [], prunable: [], skipped: [] };
  }
  const all = parseWorktreePorcelain(res.stdout);
  const currentKey = normKey(repoRoot);
  const removable = [];
  const prunable = [];
  const skipped = [];

  for (let i = 0; i < all.length; i++) {
    const wt = all[i];
    // Never touch the main checkout (index 0) or the active repo checkout
    if (i === 0 || normKey(wt.path) === currentKey) continue;

    if (wt.prunable || !fs.existsSync(wt.path)) {
      prunable.push({
        path: normSlashes(wt.path),
        branch: wt.branch || (wt.detached ? "(detached)" : ""),
        reason: "stale/missing worktree directory (prunable metadata)",
      });
      continue;
    }

    if (wt.locked) {
      skipped.push({
        path: normSlashes(wt.path),
        branch: wt.branch || (wt.detached ? "(detached)" : ""),
        head: wt.head ? wt.head.slice(0, 8) : "",
        reason: "worktree is locked",
      });
      continue;
    }

    const stRes = git(wt.path, ["status", "--porcelain=v1", "-uall"]);
    if (!stRes.ok) {
      skipped.push({
        path: normSlashes(wt.path),
        branch: wt.branch || (wt.detached ? "(detached)" : ""),
        head: wt.head ? wt.head.slice(0, 8) : "",
        reason: "unable to inspect git status in worktree",
      });
      continue;
    }
    if (stRes.stdout.trim().length > 0) {
      const dirtyCount = stRes.stdout.split(/\r?\n/).filter((l) => l.length >= 4).length;
      skipped.push({
        path: normSlashes(wt.path),
        branch: wt.branch || (wt.detached ? "(detached)" : ""),
        head: wt.head ? wt.head.slice(0, 8) : "",
        reason: `has ${dirtyCount} uncommitted/untracked change(s)`,
      });
      continue;
    }

    if (!wt.head) {
      skipped.push({
        path: normSlashes(wt.path),
        branch: wt.branch || "",
        head: "",
        reason: "missing HEAD commit",
      });
      continue;
    }

    const containsRes = git(repoRoot, ["branch", "-r", "--contains", wt.head]);
    const remoteMatches = containsRes.ok
      ? containsRes.stdout.split(/\r?\n/).map((s) => s.trim()).filter(Boolean)
      : [];

    if (remoteMatches.length === 0) {
      skipped.push({
        path: normSlashes(wt.path),
        branch: wt.branch || (wt.detached ? "(detached)" : ""),
        head: wt.head.slice(0, 8),
        reason: "HEAD commit is not on any remote branch (unpushed/unmerged)",
      });
      continue;
    }

    removable.push({
      path: normSlashes(wt.path),
      abs: wt.path,
      branch: wt.branch || "(detached)",
      head: wt.head.slice(0, 8),
      remote_refs: remoteMatches,
    });
  }

  return { removable, prunable, skipped };
}

export function runCleanupAudit(repoRoot) {
  const trackedSet = getTrackedFiles(repoRoot);
  const { builds, logs } = auditBuildsAndLogs(repoRoot, trackedSet);
  const worktrees = auditWorktrees(repoRoot);

  const hasCandidates =
    builds.count > 0 ||
    logs.count > 0 ||
    worktrees.removable.length > 0 ||
    worktrees.prunable.length > 0;

  return {
    has_candidates: hasCandidates,
    ask_user: hasCandidates,
    has_skipped_worktrees: worktrees.skipped.length > 0,
    builds,
    logs,
    worktrees,
    _trackedSet: trackedSet,
  };
}

export function sanitizeAuditForOutput(audit) {
  return {
    has_candidates: audit.has_candidates,
    ask_user: audit.ask_user,
    has_skipped_worktrees: audit.has_skipped_worktrees,
    builds: {
      count: audit.builds.count,
      bytes: audit.builds.bytes,
      human: audit.builds.human,
      items: audit.builds.items.map((i) => ({ path: i.path, kind: i.kind, human: i.human, bytes: i.bytes })),
      preserved_exes: audit.builds.preserved_exes.map((e) => ({ path: e.path, human: e.human })),
    },
    logs: {
      count: audit.logs.count,
      bytes: audit.logs.bytes,
      human: audit.logs.human,
      items: audit.logs.items.map((i) => ({ path: i.path, human: i.human, bytes: i.bytes })),
    },
    worktrees: {
      removable: audit.worktrees.removable.map((w) => ({ path: w.path, branch: w.branch, head: w.head })),
      prunable: audit.worktrees.prunable,
      skipped: audit.worktrees.skipped,
    },
  };
}

export function executeCleanup(repoRoot, audit, opts) {
  const result = {
    dry_run: opts.dryRun,
    requested: {
      builds: opts.cleanBuilds,
      logs: opts.cleanLogs,
      worktrees: opts.cleanWorktrees,
    },
    reclaimed_bytes: 0,
    reclaimed_human: "0 B",
    builds_removed: [],
    logs_removed: [],
    worktrees_removed: [],
    worktrees_pruned: false,
    skipped_locked: [],
    skipped_worktrees: audit.worktrees.skipped,
    preserved_exes_verified: true,
    preserved_exes: audit.builds.preserved_exes.map((e) => e.path),
  };

  const trackedSet = audit._trackedSet || getTrackedFiles(repoRoot);

  // 1. Surgical build cleanup (strictly inside repoRoot, preserving target/release/*.exe)
  if (opts.cleanBuilds) {
    const preExeSnapshots = audit.builds.preserved_exes.map((e) => ({ path: e.path, abs: e.abs, bytes: e.bytes }));
    for (const item of audit.builds.items) {
      if (!isInsideDir(repoRoot, item.abs)) continue;
      if (item.isDir && hasTrackedUnder(trackedSet, item.path)) continue;
      if (!item.isDir && trackedSet.has(normRel(item.path))) continue;
      let st;
      try {
        st = fs.lstatSync(item.abs);
      } catch {
        continue;
      }
      if (st.isSymbolicLink()) continue;

      if (opts.dryRun) {
        result.builds_removed.push(item.path);
        result.reclaimed_bytes += item.bytes;
        continue;
      }

      try {
        fs.rmSync(item.abs, { recursive: item.isDir, force: true });
        result.builds_removed.push(item.path);
        result.reclaimed_bytes += item.bytes;
      } catch (err) {
        result.skipped_locked.push({ path: item.path, error: String(err.message || err) });
      }
    }

    if (!opts.dryRun) {
      for (const exe of preExeSnapshots) {
        try {
          const st = fs.statSync(exe.abs);
          if (!st.isFile() || st.size <= 0) {
            result.preserved_exes_verified = false;
          }
        } catch {
          result.preserved_exes_verified = false;
        }
      }
    }
  }

  // 2. Untracked logs cleanup (strictly inside repoRoot, never tracked files)
  if (opts.cleanLogs) {
    for (const item of audit.logs.items) {
      if (!isInsideDir(repoRoot, item.abs)) continue;
      if (trackedSet.has(normRel(item.path))) continue;
      let st;
      try {
        st = fs.lstatSync(item.abs);
      } catch {
        continue;
      }
      if (st.isSymbolicLink() || !st.isFile()) continue;

      if (opts.dryRun) {
        result.logs_removed.push(item.path);
        result.reclaimed_bytes += item.bytes;
        continue;
      }

      try {
        fs.unlinkSync(item.abs);
        result.logs_removed.push(item.path);
        result.reclaimed_bytes += item.bytes;
      } catch (err) {
        result.skipped_locked.push({ path: item.path, error: String(err.message || err) });
      }
    }
  }

  // 3. Worktree cleanup (never --force; re-verifies clean & remote-pushed)
  if (opts.cleanWorktrees) {
    for (const wt of audit.worktrees.removable) {
      if (opts.dryRun) {
        result.worktrees_removed.push(wt.path);
        continue;
      }
      // Re-verify immediately before removal
      const stRes = git(wt.abs, ["status", "--porcelain=v1", "-uall"]);
      if (!stRes.ok || stRes.stdout.trim().length > 0) {
        result.skipped_worktrees.push({ path: wt.path, branch: wt.branch, head: wt.head, reason: "became dirty before removal" });
        continue;
      }
      const rmRes = git(repoRoot, ["worktree", "remove", wt.abs]);
      if (rmRes.ok) {
        result.worktrees_removed.push(wt.path);
      } else {
        result.skipped_locked.push({ path: wt.path, error: rmRes.stderr.trim() || "git worktree remove failed" });
      }
    }
    if (audit.worktrees.removable.length > 0 || audit.worktrees.prunable.length > 0) {
      if (opts.dryRun) {
        result.worktrees_pruned = true;
      } else {
        const pruneRes = git(repoRoot, ["worktree", "prune"]);
        result.worktrees_pruned = pruneRes.ok;
      }
    }
  }

  result.reclaimed_human = formatBytes(result.reclaimed_bytes);
  return result;
}
