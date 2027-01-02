// vibemaxxer — one place to check and sync the toolkit.
//
//   vibemaxxer status [--json]      tools, agent sync, project library, repos needing attention
//   vibemaxxer sync [sync options]  install rules, skills, hooks and actions for every agent
//   vibemaxxer ping ["message"]     send yourself a Discord message

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { readPingSettings, sendPing } from "../hooks/long-work-ping.mjs";

const IS_WIN = process.platform === "win32";
const SHARED = path.join(os.homedir(), ".vibemaxxer");
const USAGE = `Usage:
  vibemaxxer status [--json]            Check tools, agents, project library and repos (read-only)
  vibemaxxer sync [--agent <name|all>]  Install rules, skills, hooks and actions
                  [--dry-run] [--no-backup] [--json]
  vibemaxxer ping ["message"]           Send yourself a Discord message (settings: .env in the repository)`;

function findRepo() {
  const candidates = [process.env.VIBEMAXXER_REPO];
  try {
    candidates.push(JSON.parse(fs.readFileSync(path.join(SHARED, "source.json"), "utf8")).repo);
  } catch {
    // Not synced yet; fall through to the other locations.
  }
  candidates.push(path.resolve(path.dirname(path.resolve(process.argv[1])), "..", ".."));
  candidates.push(path.join(os.homedir(), "Downloads", "Vibecode-QOL"));
  return candidates.find((c) => c && fs.existsSync(path.join(c, "Agent-Instructions", "scripts", "sync.mjs"))) || null;
}

/** The first of these programs that is installed. */
function tool(...names) {
  const installed = names.map((n) => path.join(SHARED, "bin", IS_WIN ? `${n}.exe` : n));
  return installed.find((p) => fs.existsSync(p)) || names[0];
}

function run(program, args) {
  return new Promise((resolve) => {
    let out = "";
    let err = "";
    const child = spawn(program, args, { windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (err += d));
    child.on("error", (e) => resolve({ code: -1, out, err: e.message }));
    child.on("close", (code) => resolve({ code, out: out.trim(), err: err.trim() }));
  });
}

async function runJson(program, args) {
  const r = await run(program, args);
  try {
    return { ...r, json: JSON.parse(r.out) };
  } catch {
    return { ...r, json: null };
  }
}

const failure = (r) => (r.err || r.out || `exit code ${r.code}`).split("\n")[0].slice(0, 200);

async function collectStatus(repo) {
  const ant = process.execPath;
  const [tools, agents, library, repos] = await Promise.all([
    runJson(ant, [path.join(repo, "scripts", "install-tools.mjs"), "status", "--include-gui", "--json"]),
    runJson(ant, [path.join(repo, "Agent-Instructions", "scripts", "sync.mjs"), "--dry-run", "--json"]),
    run(tool("dyson", "project-sync"), ["validate"]), // project-sync: its old name, until dyson is built
    runJson(tool("radiant"), ["watch", "--only-alerts", "--json"]),
  ]);

  const report = { repo: repo.replace(/\\/g, "/"), checks: [] };
  const add = (name, ok, summary, details = []) => report.checks.push({ name, ok, summary, details });

  if (tools.json) {
    const list = tools.json.tools || [];
    const missing = list.filter((t) => !t.installed && !t.gui).map((t) => `${t.name}: not installed`);
    const outdated = list.filter((t) => t.installed && t.built && !t.up_to_date).map((t) => `${t.name}: a newer build is not installed`);
    const count = list.filter((t) => t.installed).length;
    add("Tools", !missing.length && !outdated.length, `${count} of ${list.length} installed`, [...missing, ...outdated]);
  } else add("Tools", false, failure(tools));

  if (agents.json) {
    for (const r of agents.json.results) {
      const pending = r.written.length + r.removed.length;
      const name = { shared: "Shared files", antigravity: "Antigravity", "antigravity-t3": "Antigravity in T3", claude: "Claude Code" }[r.scope] || r.scope;
      add(name, pending === 0, pending ? `${pending} file(s) differ; run: vibemaxxer sync` : `in sync (${r.unchanged} files)`, [...r.written, ...r.removed]);
    }
  } else add("Agents", false, failure(agents));

  add("Project library", library.code === 0, library.code === 0 ? library.out.split("\n")[0] : failure(library));

  if (repos.json) {
    const alerts = (repos.json.repos || []).filter((r) => (r.alerts || []).length > 0);
    // Unfinished work is information, not a fault in the setup.
    add("Repos", true, alerts.length ? `${alerts.length} with uncommitted or unpushed work` : "all clean and pushed", alerts.map((r) => `${r.name || r.path}: ${r.alerts.join(", ")}`));
  } else add("Repos", false, failure(repos));

  // Optional, so not being set up is no fault either.
  const { problem } = readPingSettings();
  add("Discord pings", true, problem ? `off: ${problem}` : "on");

  report.ok = report.checks.every((c) => c.ok);
  return report;
}

async function main(argv) {
  const [command, ...rest] = argv;
  if (!command || command === "help" || command === "--help" || command === "-h") {
    console.log(USAGE);
    return 0;
  }
  if (command === "ping") {
    const settings = readPingSettings();
    const problem = settings.problem || (await sendPing(settings, rest.join(" ") || "Pings from Vibemaxxer work."));
    if (problem) console.error(`Not sent: ${problem}`);
    else console.log("Ping sent.");
    return problem ? 1 : 0;
  }
  const repo = findRepo();
  if (!repo) {
    console.error("Cannot find the Vibemaxxer repository. Set VIBEMAXXER_REPO to its folder.");
    return 2;
  }
  if (command === "sync") {
    const r = await run(process.execPath, [path.join(repo, "Agent-Instructions", "scripts", "sync.mjs"), ...rest]);
    if (r.out) console.log(r.out);
    if (r.err) console.error(r.err);
    return r.code;
  }
  if (command === "status") {
    const report = await collectStatus(repo);
    if (rest.includes("--json")) {
      console.log(JSON.stringify(report));
    } else {
      for (const c of report.checks) {
        console.log(`${c.ok ? "ok  " : "FIX "} ${c.name.padEnd(18)} ${c.summary}`);
        for (const d of c.details.slice(0, 10)) console.log(`       ${d}`);
        if (c.details.length > 10) console.log(`       ... and ${c.details.length - 10} more`);
      }
    }
    return report.ok ? 0 : 1;
  }
  console.error(`Unknown command: ${command}\n${USAGE}`);
  return 2;
}

process.exit(await main(process.argv.slice(2)));
