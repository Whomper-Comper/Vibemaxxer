// Tests for scripts/sync.mjs. Every run uses its own temporary home folder.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.dirname(path.dirname(path.resolve(process.argv[1])));
const syncScript = path.join(root, "scripts", "sync.mjs");
const base = fs.mkdtempSync(path.join(os.tmpdir(), "vm-sync-"));
let count = 0;

function newHome(...agentDirs) {
  const home = path.join(base, `home${++count}`);
  for (const d of ["", ...agentDirs]) fs.mkdirSync(path.join(home, d), { recursive: true });
  return home;
}

function sync(home, ...args) {
  const res = spawnSync(process.execPath, [syncScript, "--home", home, "--json", ...args], { encoding: "utf8" });
  return { status: res.status, stderr: res.stderr, report: res.status === 0 ? JSON.parse(res.stdout) : null };
}

const has = (home, ...p) => fs.existsSync(path.join(home, ...p));
const read = (home, ...p) => fs.readFileSync(path.join(home, ...p), "utf8");
const put = (home, rel, text) => {
  fs.mkdirSync(path.dirname(path.join(home, rel)), { recursive: true });
  fs.writeFileSync(path.join(home, rel), text);
};
const scope = (report, name) => report.results.find((r) => r.scope === name);

try {
  // 1. Default: every agent found is synced, with one shared copy of hooks, scripts and actions
  {
    const home = newHome(".gemini", ".claude");
    const { report } = sync(home);
    assert.deepEqual(report.agents, ["antigravity", "claude"]);
    for (const f of ["hooks/user-approval.mjs", "hooks/safety-guard.mjs", "hooks/claude-hook-adapter.mjs", "scripts/finish-push.mjs", "scripts/vibemaxxer.mjs", "actions/organize-project.md"]) {
      assert.ok(has(home, ".vibemaxxer", f), f);
    }
    assert.match(read(home, ".gemini/config/hooks.json"), /\.vibemaxxer\\\\hooks\\\\safety-guard\.mjs/);
    assert.match(read(home, ".claude/settings.json"), /\.vibemaxxer\/hooks\/claude-hook-adapter\.mjs/);
    assert.ok(has(home, ".gemini/config/skills/project-library/SKILL.md"));
    assert.ok(has(home, ".claude/skills/project-library/SKILL.md"));
    // Installed scripts find their modules.
    for (const script of [".vibemaxxer/scripts/finish-push.mjs", ".gemini/config/scripts/finish-push.mjs", ".vibemaxxer/scripts/chompzilla.mjs"]) {
      const res = spawnSync("ant", [path.join(home, script), "--help"], { encoding: "utf8", windowsHide: true });
      assert.equal(res.status, 0, `${script}: ${res.stderr}`);
      assert.match(res.stdout, script.includes("chompzilla") ? /chompzilla db/ : /finish-push/);
    }
    assert.equal(read(home, ".gemini/AGENTS.md"), read(home, ".claude/vibemaxxer/AGENTS.md"));

    // 2. Second run changes nothing and makes no backup
    const again = sync(home).report;
    for (const r of again.results) {
      assert.deepEqual([r.written, r.removed, r.backup], [[], [], null], r.scope);
    }
    assert.ok(!has(home, ".gemini/.backups") && !has(home, ".claude/vibemaxxer-backups"));

    // 3. Only the file that differs is written, after a backup
    put(home, ".gemini/config/skills/bug-hunt/SKILL.md", "edited");
    const fix = scope(sync(home).report, "antigravity");
    assert.deepEqual(fix.written, ["config/skills/bug-hunt/SKILL.md"]);
    assert.equal(fs.readFileSync(path.join(fix.backup, "config/skills/bug-hunt/SKILL.md"), "utf8"), "edited");
  }

  // Antigravity inside T3 Code: hooks go into each of its profiles, and nothing else does
  {
    const home = newHome(".gemini");
    const profiles = ".t3/userdata/providers/antigravity";
    put(home, `${profiles}/abc123/config/mcp_config.json`, "{}");
    put(home, `${profiles}/abc123/config/hooks.json`, "old");
    put(home, `${profiles}/unused/notes.txt`, "no profile");
    const t3 = scope(sync(home).report, "antigravity-t3");
    assert.deepEqual(t3.written, ["abc123/config/hooks.json"]);
    assert.equal(read(home, `${profiles}/abc123/config/hooks.json`), read(home, ".gemini/config/hooks.json"));
    assert.equal(fs.readFileSync(path.join(t3.backup, "abc123/config/hooks.json"), "utf8"), "old");
    assert.deepEqual(fs.readdirSync(path.join(home, profiles)).sort(), ["abc123", "unused"], "T3 Code would take a backup folder for a profile");
    assert.deepEqual(scope(sync(home).report, "antigravity-t3").written, []);
    assert.equal(scope(sync(newHome(".gemini")).report, "antigravity-t3"), undefined);
  }

  // 4. One agent only: the other is left alone, and a missing one is created when named
  {
    const home = newHome(".gemini");
    const { report } = sync(home, "--agent", "claude");
    assert.deepEqual(report.agents, ["claude"]);
    assert.ok(has(home, ".claude/CLAUDE.md"));
    assert.deepEqual(fs.readdirSync(path.join(home, ".gemini")), []);
  }

  // 5. Dry run writes nothing at all
  {
    const home = newHome(".gemini", ".claude");
    const { report } = sync(home, "--dry-run");
    assert.ok(report.results.every((r) => r.written.length > 0));
    assert.ok(!has(home, ".vibemaxxer"));
    assert.deepEqual(fs.readdirSync(path.join(home, ".claude")), []);
  }

  // 6. Renamed items: the old copy is backed up and removed; the user's own files stay
  {
    const home = newHome(".gemini", ".claude");
    put(home, ".gemini/config/skills/antigravity-library/SKILL.md", "old skill");
    put(home, ".gemini/config/skills/my-skill/SKILL.md", "mine");
    put(home, ".gemini/config/actions/unify-antigravity-library.md", "old action");
    put(home, ".gemini/config/actions/my-action.md", "mine");
    put(home, ".claude/commands/vm-clean-computer-and-antigravity.md", "old command");
    put(home, ".claude/commands/vm-mine.md", "mine");
    put(home, ".claude/vibemaxxer/scripts/finish-push.mjs", "old script");
    const { report } = sync(home);
    const ag = scope(report, "antigravity");
    const cc = scope(report, "claude");
    assert.ok(!has(home, ".gemini/config/skills/antigravity-library"));
    assert.ok(!has(home, ".gemini/config/actions/unify-antigravity-library.md"));
    assert.ok(!has(home, ".claude/commands/vm-clean-computer-and-antigravity.md"));
    assert.ok(!has(home, ".claude/vibemaxxer/scripts"));
    assert.equal(fs.readFileSync(path.join(ag.backup, "config/skills/antigravity-library/SKILL.md"), "utf8"), "old skill");
    assert.equal(fs.readFileSync(path.join(cc.backup, "vibemaxxer/scripts/finish-push.mjs"), "utf8"), "old script");
    for (const f of [".gemini/config/skills/my-skill/SKILL.md", ".gemini/config/actions/my-action.md", ".claude/commands/vm-mine.md"]) {
      assert.equal(read(home, f), "mine", f);
    }
  }

  // 7. Mistakes are reported instead of guessed at
  {
    const home = newHome();
    assert.match(sync(home).stderr, /No agent found/);
    assert.match(sync(home, "--agent", "cursor").stderr, /Unknown agent: cursor/);
    assert.match(sync(home, "--dryrun").stderr, /Unknown option: --dryrun/);
    assert.match(sync(home, "--agent", "all", "--uninstall").stderr, /--agent claude only/);
    assert.ok(!has(home, ".vibemaxxer"));
    // Broken settings must stop the sync before anything is written.
    const broken = newHome(".claude");
    put(broken, ".claude/settings.json", "{ not json");
    assert.equal(sync(broken).status, 1);
    assert.equal(read(broken, ".claude/settings.json"), "{ not json");
    assert.ok(!has(broken, ".vibemaxxer"));
  }

  // 8. Claude Code command descriptions are complete sentences short enough to display
  {
    const home = newHome(".claude");
    sync(home);
    const commands = fs.readdirSync(path.join(home, ".claude", "commands"));
    assert.equal(commands.length, 4);
    for (const c of commands) {
      const description = JSON.parse(read(home, ".claude/commands", c).match(/^description: (.+)$/m)[1]);
      assert.ok(description.length > 40 && description.length <= 110, `${c}: ${description.length} characters`);
    }
  }

  console.log("SYNC_TESTS_PASSED: 8/8");
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
