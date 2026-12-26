// Paths, sizes and the git runner. Part of ../finish-push.mjs.

import { spawnSync } from "node:child_process";
import path from "node:path";

export const IS_WIN = process.platform === "win32";

export function normSlashes(p) {
  return String(p || "").replace(/\\/g, "/");
}

export function normKey(p) {
  const resolved = normSlashes(path.resolve(p)).replace(/\/+$/, "");
  return IS_WIN ? resolved.toLowerCase() : resolved;
}

export function normRel(rel) {
  const cleaned = normSlashes(rel).replace(/^\.\/+/, "").replace(/\/+$/, "");
  return IS_WIN ? cleaned.toLowerCase() : cleaned;
}

export function isInsideDir(parentDir, candidatePath) {
  const parent = normKey(parentDir);
  const child = normKey(candidatePath);
  return child === parent || child.startsWith(parent + "/");
}

export function formatBytes(bytes) {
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

export function git(cwd, args, opts = {}) {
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
