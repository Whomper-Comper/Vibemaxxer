// Checks that run before anything is pushed. Part of ../finish-push.mjs.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { IS_WIN, normSlashes } from "./util.mjs";

const AGENTS_MD_MAX_BYTES = 24000;
const AGENTS_MD_WARN_BYTES = 19000;

export function isForbiddenSecretFile(relPath) {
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

function findTeslaBinary(repoRoot) {
  const teslaExe = IS_WIN ? "tesla.exe" : "tesla";
  const homeUtils = path.join(os.homedir(), "Downloads", "Vibecode-QOL", "utils");
  const candidates = [
    path.join(repoRoot, "utils", "target", "release", teslaExe),
    path.join(os.homedir(), ".vibemaxxer", "bin", teslaExe),
    path.join(homeUtils, "target", "release", teslaExe),
    path.join(repoRoot, "utils", "target", "debug", teslaExe),
    path.join(homeUtils, "target", "debug", teslaExe),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  for (const cmd of ["tesla"]) {
    const probe = spawnSync(cmd, ["--help"], {
      encoding: "utf8",
      windowsHide: true,
      timeout: 5000,
    });
    if (!probe.error && probe.status === 0) return cmd;
  }
  return null;
}

export function isNoreplyEmail(email) {
  if (!email) return true;
  return email.trim().toLowerCase().endsWith("@users.noreply.github.com");
}

export function runHygieneChecks(repoRoot, candidateRelPaths, opts, authorEmail = "") {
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

export function runScopedTests(repoRoot) {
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
