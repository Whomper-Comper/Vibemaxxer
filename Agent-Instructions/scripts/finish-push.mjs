#!/usr/bin/env ant
/**
 * finish-push.mjs — Fast, safe GitHub commit/push + post-push cleanup workflow for Antigravity agents.
 *
 * Deployed globally to: %USERPROFILE%\.gemini\config\scripts\finish-push.mjs
 * Source of truth     : Agent-Instructions/scripts/finish-push.mjs
 *
 * Subcommands:
 *   audit  Read-only repo status, hygiene check, and cleanup inventory (builds, logs, worktrees).
 *   push   Hygiene check, stage, commit (with agent-written title/summary), push, and post-push audit.
 *   clean  Execute explicitly requested cleanup categories (--builds, --logs, --worktrees, --all).
 */

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const IS_WIN = process.platform === "win32";
const AGENTS_MD_MAX_BYTES = 24000;
const AGENTS_MD_WARN_BYTES = 19000;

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

function usageText() {
  return `Usage:
  ant finish-push.mjs <audit|push|clean> [options]

Subcommands:
  audit                      Read-only status, hygiene check, and build/log/worktree cleanup audit.
  push                       Pre-check, stage, commit with title/summary, push, and cleanup audit.
  clean                      Delete user-approved categories (--builds, --logs, --worktrees, --all).

Push Options:
  --repo <dir>               Target repository directory (default: cwd)
  --title <text>             Commit title / GitHub change name (required when committing changes)
  --body <text>              Commit description paragraph (repeatable)
  --bullet <text>            Change bullet formatted as "- <text>" (repeatable; PS 5.1 friendly)
  --message-file <path>      Read full UTF-8 commit message from file (line 1 = title, rest = body)
  --path <p>                 Stage only specific path(s) (repeatable; default stages all non-ignored)
  --paths <a,b,...>          Comma-separated paths to stage
  --no-stage                 Commit only already-staged changes
  --remote <name>            Remote name (default: tracked upstream remote or origin)
  --branch <name>            Branch to push (default: current branch)
  --skip-hygiene             Skip external Tesla hygiene (built-in secret blocklist still runs)
  --strict-hygiene           Fail push on hygiene warnings as well as errors
  --strict-email             Fail push if git user.email is not a @users.noreply.github.com address
  --test                     Run prebuilt tesla run --changed --json before committing/pushing
  --pr                       Create (or link existing) GitHub PR via gh CLI on feature branches
  --pr-base <branch>         Target base branch for --pr (optional; defaults to repo default)
  --pr-draft                 Open the --pr pull request as a draft
  --clean-builds             Opt-in post-push surgical build cleanup (only if requested upfront)
  --clean-logs               Opt-in post-push untracked log cleanup (only if requested upfront)
  --clean-worktrees          Opt-in post-push clean worktree cleanup (only if requested upfront)
  --clean-all                Shorthand for --clean-builds --clean-logs --clean-worktrees
  --dry-run, -n              Preview without mutating Git or disk
  --json                     Emit compact JSON to stdout

Clean Options:
  --repo <dir>               Target repository directory (default: cwd)
  --builds                   Clean Rust target/debug + release intermediates + untracked build caches
  --logs                     Clean untracked *.log and temp log files inside the repo
  --worktrees                Remove verified-clean, remote-pushed secondary worktrees + prune
  --all                      Shorthand for --builds --logs --worktrees
  --dry-run, -n              Preview exact deletions without modifying disk
  --json                     Emit compact JSON to stdout`;
}

function normSlashes(p) {
  return String(p || "").replace(/\\/g, "/");
}

function normKey(p) {
  const resolved = normSlashes(path.resolve(p)).replace(/\/+$/, "");
  return IS_WIN ? resolved.toLowerCase() : resolved;
}

function normRel(rel) {
  const cleaned = normSlashes(rel).replace(/^\.\/+/, "").replace(/\/+$/, "");
  return IS_WIN ? cleaned.toLowerCase() : cleaned;
}

function isInsideDir(parentDir, candidatePath) {
  const parent = normKey(parentDir);
  const child = normKey(candidatePath);
  return child === parent || child.startsWith(parent + "/");
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return idx === 0 ? `${Math.round(val)} B` : `${val.toFixed(val >= 100 ? 0 : 1)} ${units[idx]}`;
}

function sanitizeRemoteUrl(url) {
  if (!url) return "";
  return String(url).trim().replace(/\/\/[^/@\s]+@/g, "//***@");
}

function git(cwd, args, opts = {}) {
  const res = spawnSync("git", ["-C", cwd, "-c", "core.quotepath=false", ...args], {
    encoding: "utf8",
    windowsHide: true,
    maxBuffer: 32 * 1024 * 1024,
    ...opts,
  });
  return {
    ok: !res.error && res.status === 0,
    status: res.status ?? -1,
    stdout: res.stdout || "",
    stderr: res.stderr || (res.error ? String(res.error.message || res.error) : ""),
  };
}

function parseArgs(argv) {
  const opts = {
    subcommand: "",
    repo: process.cwd(),
    title: "",
    bodies: [],
    bullets: [],
    messageFile: "",
    paths: [],
    noStage: false,
    remote: "",
    branch: "",
    skipHygiene: false,
    strictHygiene: false,
    strictEmail: false,
    runTests: false,
    createPr: false,
    prBase: "",
    prDraft: false,
    cleanBuilds: false,
    cleanLogs: false,
    cleanWorktrees: false,
    dryRun: false,
    json: false,
    help: false,
  };

  const valueFlags = new Set([
    "--repo",
    "--title",
    "--body",
    "--bullet",
    "--message-file",
    "--path",
    "--paths",
    "--remote",
    "--branch",
    "--pr-base",
  ]);

  const raw = argv.slice(2);
  for (let i = 0; i < raw.length; i++) {
    let token = raw[i];
    let inlineVal = null;
    if (token.startsWith("--") && token.includes("=")) {
      const eq = token.indexOf("=");
      inlineVal = token.slice(eq + 1);
      token = token.slice(0, eq);
    }

    const nextVal = () => {
      if (inlineVal !== null) return inlineVal;
      if (i + 1 >= raw.length) {
        throw new Error(`Missing value for flag: ${token}`);
      }
      return raw[++i];
    };

    if (token === "--help" || token === "-h") {
      opts.help = true;
    } else if (token === "--dry-run" || token === "-n") {
      opts.dryRun = true;
    } else if (token === "--json") {
      opts.json = true;
    } else if (token === "--no-stage") {
      opts.noStage = true;
    } else if (token === "--skip-hygiene") {
      opts.skipHygiene = true;
    } else if (token === "--strict-hygiene") {
      opts.strictHygiene = true;
    } else if (token === "--strict-email") {
      opts.strictEmail = true;
    } else if (token === "--test") {
      opts.runTests = true;
    } else if (token === "--pr") {
      opts.createPr = true;
    } else if (token === "--pr-draft") {
      opts.prDraft = true;
    } else if (token === "--builds" || token === "--clean-builds") {
      opts.cleanBuilds = true;
    } else if (token === "--logs" || token === "--clean-logs") {
      opts.cleanLogs = true;
    } else if (token === "--worktrees" || token === "--clean-worktrees") {
      opts.cleanWorktrees = true;
    } else if (token === "--all" || token === "--clean-all") {
      opts.cleanBuilds = true;
      opts.cleanLogs = true;
      opts.cleanWorktrees = true;
    } else if (valueFlags.has(token)) {
      const val = nextVal();
      if (token === "--repo") opts.repo = val;
      else if (token === "--title") opts.title = val;
      else if (token === "--body") opts.bodies.push(val);
      else if (token === "--bullet") opts.bullets.push(val);
      else if (token === "--message-file") opts.messageFile = val;
      else if (token === "--path") opts.paths.push(val);
      else if (token === "--paths") {
        for (const p of val.split(",").map((s) => s.trim()).filter(Boolean)) {
          opts.paths.push(p);
        }
      } else if (token === "--remote") opts.remote = val;
      else if (token === "--branch") opts.branch = val;
      else if (token === "--pr-base") opts.prBase = val;
    } else if (token.startsWith("-")) {
      throw new Error(`Unknown flag: ${token}`);
    } else if (!opts.subcommand) {
      opts.subcommand = token.toLowerCase();
    } else {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
  }

  return opts;
}

function isForbiddenSecretFile(relPath) {
  const norm = normSlashes(relPath).toLowerCase();
  const fname = norm.split("/").pop() || norm;
  if (fname === ".env") return true;
  if (
    fname.startsWith(".env.") &&
    !fname.includes("example") &&
    !fname.includes("sample") &&
    !fname.includes("template")
  ) {
    return true;
  }
  if (fname === "access-policy.toml" || fname === "bot-panel-config.json") {
    return true;
  }
  if (
    (fname.endsWith(".pem") || fname.endsWith(".key") || fname.endsWith(".p12") || fname.endsWith(".pfx")) &&
    !fname.includes("example") &&
    !fname.includes("sample")
  ) {
    return true;
  }
  if (fname === "id_rsa" || fname === "id_ed25519" || fname === "id_ecdsa") {
    return true;
  }
  return false;
}

function parsePorcelainStatus(stdout) {
  const entries = [];
  for (const line of stdout.split(/\r?\n/)) {
    if (line.length < 4) continue;
    const x = line[0];
    const y = line[1];
    let rawPath = line.slice(3);
    if (rawPath.includes(" -> ")) {
      rawPath = rawPath.split(" -> ").pop();
    }
    if (rawPath.startsWith('"') && rawPath.endsWith('"')) {
      rawPath = rawPath.slice(1, -1);
    }
    const rel = normSlashes(rawPath);
    entries.push({
      xy: x + y,
      staged: x !== " " && x !== "?",
      unstaged: y !== " " && x !== "?",
      untracked: x === "?" && y === "?",
      deleted: x === "D" || y === "D",
      path: rel,
    });
  }
  return entries;
}

function resolveRepoInfo(inputDir, requestedRemote, requestedBranch) {
  const absInput = path.resolve(inputDir);
  if (!fs.existsSync(absInput)) {
    throw new Error(`Target directory does not exist: ${absInput}`);
  }
  const topRes = git(absInput, ["rev-parse", "--show-toplevel"]);
  if (!topRes.ok) {
    throw new Error(`Not inside a Git repository: ${absInput}`);
  }
  const repoRoot = path.resolve(topRes.stdout.trim());

  const branchRes = git(repoRoot, ["branch", "--show-current"]);
  const currentBranch = branchRes.ok ? branchRes.stdout.trim() : "";
  const branch = requestedBranch || currentBranch;

  const hasHead = git(repoRoot, ["rev-parse", "--verify", "HEAD"]).ok;

  let upstream = "";
  if (hasHead) {
    const upRes = git(repoRoot, ["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]);
    if (upRes.ok) upstream = upRes.stdout.trim();
  }

  let remote = requestedRemote;
  if (!remote && branch) {
    const cfgRemote = git(repoRoot, ["config", `branch.${branch}.remote`]);
    if (cfgRemote.ok && cfgRemote.stdout.trim()) {
      remote = cfgRemote.stdout.trim();
    }
  }
  const remotesRes = git(repoRoot, ["remote"]);
  const remotes = remotesRes.ok
    ? remotesRes.stdout.split(/\r?\n/).map((s) => s.trim()).filter(Boolean)
    : [];
  if (!remote) {
    if (remotes.includes("origin")) remote = "origin";
    else if (remotes.length === 1) remote = remotes[0];
    else remote = "origin";
  }

  const remoteUrlRes = remote ? git(repoRoot, ["remote", "get-url", remote]) : { ok: false, stdout: "" };
  const remoteExists = remoteUrlRes.ok;
  const remoteUrl = remoteExists ? sanitizeRemoteUrl(remoteUrlRes.stdout) : "";

  const statusRes = git(repoRoot, ["status", "--porcelain=v1", "-uall"]);
  const statusEntries = statusRes.ok ? parsePorcelainStatus(statusRes.stdout) : [];

  let ahead = 0;
  let behind = 0;
  let unpushedCommits = [];
  if (hasHead && upstream) {
    const abRes = git(repoRoot, ["rev-list", "--left-right", "--count", `${upstream}...HEAD`]);
    if (abRes.ok) {
      const parts = abRes.stdout.trim().split(/\s+/);
      behind = Number(parts[0] || 0);
      ahead = Number(parts[1] || 0);
    }
    if (ahead > 0) {
      const logRes = git(repoRoot, ["log", "--oneline", `${upstream}..HEAD`]);
      if (logRes.ok) {
        unpushedCommits = logRes.stdout.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
      }
    }
  } else if (hasHead && !upstream) {
    const logRes = git(repoRoot, ["log", "--oneline", "-n", "10", "HEAD"]);
    if (logRes.ok) {
      unpushedCommits = logRes.stdout.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
      ahead = unpushedCommits.length;
    }
  }

  const authorEmailRes = git(repoRoot, ["config", "user.email"]);
  const authorEmail = authorEmailRes.ok ? authorEmailRes.stdout.trim() : "";

  return {
    repoRoot,
    branch,
    hasHead,
    upstream,
    remote,
    remoteExists,
    remoteUrl,
    statusEntries,
    ahead,
    behind,
    unpushedCommits,
    authorEmail,
  };
}

function findTeslaBinary(repoRoot) {
  const teslaExe = IS_WIN ? "tesla.exe" : "tesla";
  const legacyExe = IS_WIN ? "vibetest.exe" : "vibetest";
  const homeUtils = path.join(os.homedir(), "Downloads", "Vibecode-QOL", "utils");
  const candidates = [
    path.join(repoRoot, "utils", "tesla", "target", "release", teslaExe),
    path.join(repoRoot, "utils", "tesla", "target", "debug", teslaExe),
    path.join(homeUtils, "tesla", "target", "release", teslaExe),
    path.join(homeUtils, "tesla", "target", "debug", teslaExe),
    path.join(repoRoot, "utils", "vibetest", "target", "release", legacyExe),
    path.join(homeUtils, "vibetest", "target", "release", legacyExe),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  for (const cmd of ["tesla", "vibetest"]) {
    const probe = spawnSync(cmd, ["--help"], {
      encoding: "utf8",
      windowsHide: true,
      timeout: 5000,
    });
    if (!probe.error && probe.status === 0) return cmd;
  }
  return null;
}

function isNoreplyEmail(email) {
  if (!email) return true;
  return email.trim().toLowerCase().endsWith("@users.noreply.github.com");
}

function parseGithubSlug(remoteUrl) {
  if (!remoteUrl) return null;
  const trimmed = String(remoteUrl).trim();
  const httpsMatch = trimmed.match(/github\.com[/:]([^/\s]+\/[^/\s]+?)(?:\.git)?\/?$/i);
  return httpsMatch ? httpsMatch[1] : null;
}

function runHygieneChecks(repoRoot, candidateRelPaths, opts, authorEmail = "") {
  const errors = [];
  const warnings = [];

  // 1. Built-in hard secret & policy file blocklist (always runs, even with --skip-hygiene)
  for (const rel of candidateRelPaths) {
    if (isForbiddenSecretFile(rel)) {
      errors.push({
        rule: "built-in/secret-file",
        path: rel,
        message: "Blocked from staging/pushing sensitive local secret or immutable policy file.",
      });
    }
  }

  // 1b. Personal-email privacy guard (never logs raw personal email)
  if (authorEmail && !isNoreplyEmail(authorEmail)) {
    const emailFinding = {
      rule: "built-in/author-email",
      path: ".git/config",
      message: "Configured git user.email is not a @users.noreply.github.com address; set a GitHub noreply email before pushing public repos.",
    };
    if (opts.strictEmail) errors.push(emailFinding);
    else warnings.push(emailFinding);
  }

  // 2. Built-in global rules/AGENTS.md byte cap check when present in repo
  for (const relCandidate of ["Agent-Instructions/rules/AGENTS.md", "rules/AGENTS.md"]) {
    const abs = path.join(repoRoot, relCandidate);
    if (fs.existsSync(abs)) {
      try {
        const size = fs.statSync(abs).size;
        if (size >= AGENTS_MD_MAX_BYTES) {
          errors.push({
            rule: "built-in/agents-md-cap",
            path: relCandidate,
            message: `${relCandidate} is ${size} bytes (exceeds ${AGENTS_MD_MAX_BYTES} byte cap).`,
          });
        } else if (size >= AGENTS_MD_WARN_BYTES) {
          warnings.push({
            rule: "built-in/agents-md-cap",
            path: relCandidate,
            message: `${relCandidate} is ${size} bytes (approaching ${AGENTS_MD_MAX_BYTES} byte cap; warn >= ${AGENTS_MD_WARN_BYTES}).`,
          });
        }
      } catch {
        // Ignore stat failures
      }
    }
  }

  // 3. Optional prebuilt Tesla hygiene gate (never compiles release EXEs)
  let teslaStatus = "skipped";
  if (opts.skipHygiene) {
    teslaStatus = "skipped (--skip-hygiene)";
  } else {
    const bin = findTeslaBinary(repoRoot);
    if (!bin) {
      teslaStatus = "skipped (no prebuilt tesla binary)";
    } else {
      const res = spawnSync(bin, ["hygiene", repoRoot, "--json"], {
        cwd: repoRoot,
        encoding: "utf8",
        windowsHide: true,
        timeout: 30000,
        maxBuffer: 16 * 1024 * 1024,
      });
      if (res.error) {
        teslaStatus = `error (${res.error.message})`;
        warnings.push({
          rule: "tesla/exec",
          path: ".",
          message: `Failed to execute tesla: ${res.error.message}`,
        });
      } else {
        try {
          const parsed = JSON.parse((res.stdout || "").trim());
          const findings = Array.isArray(parsed.hygiene_findings) ? parsed.hygiene_findings : [];
          let errCount = 0;
          let warnCount = 0;
          for (const f of findings) {
            const sev = String(f.severity || "").toLowerCase();
            const item = {
              rule: f.rule || "tesla/hygiene",
              path: f.path || ".",
              line: f.line ?? undefined,
              message: f.message || "",
            };
            if (sev === "error") {
              errCount++;
              errors.push(item);
            } else {
              warnCount++;
              warnings.push(item);
            }
          }
          if (errCount > 0) teslaStatus = `fail (${errCount} error(s), ${warnCount} warning(s))`;
          else if (warnCount > 0) teslaStatus = `warn (${warnCount} warning(s))`;
          else teslaStatus = "pass";
        } catch {
          teslaStatus = res.status === 0 ? "pass" : `fail (exit ${res.status})`;
          if (res.status !== 0) {
            errors.push({
              rule: "tesla/hygiene",
              path: ".",
              message: (res.stderr || res.stdout || "tesla hygiene failed").trim().slice(0, 400),
            });
          }
        }
      }
    }
  }

  const failed = errors.length > 0 || (opts.strictHygiene && warnings.length > 0);
  return {
    ok: !failed,
    built_in: errors.some((e) => e.rule.startsWith("built-in/")) ? "fail" : "pass",
    tesla: teslaStatus,
    errors,
    warnings,
  };
}

function getTrackedFiles(repoRoot) {
  const res = git(repoRoot, ["ls-files"]);
  const set = new Set();
  if (!res.ok) return set;
  for (const line of res.stdout.split(/\r?\n/)) {
    const t = line.trim();
    if (t) set.add(normRel(t));
  }
  return set;
}

function hasTrackedUnder(trackedSet, relDir) {
  const prefix = normRel(relDir) + "/";
  for (const item of trackedSet) {
    if (item === normRel(relDir) || item.startsWith(prefix)) return true;
  }
  return false;
}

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

function runCleanupAudit(repoRoot) {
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

function sanitizeAuditForOutput(audit) {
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

function executeCleanup(repoRoot, audit, opts) {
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

function buildCommitMessage(opts) {
  if (opts.messageFile) {
    const abs = path.resolve(opts.messageFile);
    if (!fs.existsSync(abs)) {
      throw new Error(`Message file not found: ${abs}`);
    }
    const raw = fs.readFileSync(abs, "utf8").replace(/\r\n/g, "\n").trim();
    if (!raw) {
      throw new Error(`Message file is empty: ${abs}`);
    }
    const lines = raw.split("\n");
    const title = lines[0].trim();
    return { title, full: raw };
  }

  const title = (opts.title || "").trim();
  if (!title) return { title: "", full: "" };

  const sections = [title];
  const bodyBlocks = [];

  for (const b of opts.bodies) {
    const trimmed = b.trim();
    if (trimmed) bodyBlocks.push(trimmed);
  }
  if (opts.bullets.length > 0) {
    const formattedBullets = opts.bullets
      .map((b) => b.trim().replace(/^[-*]\s+/, ""))
      .filter(Boolean)
      .map((b) => `- ${b}`);
    if (formattedBullets.length > 0) {
      bodyBlocks.push(formattedBullets.join("\n"));
    }
  }

  if (bodyBlocks.length > 0) {
    sections.push("", bodyBlocks.join("\n\n"));
  }
  return { title, full: sections.join("\n") };
}

function printHumanAudit(report) {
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

function printHumanPush(report) {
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

function printHumanClean(clean) {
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

function emitOutput(obj, opts, humanFn) {
  if (opts.json) {
    process.stdout.write(JSON.stringify(obj) + "\n");
  } else {
    humanFn(obj);
  }
}

function emitFailure(message, details, opts, exitCode = 1) {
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

function runScopedTests(repoRoot) {
  const bin = findTeslaBinary(repoRoot);
  if (!bin) {
    return {
      ok: false,
      summary: "no prebuilt tesla binary found",
      failed_checks: [],
    };
  }
  const res = spawnSync(bin, ["run", repoRoot, "--changed", "--json"], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 180000,
    maxBuffer: 16 * 1024 * 1024,
  });
  if (res.error) {
    return {
      ok: false,
      summary: `failed to run tesla: ${res.error.message}`,
      failed_checks: [],
    };
  }
  try {
    const parsed = JSON.parse((res.stdout || "").trim());
    const checks = Array.isArray(parsed.checks) ? parsed.checks : [];
    const failedChecks = checks
      .filter((c) => c.status === "fail" || c.status === "timed_out")
      .map((c) => ({ target: c.target, name: c.name, status: c.status, summary: c.summary || "" }));
    const t = parsed.totals || {};
    return {
      ok: Boolean(parsed.overall_ok) && res.status === 0,
      summary: `${t.passed || 0} passed, ${t.failed || 0} failed, ${t.warned || 0} warned`,
      failed_checks: failedChecks,
    };
  } catch {
    return {
      ok: res.status === 0,
      summary: (res.stderr || res.stdout || `exit ${res.status}`).trim().slice(0, 300),
      failed_checks: [],
    };
  }
}

function handleOptionalPr(info, msg, opts) {
  if (!opts.createPr) return null;
  const branchLower = (info.branch || "").toLowerCase();
  const baseLower = (opts.prBase || "").toLowerCase();
  if (branchLower === "main" || branchLower === "master" || (baseLower && branchLower === baseLower)) {
    return { created: false, skipped: true, reason: `branch '${info.branch}' is already the default/base branch` };
  }
  const slug = parseGithubSlug(info.remoteUrl);
  if (!slug) {
    return { created: false, skipped: true, reason: "remote URL is not a GitHub repository" };
  }
  if (opts.dryRun) {
    return { created: false, dry_run: true, repo_slug: slug, head: info.branch, base: opts.prBase || "(repo default)", title: msg.title || info.branch };
  }

  const ghProbe = spawnSync("gh", ["--version"], { encoding: "utf8", windowsHide: true, timeout: 5000 });
  if (ghProbe.error || ghProbe.status !== 0) {
    return { created: false, error: "GitHub CLI (gh) not found on PATH" };
  }

  const viewRes = spawnSync("gh", ["pr", "view", info.branch, "-R", slug, "--json", "url,state"], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 20000,
  });
  if (!viewRes.error && viewRes.status === 0) {
    try {
      const existing = JSON.parse((viewRes.stdout || "").trim());
      if (existing.url) {
        return { created: false, existing: true, url: existing.url, state: existing.state || "OPEN" };
      }
    } catch {
      // Fall through to create
    }
  }

  const prTitle = msg.title || info.branch;
  const bodyLines = (msg.full || "").split("\n").slice(1).join("\n").trim();
  const prBody = bodyLines || `Changes pushed from branch \`${info.branch}\`.`;

  const createArgs = ["pr", "create", "-R", slug, "--head", info.branch, "--title", prTitle, "--body", prBody];
  if (opts.prBase) createArgs.push("--base", opts.prBase);
  if (opts.prDraft) createArgs.push("--draft");

  const createRes = spawnSync("gh", createArgs, {
    encoding: "utf8",
    windowsHide: true,
    timeout: 30000,
  });
  if (createRes.error || createRes.status !== 0) {
    return {
      created: false,
      error: (createRes.stderr || createRes.stdout || String(createRes.error || "gh pr create failed")).trim(),
    };
  }
  return {
    created: true,
    existing: false,
    url: (createRes.stdout || "").trim().split(/\r?\n/).pop() || "",
  };
}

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

function main() {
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
    else if (opts.subcommand === "clean") handleClean(opts);
    else {
      emitFailure(`Unknown subcommand '${opts.subcommand}'. Expected: audit, push, clean.`, {}, opts, 2);
    }
  } catch (err) {
    emitFailure(String(err && err.message ? err.message : err), { action: opts.subcommand }, opts, 1);
  }
}

main();
