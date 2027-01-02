// Installs Vibemaxxer's rules, skills, hooks, scripts and actions for every coding agent.
//
//   ant Agent-Instructions/scripts/sync.mjs --dry-run
//   ant Agent-Instructions/scripts/sync.mjs [--agent antigravity|claude|all]
//   ant Agent-Instructions/scripts/sync.mjs --agent claude --uninstall
//
// Without --agent, every agent found on this computer is synced. Hooks, scripts and
// action playbooks are shared by all agents and live in ~/.vibemaxxer. Only files that
// differ are written, and each one is backed up first.
//
// Flags: --agent <a,b>, --dry-run/-n, --no-backup, --json, --uninstall (claude only),
//        --home <dir>, --claude-dir <dir>, --runtime <path to ant>

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

// ANT on Windows returns "/C:/..." from fileURLToPath; import.meta.filename is correct
// in both ANT and Node.
const SELF = path.resolve(import.meta.filename ?? fileURLToPath(import.meta.url));
const RULES_CAP_BYTES = 24000;

export const AGENTS = ["antigravity", "claude"];

// Items that were renamed. Installed copies under the old name are backed up and removed.
const RETIRED_SKILLS = ["antigravity-library"];
const RETIRED_ACTIONS = ["unify-antigravity-library.md", "clean-computer-and-antigravity.md"];

const HOOK_FILES = ["user-approval.mjs", "safety-guard.mjs", "long-work-ping.mjs"];
const CLAUDE_ADAPTER = "claude-hook-adapter.mjs";
// Claude Code tools the guard checks: commands, file edits, and T3 Code's pull request tools.
const GUARDED_TOOLS = "Bash|PowerShell|Monitor|Write|Edit|MultiEdit|NotebookEdit|mcp__t3-code__pull_request_create|mcp__t3-code__pull_request_merge";
// Commits and pull requests are the user's own, so Claude Code adds no credit lines to them.
const NO_CREDIT = { commit: "", pr: "", sessionUrl: false };
const BLOCK_START = "<!-- vibemaxxer:start (managed by Agent-Instructions/scripts/sync.mjs) -->";
const BLOCK_END = "<!-- vibemaxxer:end -->";
// Matches the start marker of every version, so older installs are updated in place.
const BLOCK_RE = /<!-- vibemaxxer:start[^>]*-->[\s\S]*?<!-- vibemaxxer:end -->\n?/;

const slash = (p) => p.replace(/\\/g, "/");

export function parseArgs(argv) {
  const out = { agents: [], dryRun: false, noBackup: false, json: false, uninstall: false, home: "", claudeDir: "", runtime: "" };
  const value = (i) => {
    if (argv[i + 1] === undefined) throw new Error(`Missing value for ${argv[i]}`);
    return argv[i + 1];
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dry-run" || a === "-n") out.dryRun = true;
    else if (a === "--no-backup") out.noBackup = true;
    else if (a === "--json") out.json = true;
    else if (a === "--uninstall") out.uninstall = true;
    else if (a === "--agent") out.agents = value(i++).split(",").map((s) => s.trim().toLowerCase()).filter(Boolean);
    else if (a === "--home") out.home = value(i++);
    else if (a === "--claude-dir") out.claudeDir = value(i++);
    else if (a === "--runtime") out.runtime = value(i++);
    else throw new Error(`Unknown option: ${a}`);
  }
  if (out.agents.includes("all")) out.agents = [...AGENTS];
  for (const a of out.agents) {
    if (!AGENTS.includes(a)) throw new Error(`Unknown agent: ${a} (use ${AGENTS.join(", ")} or all)`);
  }
  return out;
}

function resolvePaths(opts) {
  const home = path.resolve(opts.home || os.homedir());
  const ant = path.join(home, ".ant", "bin", process.platform === "win32" ? "ant.exe" : "ant");
  const instructions = path.dirname(path.dirname(SELF));
  const repo = path.dirname(instructions);
  return {
    instructions,
    actions: path.join(repo, "actions"),
    claudeSource: path.join(repo, "claude"),
    shared: path.join(home, ".vibemaxxer"),
    gemini: path.join(home, ".gemini"),
    claude: path.resolve(opts.claudeDir || path.join(home, ".claude")),
    t3Antigravity: path.join(home, ".t3", "userdata", "providers", "antigravity"),
    runtime: opts.runtime || (fs.existsSync(ant) ? ant : "ant"),
  };
}

// ---------------------------------------------------------------------------
// Claude Code settings, CLAUDE.md block and slash commands
// ---------------------------------------------------------------------------

function withoutOurHooks(entries) {
  if (!Array.isArray(entries)) return [];
  return entries
    .map((e) => ({ ...e, hooks: (e.hooks || []).filter((h) => !String(h.command || "").includes(CLAUDE_ADAPTER)) }))
    .filter((e) => e.hooks.length > 0);
}

export function addClaudeHooks(settings, runtime, adapterPath) {
  const next = structuredClone(settings || {});
  next.hooks = next.hooks || {};
  // Forward slashes work in both shells Claude Code may use for hooks on Windows.
  const hook = (name, timeout) => ({ type: "command", command: `"${slash(runtime)}" "${slash(adapterPath)}" ${name}`, timeout });
  const ours = {
    PreToolUse: { matcher: GUARDED_TOOLS, hooks: [hook("safety-guard", 5)] },
    UserPromptSubmit: { hooks: [hook("long-work-ping", 3)] },
    Stop: { hooks: [hook("long-work-ping", 4)] },
  };
  for (const [event, entry] of Object.entries(ours)) {
    next.hooks[event] = [...withoutOurHooks(next.hooks[event]), entry];
  }
  return next;
}

export function removeClaudeHooks(settings) {
  const next = structuredClone(settings || {});
  if (!next.hooks) return next;
  for (const event of Object.keys(next.hooks)) {
    const kept = withoutOurHooks(next.hooks[event]);
    if (kept.length) next.hooks[event] = kept;
    else delete next.hooks[event];
  }
  if (!Object.keys(next.hooks).length) delete next.hooks;
  return next;
}

/** Turns the credit off unless the user chose something, or takes our choice back. */
export function setCredit(settings, off) {
  const ours = JSON.stringify(settings.attribution) === JSON.stringify(NO_CREDIT);
  if (off && settings.attribution === undefined) settings.attribution = NO_CREDIT;
  if (!off && ours) delete settings.attribution;
  return settings;
}

export function setManagedBlock(existing, block) {
  const text = existing || "";
  if (!block) return text.replace(BLOCK_RE, "");
  const managed = `${BLOCK_START}\n${block.trim()}\n${BLOCK_END}\n`;
  // A function replacement keeps "$" in paths literal.
  if (BLOCK_RE.test(text)) return text.replace(BLOCK_RE, () => managed);
  return text.trim() ? `${text.replace(/\s*$/, "")}\n\n${managed}` : managed;
}

export function actionToCommand(name, markdown, installedPath) {
  const summary = (markdown.match(/^>\s*\*\*Summary:\*\*\s*(.+)$/m) || [])[1] || `Run the ${name.replace(/-/g, " ")} playbook`;
  return [
    "---",
    `description: ${JSON.stringify(summary.replace(/[`*]/g, "").trim())}`,
    'argument-hint: "[optional focus or variant]"',
    "---",
    `Follow the Vibemaxxer action playbook at \`${slash(installedPath)}\` (read it first; its "Agent Playbook" section is the instructions).`,
    "Work plan-first: inspect read-only, present the plan, and wait for my approval before moving, deleting, or cleaning anything.",
    "",
    "Extra focus from me (may be empty): $ARGUMENTS",
    "",
  ].join("\n");
}

function readJson(p) {
  if (!fs.existsSync(p)) return {};
  const raw = fs.readFileSync(p, "utf8").replace(/^\uFEFF/, "");
  return raw.trim() ? JSON.parse(raw) : {};
}

const readText = (p) => (fs.existsSync(p) ? fs.readFileSync(p, "utf8") : "");

// ---------------------------------------------------------------------------
// Plan: every file to install, as { dest, content }, plus paths to remove
// ---------------------------------------------------------------------------

function listFiles(dir, base = dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    return e.isDirectory() ? listFiles(p, base) : [path.relative(base, p)];
  });
}

const actionFiles = (paths) => fs.readdirSync(paths.actions).filter((n) => n.endsWith(".md"));

function newPlan(scope, root, backupRoot) {
  const plan = { scope, root, backupRoot, files: [], remove: [] };
  plan.copy = (src, ...dest) => plan.files.push({ dest: path.join(root, ...dest), content: fs.readFileSync(src) });
  plan.write = (text, ...dest) => plan.files.push({ dest: path.join(root, ...dest), content: Buffer.from(text, "utf8") });
  plan.drop = (...dest) => plan.remove.push(path.join(root, ...dest));
  return plan;
}

/** Copies a folder. Files that no longer exist in the source would otherwise linger in the copy. */
function mirror(plan, source, ...dest) {
  const files = listFiles(source);
  for (const rel of files) plan.copy(path.join(source, rel), ...dest, rel);
  for (const rel of listFiles(path.join(plan.root, ...dest))) {
    if (!files.includes(rel)) plan.drop(...dest, rel);
  }
}

function addSkills(plan, paths, ...destDir) {
  const source = path.join(paths.instructions, "skills");
  for (const skill of fs.readdirSync(source, { withFileTypes: true }).filter((e) => e.isDirectory())) {
    mirror(plan, path.join(source, skill.name), ...destDir, skill.name);
  }
  for (const name of RETIRED_SKILLS) plan.drop(...destDir, name);
}

/** The script plus the folder with its modules. */
/** A script that consists of `<name>.mjs` and the folder `<name>/`. */
function addScript(plan, paths, name, ...destDir) {
  const source = path.join(paths.instructions, "scripts");
  plan.copy(path.join(source, `${name}.mjs`), ...destDir, `${name}.mjs`);
  mirror(plan, path.join(source, name), ...destDir, name);
}

function planShared(paths) {
  const plan = newPlan("shared", paths.shared, path.join(paths.shared, "backups"));
  const hooks = path.join(paths.instructions, "hooks");
  for (const h of HOOK_FILES) plan.copy(path.join(hooks, h), "hooks", h);
  plan.copy(path.join(paths.claudeSource, "hooks", CLAUDE_ADAPTER), "hooks", CLAUDE_ADAPTER);
  addScript(plan, paths, "finish-push", "scripts");
  addScript(plan, paths, "chompzilla", "scripts");
  plan.copy(path.join(paths.instructions, "scripts", "vibemaxxer.mjs"), "scripts", "vibemaxxer.mjs");
  for (const f of actionFiles(paths)) plan.copy(path.join(paths.actions, f), "actions", f);
  // Lets the installed `vibemaxxer` command find this repository.
  plan.write(JSON.stringify({ repo: path.dirname(paths.instructions) }, null, 2) + "\n", "source.json");
  for (const f of RETIRED_ACTIONS) plan.drop("actions", f);
  return plan;
}

function planAntigravity(paths) {
  const plan = newPlan("antigravity", paths.gemini, path.join(paths.gemini, ".backups"));
  const src = paths.instructions;
  plan.copy(path.join(src, "rules", "AGENTS.md"), "AGENTS.md");
  plan.copy(path.join(src, "hooks", "hooks.json"), "config", "hooks.json");
  addSkills(plan, paths, "config", "skills");
  // Copies at the pre-~/.vibemaxxer locations, for saved prompts and sessions that use them.
  for (const h of HOOK_FILES) plan.copy(path.join(src, "hooks", h), "config", "hooks", h);
  addScript(plan, paths, "finish-push", "config", "scripts");
  for (const f of actionFiles(paths)) plan.copy(path.join(paths.actions, f), "config", "actions", f);
  for (const f of RETIRED_ACTIONS) plan.drop("config", "actions", f);
  return plan;
}

/**
 * Antigravity inside T3 Code runs from a profile folder of its own, which gets the rules and
 * skills from T3 Code but no hooks.
 */
function planAntigravityInT3(paths) {
  const profiles = fs.existsSync(paths.t3Antigravity) ? fs.readdirSync(paths.t3Antigravity) : [];
  // Backups go elsewhere: T3 Code would take a folder in here for another profile.
  const plan = newPlan("antigravity-t3", paths.t3Antigravity, path.join(paths.shared, "backups", "antigravity-t3"));
  for (const id of profiles.filter((p) => fs.existsSync(path.join(paths.t3Antigravity, p, "config")))) {
    plan.copy(path.join(paths.instructions, "hooks", "hooks.json"), id, "config", "hooks.json");
  }
  return plan.files.length ? [plan] : [];
}

function planClaude(paths) {
  const plan = newPlan("claude", paths.claude, path.join(paths.claude, "vibemaxxer-backups"));
  plan.copy(path.join(paths.instructions, "rules", "AGENTS.md"), "vibemaxxer", "AGENTS.md");
  plan.copy(path.join(paths.claudeSource, "rules", "CLAUDE-OVERLAY.md"), "vibemaxxer", "CLAUDE-OVERLAY.md");
  const imports = ["AGENTS.md", "CLAUDE-OVERLAY.md"].map((f) => `@${slash(path.join(paths.claude, "vibemaxxer", f))}`);
  plan.write(setManagedBlock(readText(path.join(paths.claude, "CLAUDE.md")), `# Vibemaxxer\n${imports.join("\n")}`), "CLAUDE.md");

  const adapter = path.join(paths.shared, "hooks", CLAUDE_ADAPTER);
  const settings = addClaudeHooks(readJson(path.join(paths.claude, "settings.json")), paths.runtime, adapter);
  plan.write(JSON.stringify(setCredit(settings, true), null, 2) + "\n", "settings.json");

  addSkills(plan, paths, "skills");
  for (const f of actionFiles(paths).filter((n) => n.toLowerCase() !== "readme.md")) {
    const text = actionToCommand(f.replace(/\.md$/, ""), fs.readFileSync(path.join(paths.actions, f), "utf8"), path.join(paths.shared, "actions", f));
    plan.write(text, "commands", `vm-${f}`);
  }
  for (const f of RETIRED_ACTIONS) plan.drop("commands", `vm-${f}`);

  // Open sessions keep the hook paths they started with, so the previous location stays
  // current until the next uninstall. Its scripts and actions are no longer referenced.
  for (const h of HOOK_FILES) plan.copy(path.join(paths.instructions, "hooks", h), "vibemaxxer", "hooks", h);
  plan.copy(path.join(paths.claudeSource, "hooks", CLAUDE_ADAPTER), "vibemaxxer", "hooks", CLAUDE_ADAPTER);
  plan.drop("vibemaxxer", "scripts");
  plan.drop("vibemaxxer", "actions");
  return plan;
}

function planClaudeUninstall(paths) {
  const plan = newPlan("claude", paths.claude, path.join(paths.claude, "vibemaxxer-backups"));
  const claudeMd = path.join(paths.claude, "CLAUDE.md");
  const settings = path.join(paths.claude, "settings.json");
  if (fs.existsSync(claudeMd)) plan.write(setManagedBlock(readText(claudeMd), ""), "CLAUDE.md");
  if (fs.existsSync(settings)) plan.write(JSON.stringify(setCredit(removeClaudeHooks(readJson(settings)), false), null, 2) + "\n", "settings.json");
  for (const skill of [...fs.readdirSync(path.join(paths.instructions, "skills")), ...RETIRED_SKILLS]) plan.drop("skills", skill);
  for (const f of [...actionFiles(paths), ...RETIRED_ACTIONS]) plan.drop("commands", `vm-${f}`);
  plan.drop("vibemaxxer");
  return plan;
}

// ---------------------------------------------------------------------------
// Apply
// ---------------------------------------------------------------------------

function applyPlan(plan, opts, stamp) {
  const result = { scope: plan.scope, root: slash(plan.root), written: [], removed: [], unchanged: 0, backup: null };
  const rel = (p) => slash(path.relative(plan.root, p));
  const backup = (p) => {
    if (opts.noBackup || opts.dryRun || !fs.existsSync(p)) return;
    const dir = path.join(plan.backupRoot, stamp);
    const dest = path.join(dir, path.relative(plan.root, p));
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.cpSync(p, dest, { recursive: true });
    result.backup = slash(dir);
  };

  for (const { dest, content } of plan.files) {
    if (fs.existsSync(dest) && content.equals(fs.readFileSync(dest))) {
      result.unchanged++;
      continue;
    }
    result.written.push(rel(dest));
    if (opts.dryRun) continue;
    backup(dest);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, content);
  }
  for (const p of plan.remove) {
    if (!fs.existsSync(p)) continue;
    result.removed.push(rel(p));
    if (opts.dryRun) continue;
    backup(p);
    fs.rmSync(p, { recursive: true, force: true });
  }
  return result;
}

export function sync(opts) {
  const paths = resolvePaths(opts);
  const installed = { antigravity: fs.existsSync(paths.gemini), claude: fs.existsSync(paths.claude) };
  const agents = opts.agents.length ? opts.agents : AGENTS.filter((a) => installed[a]);
  if (!agents.length) {
    throw new Error("No agent found (looked for ~/.gemini and ~/.claude). Choose one with --agent antigravity or --agent claude.");
  }
  if (opts.uninstall && (agents.length !== 1 || agents[0] !== "claude")) {
    throw new Error("--uninstall works with --agent claude only.");
  }

  const rulesBytes = fs.statSync(path.join(paths.instructions, "rules", "AGENTS.md")).size;
  const plans = opts.uninstall
    ? [planClaudeUninstall(paths)]
    : [planShared(paths), ...agents.flatMap((a) => (a === "claude" ? [planClaude(paths)] : [planAntigravity(paths), ...planAntigravityInT3(paths)]))];
  const stamp = new Date().toISOString().slice(0, 19).replace(/[-:]/g, "").replace("T", "-");
  return {
    ok: rulesBytes < RULES_CAP_BYTES,
    dry_run: opts.dryRun,
    agents,
    rules_bytes: rulesBytes,
    results: plans.map((p) => applyPlan(p, opts, stamp)),
  };
}

function printReport(report, opts) {
  const tag = opts.dryRun ? "[dry run] " : "";
  for (const r of report.results) {
    console.log(`${tag}${r.scope}: ${r.written.length} updated, ${r.removed.length} removed, ${r.unchanged} unchanged  (${r.root})`);
    for (const f of r.written) console.log(`  + ${f}`);
    for (const f of r.removed) console.log(`  - ${f}`);
    if (r.backup) console.log(`  previous versions: ${r.backup}`);
  }
  if (!report.ok) console.warn(`WARNING: rules/AGENTS.md is ${report.rules_bytes} bytes; agents cut it off at ${RULES_CAP_BYTES}.`);
  const changed = report.results.some((r) => r.written.length || r.removed.length);
  if (!opts.dryRun) console.log(changed ? "Sync complete. Start a new session in each agent to load the changes." : "Already up to date.");
}

export function runCli(argv) {
  try {
    const opts = parseArgs(argv);
    const report = sync(opts);
    if (opts.json) console.log(JSON.stringify(report));
    else printReport(report, opts);
  } catch (e) {
    console.error(`sync failed: ${e.message}`);
    process.exit(1);
  }
}

if (path.basename(process.argv[1] || "").toLowerCase() === "sync.mjs") runCli(process.argv.slice(2));
