// Commit messages and the optional pull request. Part of ../finish-push.mjs.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { parseGithubSlug } from "./repo.mjs";

export function buildCommitMessage(opts) {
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

export function handleOptionalPr(info, msg, opts) {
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
