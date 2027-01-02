// GitHub Actions CI polling for a pushed commit. Part of ../finish-push.mjs.

import { git } from "./util.mjs";

export const DEFAULT_TIMEOUT_SECS = 110;
export const DEFAULT_POLL_MS = 5000;
export const DEFAULT_NO_RUN_GRACE_MS = 30000;
export const DEFAULT_API_BASE = "https://api.github.com";

export const PASSING_CONCLUSIONS = new Set(["success", "skipped", "neutral"]);

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function redactToken(text, token) {
  const s = String(text ?? "");
  if (!token) return s;
  return s.split(token).join("***");
}

function isHexSha(ref) {
  return /^[0-9a-f]{7,40}$/i.test(String(ref || "").trim());
}

export function resolveCommitSha(repoRoot, ref) {
  const trimmed = String(ref || "").trim();
  if (!trimmed) {
    const res = git(repoRoot, ["rev-parse", "HEAD"]);
    if (!res.ok || !res.stdout.trim()) {
      return { ok: false, error: "Could not resolve HEAD commit SHA in this repository." };
    }
    return { ok: true, sha: res.stdout.trim() };
  }

  const res = git(repoRoot, ["rev-parse", "--verify", `${trimmed}^{commit}`]);
  if (res.ok && res.stdout.trim()) {
    return { ok: true, sha: res.stdout.trim() };
  }
  if (isHexSha(trimmed)) {
    return { ok: true, sha: trimmed.toLowerCase() };
  }
  return { ok: false, error: `Invalid --commit ref '${trimmed}': not a local commit or 7-40 char hex SHA.` };
}

function buildHeaders(token) {
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "vibemaxxer-finish-push",
    "X-GitHub-Api-Version": "2022-11-28",
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  return headers;
}

function getHeader(res, name) {
  if (!res || !res.headers) return "";
  if (typeof res.headers.get === "function") {
    return String(res.headers.get(name) || "");
  }
  const lower = name.toLowerCase();
  for (const [k, v] of Object.entries(res.headers)) {
    if (k.toLowerCase() === lower) return String(v || "");
  }
  return "";
}

function makeTimeoutSignal(remainingMs) {
  if (typeof AbortSignal === "undefined" || typeof AbortSignal.timeout !== "function") {
    return undefined;
  }
  const ms = Math.max(500, Math.min(15000, Math.ceil(remainingMs)));
  return AbortSignal.timeout(ms);
}

async function fetchJson(url, headers, fetchFn, remainingMs, token) {
  const reqOpts = { headers };
  const signal = makeTimeoutSignal(remainingMs);
  if (signal) reqOpts.signal = signal;

  let res;
  try {
    res = await fetchFn(url, reqOpts);
  } catch (err) {
    const msg = err && err.message ? err.message : String(err);
    return { ok: false, networkError: true, error: redactToken(msg, token) };
  }

  let data = null;
  let rawText = "";
  try {
    if (typeof res.json === "function") {
      data = await res.json();
    } else if (typeof res.text === "function") {
      rawText = await res.text();
      data = rawText ? JSON.parse(rawText) : null;
    }
  } catch {
    data = null;
  }

  if (!res.ok) {
    const remaining = getHeader(res, "x-ratelimit-remaining");
    const msg = redactToken((data && data.message) || rawText || "", token);
    return {
      ok: false,
      status: res.status,
      rateLimited: res.status === 429 || (res.status === 403 && (remaining === "0" || /rate limit/i.test(msg))),
      message: msg,
    };
  }

  if (data === null || typeof data !== "object") {
    return { ok: false, networkError: true, error: "Invalid JSON response from GitHub API." };
  }
  return { ok: true, data };
}

function classifyHttpError(apiRes, slug, hasToken) {
  if (apiRes.networkError) {
    return { exitCode: 1, error: `GitHub API request failed: ${apiRes.error}` };
  }
  const { status, rateLimited } = apiRes;
  if (rateLimited) {
    const hint = hasToken ? "" : " Set GITHUB_TOKEN for a higher limit.";
    return { exitCode: 1, error: `GitHub API rate limit exceeded (${status}) for ${slug}.${hint}` };
  }
  if (!hasToken && (status === 401 || status === 404)) {
    return { exitCode: 2, error: `GitHub API returned ${status} for ${slug}. Private repos require GITHUB_TOKEN.` };
  }
  if (!hasToken && status === 403) {
    return { exitCode: 2, error: `GitHub API returned 403 for ${slug}. Private repos require GITHUB_TOKEN.` };
  }
  if (hasToken && status === 401) {
    return { exitCode: 2, error: `GitHub API returned 401 for ${slug}. Check that GITHUB_TOKEN is valid.` };
  }
  if (hasToken && status === 404) {
    return { exitCode: 2, error: `GitHub API returned 404 for ${slug}. Check repo slug and GITHUB_TOKEN actions access.` };
  }
  return { exitCode: 1, error: `GitHub API returned ${status} for ${slug}.` };
}

function summarizeRun(run) {
  return {
    id: run.id ?? null,
    name: run.name || run.workflow_name || `run-${run.id ?? "unknown"}`,
    status: run.status || "unknown",
    conclusion: run.conclusion ?? null,
    url: run.html_url || "",
  };
}

async function fetchFailedJobsForRuns({ failedRuns, apiBase, slug, headers, fetchFn, remainingMs, token }) {
  const failures = [];
  for (const run of failedRuns) {
    const workflow = run.name || run.workflow_name || `run-${run.id ?? "unknown"}`;
    const runUrl = run.html_url || "";
    const fallbackConclusion = run.conclusion || "failure";

    if (run.id === undefined || run.id === null) {
      failures.push({ workflow, job: null, step: null, conclusion: fallbackConclusion, url: runUrl });
      continue;
    }

    const jobsUrl = `${apiBase}/repos/${slug}/actions/runs/${encodeURIComponent(String(run.id))}/jobs?per_page=100`;
    const res = await fetchJson(jobsUrl, headers, fetchFn, remainingMs, token);
    if (!res.ok || !Array.isArray(res.data.jobs)) {
      failures.push({ workflow, job: null, step: null, conclusion: fallbackConclusion, url: runUrl });
      continue;
    }

    const failedJobs = res.data.jobs.filter((job) => {
      if (job.status && job.status !== "completed") return false;
      return !PASSING_CONCLUSIONS.has(job.conclusion);
    });

    if (failedJobs.length === 0) {
      failures.push({ workflow, job: null, step: null, conclusion: fallbackConclusion, url: runUrl });
      continue;
    }

    for (const job of failedJobs) {
      const steps = Array.isArray(job.steps) ? job.steps : [];
      const failedStep = steps.find((s) => s.conclusion && !PASSING_CONCLUSIONS.has(s.conclusion));
      failures.push({
        workflow,
        job: job.name || null,
        step: failedStep ? failedStep.name || null : null,
        conclusion: job.conclusion || fallbackConclusion,
        url: job.html_url || runUrl,
      });
    }
  }
  return failures;
}

export async function pollCiRuns({
  slug,
  sha,
  timeoutMs = DEFAULT_TIMEOUT_SECS * 1000,
  pollMs = DEFAULT_POLL_MS,
  noRunGraceMs = DEFAULT_NO_RUN_GRACE_MS,
  apiBase = DEFAULT_API_BASE,
  token,
  env = process.env,
  fetchFn = globalThis.fetch,
  sleepFn = defaultSleep,
  nowFn = Date.now,
}) {
  const base = String(apiBase || DEFAULT_API_BASE).replace(/\/+$/, "");
  const resolvedToken = String(token !== undefined ? token : (env && (env.GITHUB_TOKEN || env.GH_TOKEN)) || "").trim();
  const hasToken = resolvedToken.length > 0;
  const headers = buildHeaders(resolvedToken);
  const runsUrl = `${base}/repos/${slug}/actions/runs?head_sha=${encodeURIComponent(sha)}&per_page=100`;

  // ANT pitfall: after spawnSync (git), ANT's clock lags so an AbortSignal.timeout
  // created immediately after fires at once. Yield one timer tick before fetching.
  await sleepFn(0);

  const startMs = nowFn();
  const effectiveGraceMs = Math.min(timeoutMs, noRunGraceMs);

  while (true) {
    const elapsedBefore = Math.max(0, nowFn() - startMs);
    const remainingMs = Math.max(0, timeoutMs - elapsedBefore);

    const apiRes = await fetchJson(runsUrl, headers, fetchFn, remainingMs, resolvedToken);
    if (!apiRes.ok) {
      const elapsedSecs = Math.max(0, Math.round((nowFn() - startMs) / 1000));
      const { exitCode, error } = classifyHttpError(apiRes, slug, hasToken);
      return {
        ok: false,
        status: "error",
        exitCode,
        error,
        elapsedSecs,
        runs: [],
        failures: [],
      };
    }

    const rawRuns = Array.isArray(apiRes.data.workflow_runs) ? apiRes.data.workflow_runs : [];
    const elapsedNow = Math.max(0, nowFn() - startMs);
    const elapsedSecs = Math.round(elapsedNow / 1000);

    if (rawRuns.length === 0) {
      if (elapsedNow >= effectiveGraceMs) {
        return {
          ok: false,
          status: "none",
          exitCode: 3,
          elapsedSecs,
          runs: [],
          failures: [],
        };
      }
      const waitMs = Math.max(1, Math.min(pollMs, effectiveGraceMs - elapsedNow));
      await sleepFn(waitMs);
      continue;
    }

    const completedRuns = rawRuns.filter((r) => r.status === "completed");
    const pendingRuns = rawRuns.filter((r) => r.status !== "completed");
    const failedRuns = completedRuns.filter((r) => !PASSING_CONCLUSIONS.has(r.conclusion));
    const summarizedRuns = rawRuns.map(summarizeRun);

    if (pendingRuns.length === 0) {
      if (failedRuns.length === 0) {
        return {
          ok: true,
          status: "passed",
          exitCode: 0,
          elapsedSecs,
          runs: summarizedRuns,
          failures: [],
        };
      }
      const jobRemainingMs = Math.max(0, timeoutMs - Math.max(0, nowFn() - startMs));
      const failures = await fetchFailedJobsForRuns({
        failedRuns,
        apiBase: base,
        slug,
        headers,
        fetchFn,
        remainingMs: jobRemainingMs,
        token: resolvedToken,
      });
      return {
        ok: false,
        status: "failed",
        exitCode: 1,
        elapsedSecs: Math.max(0, Math.round((nowFn() - startMs) / 1000)),
        runs: summarizedRuns,
        failures,
      };
    }

    if (elapsedNow >= timeoutMs) {
      if (failedRuns.length > 0) {
        const failures = await fetchFailedJobsForRuns({
          failedRuns,
          apiBase: base,
          slug,
          headers,
          fetchFn,
          remainingMs: 5000,
          token: resolvedToken,
        });
        return {
          ok: false,
          status: "failed",
          exitCode: 1,
          elapsedSecs: Math.max(0, Math.round((nowFn() - startMs) / 1000)),
          runs: summarizedRuns,
          failures,
        };
      }
      return {
        ok: false,
        status: "pending",
        exitCode: 3,
        elapsedSecs,
        runs: summarizedRuns,
        failures: [],
      };
    }

    const waitMs = Math.max(1, Math.min(pollMs, timeoutMs - elapsedNow));
    await sleepFn(waitMs);
  }
}
