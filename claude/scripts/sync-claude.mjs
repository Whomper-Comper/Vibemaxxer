// Deploys Vibemaxxer's Agent-Instructions + actions into Claude Code (~/.claude).
//
// Source of truth stays in Agent-Instructions/ and actions/ (shared with the
// Antigravity sync); this script only translates and copies.
//
//   ant claude/scripts/sync-claude.mjs --dry-run
//   ant claude/scripts/sync-claude.mjs
//   ant claude/scripts/sync-claude.mjs --uninstall
//
// Flags: --dry-run/-n, --no-backup, --uninstall, --claude-dir <dir>, --runtime <exe>

import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { fileURLToPath } from "node:url";

// ANT on Windows returns "/C:/..." from fileURLToPath, which path.resolve turns
// into "C:\\C:\\..."; import.meta.filename is correct in both ANT and Node.
const SELF = path.resolve(import.meta.filename ?? fileURLToPath(import.meta.url));

const MARK_START = "<!-- vibemaxxer:start (managed by claude/scripts/sync-claude.mjs) -->";
const MARK_END = "<!-- vibemaxxer:end -->";
const HOOK_TAG = "claude-hook-adapter.mjs";
const CMD_PREFIX = "vm-";

export function parseArgs(argv) {
  const out = { dryRun: false, noBackup: false, uninstall: false, claudeDir: "", runtime: "" };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dry-run" || a === "-n") out.dryRun = true;
    else if (a === "--no-backup") out.noBackup = true;
    else if (a === "--uninstall") out.uninstall = true;
    else if (a === "--claude-dir" && argv[i + 1]) out.claudeDir = argv[++i];
    else if (a === "--runtime" && argv[i + 1]) out.runtime = argv[++i];
  }
  return out;
}

// Forward slashes work for Windows paths in both cmd and Git Bash, which is
// what Claude Code uses to run hook commands on Windows.
const slash = (p) => p.replace(/\\/g, "/");
const q = (p) => `"${slash(p)}"`;

export function resolveRuntime(explicit) {
  if (explicit) return explicit;
  const ant = path.join(os.homedir(), ".ant", "bin", process.platform === "win32" ? "ant.exe" : "ant");
  return fs.existsSync(ant) ? ant : "ant";
}

export function buildHookSettings(settings, runtime, adapterPath) {
  const next = structuredClone(settings || {});
  next.hooks = next.hooks || {};
  const cmd = (name) => `${q(runtime)} ${q(adapterPath)} ${name}`;
  const ours = {
    PreToolUse: { matcher: "Bash|PowerShell|Write|Edit|MultiEdit|NotebookEdit", hooks: [{ type: "command", command: cmd("safety-guard"), timeout: 5 }] },
    UserPromptSubmit: { hooks: [{ type: "command", command: cmd("long-work-ping"), timeout: 3 }] },
    Stop: { hooks: [{ type: "command", command: cmd("long-work-ping"), timeout: 4 }] },
  };
  for (const [event, entry] of Object.entries(ours)) {
    const kept = stripOurHooks(next.hooks[event]);
    next.hooks[event] = [...kept, entry];
  }
  return next;
}

export function removeHookSettings(settings) {
  const next = structuredClone(settings || {});
  if (!next.hooks) return next;
  for (const event of Object.keys(next.hooks)) {
    const kept = stripOurHooks(next.hooks[event]);
    if (kept.length) next.hooks[event] = kept;
    else delete next.hooks[event];
  }
  if (!Object.keys(next.hooks).length) delete next.hooks;
  return next;
}

function stripOurHooks(entries) {
  if (!Array.isArray(entries)) return [];
  return entries
    .map((e) => ({ ...e, hooks: (e.hooks || []).filter((h) => !String(h.command || "").includes(HOOK_TAG)) }))
    .filter((e) => e.hooks.length > 0);
}

export function upsertManagedBlock(existing, block) {
  const text = existing || "";
  const re = new RegExp(`${escapeRe(MARK_START)}[\\s\\S]*?${escapeRe(MARK_END)}\\n?`);
  const managed = `${MARK_START}\n${block.trim()}\n${MARK_END}\n`;
  if (!block) return text.replace(re, "");
  if (re.test(text)) return text.replace(re, managed);
  return text.trim() ? `${text.replace(/\s*$/, "")}\n\n${managed}` : managed;
}

function escapeRe(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// Turns an action playbook into a slash command that points Claude at it.
export function actionToCommand(name, markdown, installedPath) {
  const purpose = (markdown.match(/^>\s*\*\*Purpose:\*\*\s*(.+)$/m) || [])[1] || `Vibemaxxer action: ${name}`;
  const desc = purpose.replace(/[`*]/g, "").replace(/\s+/g, " ").slice(0, 180);
  return [
    "---",
    `description: ${JSON.stringify(desc)}`,
    "argument-hint: \"[optional focus or variant]\"",
    "---",
    `Follow the Vibemaxxer action playbook at \`${slash(installedPath)}\` (read it first; its "Agent Playbook" section is the instructions).`,
    "Work plan-first: inspect read-only, present the plan, and wait for my approval before moving, deleting, or cleaning anything.",
    "",
    "Extra focus from me (may be empty): $ARGUMENTS",
    "",
  ].join("\n");
}

export function planSync({ repoRoot, claudeDir, runtime }) {
  const ai = path.join(repoRoot, "Agent-Instructions");
  const vmDir = path.join(claudeDir, "vibemaxxer");
  const ops = [];
  const copy = (src, dest) => ops.push({ kind: "copy", src, dest });
  const write = (dest, content) => ops.push({ kind: "write", dest, content });

  // 1. Rules: verbatim copy + Claude overlay, imported from ~/.claude/CLAUDE.md
  copy(path.join(ai, "rules", "AGENTS.md"), path.join(vmDir, "AGENTS.md"));
  copy(path.join(repoRoot, "claude", "rules", "CLAUDE-OVERLAY.md"), path.join(vmDir, "CLAUDE-OVERLAY.md"));
  ops.push({
    kind: "block",
    dest: path.join(claudeDir, "CLAUDE.md"),
    block: `# Vibemaxxer\n@${slash(path.join(vmDir, "AGENTS.md"))}\n@${slash(path.join(vmDir, "CLAUDE-OVERLAY.md"))}`,
  });

  // 2. Skills: identical SKILL.md format
  const skillsSrc = path.join(ai, "skills");
  for (const d of fs.readdirSync(skillsSrc, { withFileTypes: true }).filter((e) => e.isDirectory())) {
    ops.push({ kind: "dir", src: path.join(skillsSrc, d.name), dest: path.join(claudeDir, "skills", d.name) });
  }

  // 3. Hooks: original scripts + adapter, registered in settings.json
  for (const h of ["safety-guard.mjs", "long-work-ping.mjs"]) copy(path.join(ai, "hooks", h), path.join(vmDir, "hooks", h));
  const adapter = path.join(vmDir, "hooks", HOOK_TAG);
  copy(path.join(repoRoot, "claude", "hooks", HOOK_TAG), adapter);
  ops.push({ kind: "settings", dest: path.join(claudeDir, "settings.json"), runtime, adapter });

  // 4. finish-push.mjs
  copy(path.join(ai, "scripts", "finish-push.mjs"), path.join(vmDir, "scripts", "finish-push.mjs"));

  // 5. Actions: playbook copies + /vm-<name> slash commands
  const actionsSrc = path.join(repoRoot, "actions");
  if (fs.existsSync(actionsSrc)) {
    for (const f of fs.readdirSync(actionsSrc).filter((n) => n.endsWith(".md") && n.toLowerCase() !== "readme.md")) {
      const name = f.replace(/\.md$/, "");
      const dest = path.join(vmDir, "actions", f);
      copy(path.join(actionsSrc, f), dest);
      write(path.join(claudeDir, "commands", `${CMD_PREFIX}${name}.md`), actionToCommand(name, fs.readFileSync(path.join(actionsSrc, f), "utf8"), dest));
    }
  }
  return ops;
}

function readJson(p) {
  if (!fs.existsSync(p)) return {};
  const raw = fs.readFileSync(p, "utf8").replace(/^\uFEFF/, "");
  return raw.trim() ? JSON.parse(raw) : {};
}

function copyRecursive(src, dest) {
  if (fs.statSync(src).isDirectory()) {
    fs.mkdirSync(dest, { recursive: true });
    for (const e of fs.readdirSync(src)) copyRecursive(path.join(src, e), path.join(dest, e));
  } else {
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(src, dest);
  }
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const scriptDir = path.dirname(path.resolve(process.argv[1]));
  const repoRoot = path.resolve(scriptDir, "..", "..");
  const claudeDir = path.resolve(opts.claudeDir || path.join(os.homedir(), ".claude"));
  const runtime = resolveRuntime(opts.runtime);
  const stamp = new Date().toISOString().replace(/[-:]/g, "").replace(/\..*/, "").replace("T", "-");
  const backupDir = path.join(claudeDir, "vibemaxxer-backups", stamp);
  const tag = opts.dryRun ? "[DRY RUN] " : "";

  const backup = (p) => {
    if (opts.noBackup || opts.dryRun || !fs.existsSync(p)) return;
    copyRecursive(p, path.join(backupDir, path.relative(claudeDir, p)));
  };

  console.log(`Sync source : ${repoRoot}`);
  console.log(`Sync target : ${claudeDir}`);
  console.log(`Hook runtime: ${runtime}`);

  if (opts.uninstall) {
    const ops = planSync({ repoRoot, claudeDir, runtime });
    for (const op of ops) {
      if (op.kind === "block") {
        if (fs.existsSync(op.dest)) {
          console.log(`${tag}Remove managed block from ${op.dest}`);
          if (!opts.dryRun) { backup(op.dest); fs.writeFileSync(op.dest, upsertManagedBlock(fs.readFileSync(op.dest, "utf8"), "")); }
        }
      } else if (op.kind === "settings") {
        if (fs.existsSync(op.dest)) {
          console.log(`${tag}Remove Vibemaxxer hooks from ${op.dest}`);
          if (!opts.dryRun) { backup(op.dest); fs.writeFileSync(op.dest, JSON.stringify(removeHookSettings(readJson(op.dest)), null, 2) + "\n"); }
        }
      } else if ((op.kind === "dir" || op.kind === "write") && fs.existsSync(op.dest)) {
        console.log(`${tag}Remove ${op.dest}`);
        if (!opts.dryRun) { backup(op.dest); fs.rmSync(op.dest, { recursive: true, force: true }); }
      }
    }
    const vmDir = path.join(claudeDir, "vibemaxxer");
    if (fs.existsSync(vmDir)) {
      console.log(`${tag}Remove ${vmDir}`);
      if (!opts.dryRun) fs.rmSync(vmDir, { recursive: true, force: true });
    }
    console.log("Uninstall complete.");
    return;
  }

  const rulesBytes = fs.statSync(path.join(repoRoot, "Agent-Instructions", "rules", "AGENTS.md")).size;
  console.log(`AGENTS.md   : ${rulesBytes} / 24000 bytes`);

  for (const op of planSync({ repoRoot, claudeDir, runtime })) {
    if (op.kind === "copy") {
      console.log(`${tag}Copy   ${path.relative(repoRoot, op.src)} -> ${op.dest}`);
      if (!opts.dryRun) { backup(op.dest); fs.mkdirSync(path.dirname(op.dest), { recursive: true }); fs.copyFileSync(op.src, op.dest); }
    } else if (op.kind === "dir") {
      console.log(`${tag}Skill  ${path.basename(op.src)} -> ${op.dest}`);
      if (!opts.dryRun) { backup(op.dest); fs.rmSync(op.dest, { recursive: true, force: true }); copyRecursive(op.src, op.dest); }
    } else if (op.kind === "write") {
      console.log(`${tag}Command /${path.basename(op.dest, ".md")} -> ${op.dest}`);
      if (!opts.dryRun) { backup(op.dest); fs.mkdirSync(path.dirname(op.dest), { recursive: true }); fs.writeFileSync(op.dest, op.content); }
    } else if (op.kind === "block") {
      console.log(`${tag}Rules  managed block -> ${op.dest}`);
      if (!opts.dryRun) {
        backup(op.dest);
        const cur = fs.existsSync(op.dest) ? fs.readFileSync(op.dest, "utf8") : "";
        fs.mkdirSync(path.dirname(op.dest), { recursive: true });
        fs.writeFileSync(op.dest, upsertManagedBlock(cur, op.block));
      }
    } else if (op.kind === "settings") {
      console.log(`${tag}Hooks  PreToolUse/UserPromptSubmit/Stop -> ${op.dest}`);
      if (!opts.dryRun) {
        backup(op.dest);
        const next = buildHookSettings(readJson(op.dest), op.runtime, op.adapter);
        fs.writeFileSync(op.dest, JSON.stringify(next, null, 2) + "\n");
      }
    }
  }
  if (fs.existsSync(backupDir)) console.log(`Backup saved -> ${backupDir}`);
  console.log("Sync complete. Start a new Claude Code session to load rules, skills, commands and hooks.");
}

const samePath = (a, b) => (process.platform === "win32" ? a.toLowerCase() === b.toLowerCase() : a === b);
const isEntry = process.argv[1] && samePath(path.resolve(process.argv[1]), SELF);
if (isEntry) main();
