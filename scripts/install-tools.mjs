#!/usr/bin/env ant
/**
 * install-tools.mjs — Vibemaxxer CLI Installer & Windows User PATH Manager.
 *
 * Deploys already-built Vibemaxxer release CLI binaries + small command shims
 * into %USERPROFILE%\.vibemaxxer\bin\ and updates Windows User PATH cleanly.
 *
 * Strictly obeys Rule 3: NEVER compiles release .exe binaries unless `--build`
 * is explicitly passed (and guarded by safety-guard.mjs).
 */

import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const IS_WIN = process.platform === "win32";

const TOOL_CATALOG = [
  { name: "tesla", crateDir: "utils/tesla", bin: "tesla.exe", gui: false },
  { name: "radiant", crateDir: "utils/radiant", bin: "radiant.exe", gui: false },
  { name: "pharos", crateDir: "utils/pharos", bin: "pharos.exe", gui: false },
  { name: "magnetar", crateDir: "utils/magnetar", bin: "magnetar.exe", gui: false },
  { name: "dyson", crateDir: "utils/project-library", bin: "dyson.exe", gui: false },
  { name: "czkawka-lite-cli", crateDir: "utils/czkawka-lite", bin: "czkawka-lite-cli.exe", gui: false },
  { name: "project-library", crateDir: "utils/project-library", bin: "project-library.exe", gui: true },
  { name: "czkawka-lite", crateDir: "utils/czkawka-lite", bin: "czkawka-lite.exe", gui: true },
  { name: "local-bot-panel", crateDir: "utils/local-bot-control-panel", bin: "local-bot-panel.exe", gui: true },
];

const RETIRED_BINS = [
  "vibetest.exe",
  "parm.exe",
  "meerkat.exe",
  "pheromones.exe",
  "et.exe",
  "whtmt.exe",
  "a-sock.exe",
  "pwp.exe",
  "dung-beetle.exe",
];

// One command needs two files: cmd and PowerShell run the .cmd, Git Bash the one without extension.
const shims = (name, forCmd, forBash) => [
  { name: `${name}.cmd`, body: `@echo off\r\n${forCmd}\r\n` },
  { name, body: `#!/bin/sh\n${forBash}\n` },
];

// Git Bash turns arguments such as `/api/users` or `server:/var/app.db` into Windows paths.
// Chompzilla passes them on to a server, so they have to stay as they are.
const KEEP_ARGUMENTS = "export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'\n";

// Commands that are ANT scripts. `vibemaxxer sync` installs the scripts themselves.
const SHIMS = ["finish-push", "vibemaxxer", "chompzilla"].flatMap((name) =>
  shims(
    name,
    `"%USERPROFILE%\\.ant\\bin\\ant.exe" "%USERPROFILE%\\.vibemaxxer\\scripts\\${name}.mjs" %*`,
    `${name === "chompzilla" ? KEEP_ARGUMENTS : ""}exec "$USERPROFILE/.ant/bin/ant.exe" "$USERPROFILE/.vibemaxxer/scripts/${name}.mjs" "$@"`
  )
);

// Renamed tools: the old name keeps working through shims. Windows prefers an .exe over a
// .cmd of the same name, so the old .exe is removed, but only once its replacement is there.
// Until the replacement is built, the new name starts the old .exe.
const RENAMED = [
  { from: "project-sync", to: "dyson" },
  { from: "antigravity-sync", to: "dyson" },
  { from: "antigravity-library", to: "project-library", gui: true },
];
const shimsFor = (name, target, gui) =>
  gui
    ? shims(name, `start "" "%~dp0${target}.exe" %*`, `"$(dirname "$0")/${target}.exe" "$@" >/dev/null 2>&1 &`)
    : shims(name, `"%~dp0${target}.exe" %*`, `exec "$(dirname "$0")/${target}.exe" "$@"`);

function usageText() {
  return `Usage:
  ant scripts/install-tools.mjs <status|install|uninstall> [options]

Subcommands:
  status         Show built status, installed status, hash sync & User PATH state.
  install        Copy built release CLIs + command shims into bin dir & add to User PATH.
  uninstall      Remove managed binaries/shims from bin dir (and optionally User PATH).

Options:
  --repo <dir>       Path to Vibecode-QOL root (default: inferred from script location)
  --bin-dir <dir>    Install directory (default: %USERPROFILE%\\.vibemaxxer\\bin)
  --include-gui      Include GUI apps (project-library, czkawka-lite, local-bot-panel)
  --build            Compile missing/stale release .exe binaries first (Rule 3 gated)
  --no-path          Do not modify Windows User PATH
  --remove-path      (uninstall) Also remove --bin-dir from Windows User PATH
  --dry-run, -n      Preview planned changes without writing files or modifying PATH
  --json             Emit compact JSON output`;
}

function defaultRepoRoot() {
  const scriptDir = path.dirname(path.resolve(process.argv[1]));
  const parent = path.dirname(scriptDir);
  if (fs.existsSync(path.join(parent, "utils"))) return parent;
  return process.cwd();
}

function defaultBinDir() {
  return path.join(os.homedir(), ".vibemaxxer", "bin");
}

function normSlashes(p) {
  return String(p || "").replace(/\\/g, "/");
}

function normPathKey(p) {
  const resolved = normSlashes(path.resolve(p)).replace(/\/+$/, "");
  return IS_WIN ? resolved.toLowerCase() : resolved;
}

function sha256File(filePath) {
  const buf = fs.readFileSync(filePath);
  return crypto.createHash("sha256").update(buf).digest("hex");
}

function parseArgs(argv) {
  const opts = {
    subcommand: "",
    repo: defaultRepoRoot(),
    binDir: defaultBinDir(),
    includeGui: false,
    build: false,
    noPath: false,
    removePath: false,
    dryRun: false,
    json: false,
    help: false,
  };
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
      if (i + 1 >= raw.length) throw new Error(`Missing value for flag: ${token}`);
      return raw[++i];
    };

    if (token === "--help" || token === "-h") opts.help = true;
    else if (token === "--include-gui") opts.includeGui = true;
    else if (token === "--build") opts.build = true;
    else if (token === "--no-path") opts.noPath = true;
    else if (token === "--remove-path") opts.removePath = true;
    else if (token === "--dry-run" || token === "-n") opts.dryRun = true;
    else if (token === "--json") opts.json = true;
    else if (token === "--repo") opts.repo = path.resolve(nextVal());
    else if (token === "--bin-dir") opts.binDir = path.resolve(nextVal());
    else if (token.startsWith("-")) throw new Error(`Unknown flag: ${token}`);
    else if (!opts.subcommand) opts.subcommand = token.toLowerCase();
    else throw new Error(`Unexpected positional argument: ${token}`);
  }
  return opts;
}

function runPowerShellEncoded(psSource, timeoutMs = 10000) {
  const encoded = Buffer.from(psSource, "utf16le").toString("base64");
  return spawnSync("powershell", ["-NoProfile", "-EncodedCommand", encoded], {
    encoding: "utf8",
    windowsHide: true,
    timeout: timeoutMs,
  });
}

function getUserPathEntries(allowFallback = true) {
  if (!IS_WIN) {
    return (process.env.PATH || "").split(path.delimiter).filter(Boolean);
  }
  const res = runPowerShellEncoded(
    "[Environment]::GetEnvironmentVariable('Path', 'User')",
    10000
  );
  if (res.error || res.status !== 0) {
    if (!allowFallback) {
      const detail = (res.stderr || res.stdout || String(res.error || `exit ${res.status}`)).trim();
      throw new Error(`Failed to read Windows User PATH safely: ${detail}`);
    }
    return (process.env.PATH || "").split(";").filter(Boolean);
  }
  return (res.stdout || "")
    .trim()
    .split(";")
    .map((s) => s.trim())
    .filter(Boolean);
}

function setUserPathEntries(entries) {
  if (!IS_WIN) {
    return { ok: false, error: "User PATH editing is Windows-specific" };
  }
  const joined = entries.join(";");
  const b64 = Buffer.from(joined, "utf8").toString("base64");
  const psScript = [
    `$bytes = [Convert]::FromBase64String('${b64}')`,
    `$newPath = [Text.Encoding]::UTF8.GetString($bytes)`,
    `[Environment]::SetEnvironmentVariable('Path', $newPath, 'User')`,
  ].join("; ");
  const res = runPowerShellEncoded(psScript, 15000);
  if (res.error || res.status !== 0) {
    return {
      ok: false,
      error: (res.stderr || res.stdout || String(res.error || "Failed to update User PATH")).trim(),
    };
  }
  return { ok: true };
}

function pathContainsDir(entries, targetDir) {
  const targetKey = normPathKey(targetDir);
  return entries.some((e) => {
    try {
      return normPathKey(e) === targetKey;
    } catch {
      return normSlashes(e).replace(/\/+$/, "").toLowerCase() === targetKey;
    }
  });
}

function selectedTools(opts) {
  return TOOL_CATALOG.filter((t) => opts.includeGui || !t.gui);
}

function inspectTools(opts) {
  const tools = selectedTools(opts).map((t) => {
    const srcExe = path.join(opts.repo, "utils", "target", "release", t.bin);
    const dstExe = path.join(opts.binDir, t.bin);
    const built = fs.existsSync(srcExe);
    const installed = fs.existsSync(dstExe);
    let upToDate = false;
    let builtBytes = 0;
    if (built) {
      try {
        builtBytes = fs.statSync(srcExe).size;
      } catch {
        builtBytes = 0;
      }
      if (installed) {
        try {
          upToDate = sha256File(srcExe) === sha256File(dstExe);
        } catch {
          upToDate = false;
        }
      }
    }
    return {
      name: t.name,
      bin: t.bin,
      gui: t.gui,
      crateDir: t.crateDir,
      srcExe: normSlashes(srcExe),
      dstExe: normSlashes(dstExe),
      built,
      built_bytes: builtBytes,
      installed,
      up_to_date: upToDate,
    };
  });

  const shims = SHIMS.map(({ name, body }) => {
    const p = path.join(opts.binDir, name);
    const installed = fs.existsSync(p);
    return { name, path: normSlashes(p), installed, up_to_date: installed && fs.readFileSync(p, "utf8") === body };
  });

  const retiredPresent = RETIRED_BINS.filter((fname) =>
    fs.existsSync(path.join(opts.binDir, fname))
  );

  const userEntries = getUserPathEntries(true);
  const inUserPath = pathContainsDir(userEntries, opts.binDir);

  return {
    repo: normSlashes(opts.repo),
    bin_dir: normSlashes(opts.binDir),
    in_user_path: inUserPath,
    shims,
    tools,
    retired_present: retiredPresent,
  };
}

function handleStatus(opts) {
  const state = inspectTools(opts);
  const report = { ok: true, action: "status", ...state };
  if (opts.json) {
    process.stdout.write(JSON.stringify(report) + "\n");
  } else {
    console.log(`Installer repo   : ${state.repo}`);
    console.log(`Install bin dir  : ${state.bin_dir} (on User PATH: ${state.in_user_path ? "yes" : "no"})`);
    for (const s of state.shims) {
      console.log(`Shim             : ${s.name} -> ${s.up_to_date ? "up-to-date" : s.installed ? "stale" : "not installed"}`);
    }
    for (const t of state.tools) {
      const buildTag = t.built ? "built" : "not-built";
      const instTag = t.up_to_date ? "installed(sync)" : t.installed ? "installed(stale)" : "not-installed";
      console.log(`  ${t.bin.padEnd(24)} ${buildTag.padEnd(11)} ${instTag}`);
    }
    if (state.retired_present.length > 0) {
      console.log(`Retired binaries : ${state.retired_present.join(", ")} (cleaned on install/uninstall)`);
    }
  }
}

function handleInstall(opts) {
  const before = inspectTools(opts);
  const builtCrates = [];
  const buildErrors = [];

  if (opts.build) {
    const cratesToBuild = [];
    const seen = new Set();
    for (const t of before.tools) {
      if ((!t.built || !t.up_to_date) && !seen.has(t.crateDir)) {
        seen.add(t.crateDir);
        cratesToBuild.push(t.crateDir);
      }
    }
    for (const crateDir of cratesToBuild) {
      const manifest = path.join(opts.repo, crateDir, "Cargo.toml");
      if (opts.dryRun) {
        builtCrates.push(crateDir);
        continue;
      }
      const res = spawnSync("cargo", ["build", "--release", "--manifest-path", manifest], {
        encoding: "utf8",
        windowsHide: true,
        maxBuffer: 16 * 1024 * 1024,
      });
      if (!res.error && res.status === 0) {
        builtCrates.push(crateDir);
      } else {
        buildErrors.push({
          crate: crateDir,
          error: (res.stderr || res.stdout || String(res.error || "cargo build --release failed"))
            .trim()
            .slice(-400),
        });
      }
    }
  }

  const current = opts.build && !opts.dryRun ? inspectTools(opts) : before;
  const installedBins = [];
  const skippedUnbuilt = [];

  if (!opts.dryRun) {
    fs.mkdirSync(opts.binDir, { recursive: true });
  }

  for (const t of current.tools) {
    if (!t.built && !(opts.build && opts.dryRun && builtCrates.includes(t.crateDir))) {
      skippedUnbuilt.push(t.bin);
      continue;
    }
    if (!opts.dryRun) {
      fs.copyFileSync(t.srcExe, t.dstExe);
    }
    installedBins.push(t.bin);
  }

  const shimsInstalled = [];
  const writeShim = (name, body) => {
    if (!opts.dryRun) fs.writeFileSync(path.join(opts.binDir, name), body, "utf8");
    shimsInstalled.push(name);
  };
  for (const s of SHIMS) writeShim(s.name, s.body);

  const retiredRemoved = [];
  const inBin = (name) => path.join(opts.binDir, name);
  for (const { from, to, gui } of RENAMED) {
    const replaced = installedBins.includes(`${to}.exe`) || fs.existsSync(inBin(`${to}.exe`));
    const oldExe = fs.existsSync(inBin(`${from}.exe`));
    if (replaced) {
      if (oldExe) {
        if (!opts.dryRun) fs.unlinkSync(inBin(`${from}.exe`));
        retiredRemoved.push(`${from}.exe`);
      }
      // Git Bash would still prefer the stand-in over the real program.
      if (!opts.dryRun) for (const s of shimsFor(to, from, gui)) fs.rmSync(inBin(s.name), { force: true });
      for (const s of shimsFor(from, to, gui)) writeShim(s.name, s.body);
    } else if (oldExe) {
      for (const s of shimsFor(to, from, gui)) writeShim(s.name, s.body);
    }
  }
  for (const fname of RETIRED_BINS) {
    const p = path.join(opts.binDir, fname);
    if (fs.existsSync(p)) {
      if (!opts.dryRun) fs.unlinkSync(p);
      retiredRemoved.push(fname);
    }
  }

  let pathUpdated = false;
  let pathNote = opts.noPath ? "skipped (--no-path)" : "already present";
  if (!opts.noPath && IS_WIN) {
    const entries = getUserPathEntries(false);
    if (!pathContainsDir(entries, opts.binDir)) {
      if (opts.dryRun) {
        pathUpdated = true;
        pathNote = "would add to User PATH";
      } else {
        entries.push(opts.binDir);
        const setRes = setUserPathEntries(entries);
        if (setRes.ok) {
          pathUpdated = true;
          pathNote = "added to User PATH";
        } else {
          pathNote = `failed: ${setRes.error}`;
        }
      }
    }
  }

  const ok = buildErrors.length === 0;
  const report = {
    ok,
    action: "install",
    dry_run: opts.dryRun,
    bin_dir: normSlashes(opts.binDir),
    built_crates: builtCrates,
    build_errors: buildErrors,
    installed_bins: installedBins,
    skipped_unbuilt: skippedUnbuilt,
    retired_removed: retiredRemoved,
    shims_installed: shimsInstalled,
    path_updated: pathUpdated,
    path_note: pathNote,
  };

  if (opts.json) {
    process.stdout.write(JSON.stringify(report) + "\n");
  } else {
    const tag = opts.dryRun ? "[DRY RUN] " : "";
    console.log(`${tag}Installer target : ${report.bin_dir}`);
    console.log(`${tag}Installed CLIs   : ${installedBins.length} (+ ${shimsInstalled.join(", ")})`);
    if (skippedUnbuilt.length > 0) {
      console.log(`${tag}Skipped unbuilt  : ${skippedUnbuilt.join(", ")} (pass --build if authorized)`);
    }
    if (retiredRemoved.length > 0) {
      console.log(`${tag}Retired removed  : ${retiredRemoved.join(", ")}`);
    }
    console.log(`${tag}User PATH        : ${pathNote}`);
  }
  if (!ok) process.exit(1);
}

function handleUninstall(opts) {
  const removed = [];
  const renamed = RENAMED.flatMap(({ from, to }) => [`${from}.exe`, `${from}.cmd`, from, `${to}.cmd`, to]);
  const candidates = new Set([...TOOL_CATALOG.map((t) => t.bin), ...RETIRED_BINS, ...SHIMS.map((s) => s.name), ...renamed]);
  for (const fname of candidates) {
    const p = path.join(opts.binDir, fname);
    if (fs.existsSync(p)) {
      if (!opts.dryRun) fs.unlinkSync(p);
      removed.push(fname);
    }
  }

  let pathUpdated = false;
  let pathNote = "unchanged";
  if (opts.removePath && !opts.noPath && IS_WIN) {
    const entries = getUserPathEntries(false);
    const targetKey = normPathKey(opts.binDir);
    const filtered = entries.filter((e) => {
      try {
        return normPathKey(e) !== targetKey;
      } catch {
        return true;
      }
    });
    if (filtered.length !== entries.length) {
      if (opts.dryRun) {
        pathUpdated = true;
        pathNote = "would remove from User PATH";
      } else {
        const res = setUserPathEntries(filtered);
        pathUpdated = res.ok;
        pathNote = res.ok ? "removed from User PATH" : `failed: ${res.error}`;
      }
    }
  }

  const report = {
    ok: true,
    action: "uninstall",
    dry_run: opts.dryRun,
    bin_dir: normSlashes(opts.binDir),
    removed,
    path_updated: pathUpdated,
    path_note: pathNote,
  };
  if (opts.json) {
    process.stdout.write(JSON.stringify(report) + "\n");
  } else {
    const tag = opts.dryRun ? "[DRY RUN] " : "";
    console.log(`${tag}Removed ${removed.length} file(s) from ${report.bin_dir} (PATH: ${pathNote})`);
  }
}

function main() {
  let opts;
  try {
    opts = parseArgs(process.argv);
  } catch (err) {
    if (process.argv.includes("--json")) {
      process.stdout.write(JSON.stringify({ ok: false, error: err.message }) + "\n");
    } else {
      console.error(`ERROR: ${err.message}`);
    }
    process.exit(2);
  }

  if (opts.help || opts.subcommand === "help" || !opts.subcommand) {
    console.log(usageText());
    process.exit(opts.help || opts.subcommand === "help" ? 0 : 2);
  }

  try {
    if (opts.subcommand === "status") handleStatus(opts);
    else if (opts.subcommand === "install") handleInstall(opts);
    else if (opts.subcommand === "uninstall") handleUninstall(opts);
    else {
      throw new Error(`Unknown subcommand '${opts.subcommand}'. Expected: status, install, uninstall.`);
    }
  } catch (err) {
    if (opts.json) {
      process.stdout.write(JSON.stringify({ ok: false, error: String(err.message || err) }) + "\n");
    } else {
      console.error(`ERROR: ${err.message || err}`);
    }
    process.exit(1);
  }
}

main();
