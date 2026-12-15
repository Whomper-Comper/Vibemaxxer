import fs from "node:fs";
import path from "node:path";
import os from "node:os";

const args = new Set(process.argv.slice(2));
const dryRun = args.has("--dry-run") || args.has("-n");
const noBackup = args.has("--no-backup");

const scriptDir = path.dirname(path.resolve(process.argv[1]));
const repoRoot = path.dirname(scriptDir);
const monorepoRoot = path.dirname(repoRoot);
const geminiRoot = path.join(os.homedir(), ".gemini");
const configRoot = path.join(geminiRoot, "config");
const skillsDest = path.join(configRoot, "skills");
const hooksDest = path.join(configRoot, "hooks");
const scriptsDest = path.join(configRoot, "scripts");
const actionsDest = path.join(configRoot, "actions");

const now = new Date();
const pad = (n) => String(n).padStart(2, "0");
const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
const backupDir = path.join(geminiRoot, ".backups", stamp);
let backedUp = false;

const sourceRules = path.join(repoRoot, "rules", "AGENTS.md");
const sourceSkills = path.join(repoRoot, "skills");
const sourceHooksJson = path.join(repoRoot, "hooks", "hooks.json");
const sourceHookScript = path.join(repoRoot, "hooks", "safety-guard.mjs");
const sourceLongWorkHook = path.join(repoRoot, "hooks", "long-work-ping.mjs");
const sourceFinishPush = path.join(repoRoot, "scripts", "finish-push.mjs");
const sourceActions = fs.existsSync(path.join(monorepoRoot, "actions"))
  ? path.join(monorepoRoot, "actions")
  : path.join(repoRoot, "actions");

const targetRules = path.join(geminiRoot, "AGENTS.md");
const targetHooksJson = path.join(configRoot, "hooks.json");
const targetHookScript = path.join(hooksDest, "safety-guard.mjs");
const targetLongWorkHook = path.join(hooksDest, "long-work-ping.mjs");
const targetFinishPush = path.join(scriptsDest, "finish-push.mjs");

function copyRecursive(src, dest) {
  const stat = fs.statSync(src);
  if (stat.isDirectory()) {
    fs.mkdirSync(dest, { recursive: true });
    for (const entry of fs.readdirSync(src)) {
      copyRecursive(path.join(src, entry), path.join(dest, entry));
    }
  } else {
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(src, dest);
  }
}

function backupIfExists(targetPath, label) {
  if (noBackup || dryRun || !fs.existsSync(targetPath)) return;
  const dest = path.join(backupDir, label);
  copyRecursive(targetPath, dest);
  backedUp = true;
}

for (const req of [sourceRules, sourceSkills, sourceHooksJson, sourceHookScript, sourceLongWorkHook, sourceFinishPush]) {
  if (!fs.existsSync(req)) {
    console.error(`Missing required source path: ${req}`);
    process.exit(1);
  }
}

const rulesBytes = fs.statSync(sourceRules).size;
if (rulesBytes >= 24000) {
  console.warn(`WARNING: rules/AGENTS.md is ${rulesBytes} bytes (cap is 24,000 bytes).`);
}

console.log(`Sync source : ${repoRoot}`);
console.log(`Sync target : ${geminiRoot}`);
console.log(`AGENTS.md   : ${rulesBytes} / 24000 bytes`);
if (dryRun) console.log("[DRY RUN] No files will be modified.");

// 1. Sync global AGENTS.md
if (dryRun) {
  console.log(`[DRY RUN] Would copy ${sourceRules} -> ${targetRules}`);
} else {
  backupIfExists(targetRules, "AGENTS.md");
  fs.mkdirSync(geminiRoot, { recursive: true });
  fs.copyFileSync(sourceRules, targetRules);
  console.log(`Synced rules  -> ${targetRules}`);
}

// 2. Sync skills
const skillEntries = fs.readdirSync(sourceSkills, { withFileTypes: true }).filter((d) => d.isDirectory());
for (const skill of skillEntries) {
  const srcDir = path.join(sourceSkills, skill.name);
  const destDir = path.join(skillsDest, skill.name);
  if (dryRun) {
    console.log(`[DRY RUN] Would sync skill '${skill.name}' -> ${destDir}`);
  } else {
    fs.mkdirSync(skillsDest, { recursive: true });
    if (fs.existsSync(destDir)) {
      backupIfExists(destDir, path.join("skills", skill.name));
      fs.rmSync(destDir, { recursive: true, force: true });
    }
    copyRecursive(srcDir, destDir);
    console.log(`Synced skill  -> ${destDir}`);
  }
}

// 3. Sync hooks.json, safety-guard.mjs, and long-work-ping.mjs
if (dryRun) {
  console.log(`[DRY RUN] Would copy ${sourceHooksJson} -> ${targetHooksJson}`);
  console.log(`[DRY RUN] Would copy ${sourceHookScript} -> ${targetHookScript}`);
  console.log(`[DRY RUN] Would copy ${sourceLongWorkHook} -> ${targetLongWorkHook}`);
} else {
  fs.mkdirSync(hooksDest, { recursive: true });
  backupIfExists(targetHooksJson, "hooks.json");
  backupIfExists(targetHookScript, path.join("hooks", "safety-guard.mjs"));
  backupIfExists(targetLongWorkHook, path.join("hooks", "long-work-ping.mjs"));
  fs.copyFileSync(sourceHooksJson, targetHooksJson);
  fs.copyFileSync(sourceHookScript, targetHookScript);
  fs.copyFileSync(sourceLongWorkHook, targetLongWorkHook);
  console.log(`Synced hooks  -> ${targetHooksJson}`);
  console.log(`Synced guard  -> ${targetHookScript}`);
  console.log(`Synced ping   -> ${targetLongWorkHook}`);
}

// 4. Sync global workflow scripts (finish-push.mjs)
if (dryRun) {
  console.log(`[DRY RUN] Would copy ${sourceFinishPush} -> ${targetFinishPush}`);
} else {
  fs.mkdirSync(scriptsDest, { recursive: true });
  backupIfExists(targetFinishPush, path.join("scripts", "finish-push.mjs"));
  fs.copyFileSync(sourceFinishPush, targetFinishPush);
  console.log(`Synced script -> ${targetFinishPush}`);
}

// 5. Sync actions (per managed entry so user-created custom actions in ~/.gemini/config/actions are preserved)
if (fs.existsSync(sourceActions)) {
  const actionEntries = fs.readdirSync(sourceActions, { withFileTypes: true });
  for (const entry of actionEntries) {
    const srcPath = path.join(sourceActions, entry.name);
    const destPath = path.join(actionsDest, entry.name);
    if (dryRun) {
      console.log(`[DRY RUN] Would sync action '${entry.name}' -> ${destPath}`);
    } else {
      fs.mkdirSync(actionsDest, { recursive: true });
      if (fs.existsSync(destPath)) {
        backupIfExists(destPath, path.join("actions", entry.name));
        fs.rmSync(destPath, { recursive: true, force: true });
      }
      copyRecursive(srcPath, destPath);
      console.log(`Synced action -> ${destPath}`);
    }
  }
}

if (backedUp) {
  console.log(`Backup saved  -> ${backupDir}`);
}
console.log("Sync complete.");
