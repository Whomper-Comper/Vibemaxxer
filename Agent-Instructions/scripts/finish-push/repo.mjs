// Repository, remote and file status lookups. Part of ../finish-push.mjs.

import fs from "node:fs";
import path from "node:path";
import { git, normRel, normSlashes } from "./util.mjs";

function sanitizeRemoteUrl(url) {
  if (!url) return "";
  return String(url).trim().replace(/\/\/[^/@\s]+@/g, "//***@");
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

export function resolveRepoInfo(inputDir, requestedRemote, requestedBranch) {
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

export function parseGithubSlug(remoteUrl) {
  if (!remoteUrl) return null;
  const trimmed = String(remoteUrl).trim();
  const httpsMatch = trimmed.match(/github\.com[/:]([^/\s]+\/[^/\s]+?)(?:\.git)?\/?$/i);
  return httpsMatch ? httpsMatch[1] : null;
}

export function getTrackedFiles(repoRoot) {
  const res = git(repoRoot, ["ls-files"]);
  const set = new Set();
  if (!res.ok) return set;
  for (const line of res.stdout.split(/\r?\n/)) {
    const t = line.trim();
    if (t) set.add(normRel(t));
  }
  return set;
}

export function hasTrackedUnder(trackedSet, relDir) {
  const prefix = normRel(relDir) + "/";
  for (const item of trackedSet) {
    if (item === normRel(relDir) || item.startsWith(prefix)) return true;
  }
  return false;
}
