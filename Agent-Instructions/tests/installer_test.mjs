import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const scriptDir = path.dirname(path.resolve(process.argv[1]));
const monorepoRoot = path.dirname(path.dirname(scriptDir));
const installScript = path.join(monorepoRoot, "scripts", "install-tools.mjs");

function resolveAnt() {
  const fallback = path.join(os.homedir(), ".ant", "bin", "ant.exe");
  return fs.existsSync(fallback) ? fallback : "ant";
}

const antExe = resolveAnt();

function runInstaller(args) {
  const res = spawnSync(antExe, [installScript, ...args], {
    encoding: "utf8",
    windowsHide: true,
  });
  assert.equal(res.status, 0, `install-tools ${args.join(" ")} failed: ${res.stderr || res.stdout}`);
  return JSON.parse((res.stdout || "").trim());
}

const tmpBase = fs.mkdtempSync(path.join(os.tmpdir(), "vibemaxxer-installer-test-"));
const fakeRepo = path.join(tmpBase, "repo");
const fakeBin = path.join(tmpBase, "bin");

try {
  // Create fake built release EXEs for tesla & radiant plus a retired legacy bin in fakeBin
  const teslaExe = path.join(fakeRepo, "utils", "target", "release", "tesla.exe");
  const radiantExe = path.join(fakeRepo, "utils", "target", "release", "radiant.exe");
  fs.mkdirSync(path.dirname(teslaExe), { recursive: true });
  fs.mkdirSync(path.dirname(radiantExe), { recursive: true });
  fs.writeFileSync(teslaExe, "MZ-FAKE-TESLA", "utf8");
  fs.writeFileSync(radiantExe, "MZ-FAKE-RADIANT", "utf8");

  fs.mkdirSync(fakeBin, { recursive: true });
  fs.writeFileSync(path.join(fakeBin, "parm.exe"), "MZ-LEGACY-PARM", "utf8");

  // 1. status shows built vs not-built and detects retired legacy binaries
  const stBefore = runInstaller(["status", "--repo", fakeRepo, "--bin-dir", fakeBin, "--json"]);
  assert.equal(stBefore.ok, true);
  assert.equal(stBefore.tools.find((t) => t.name === "tesla").built, true);
  assert.equal(stBefore.tools.find((t) => t.name === "pharos").built, false);
  assert.ok(stBefore.shims.every((s) => !s.installed));
  assert.deepEqual(stBefore.retired_present, ["parm.exe"]);

  // 2. dry-run leaves legacy bin intact and writes nothing
  const dry = runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--dry-run", "--json"]);
  assert.equal(dry.dry_run, true);
  assert.ok(dry.installed_bins.includes("tesla.exe"));
  assert.ok(dry.installed_bins.includes("radiant.exe"));
  assert.deepEqual(dry.retired_removed, ["parm.exe"]);
  assert.ok(fs.existsSync(path.join(fakeBin, "parm.exe")), "dry-run must not remove retired bin");

  // 3. install copies built binaries, creates finish-push.cmd shim, and cleans retired legacy binaries
  const inst = runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.equal(inst.ok, true);
  assert.deepEqual(inst.installed_bins.sort(), ["radiant.exe", "tesla.exe"]);
  assert.deepEqual(inst.retired_removed, ["parm.exe"]);
  assert.ok(fs.existsSync(path.join(fakeBin, "tesla.exe")));
  assert.ok(fs.existsSync(path.join(fakeBin, "radiant.exe")));
  assert.ok(fs.existsSync(path.join(fakeBin, "finish-push.cmd")));
  assert.ok(!fs.existsSync(path.join(fakeBin, "parm.exe")), "retired bin must be cleaned on install");
  const shimContent = fs.readFileSync(path.join(fakeBin, "finish-push.cmd"), "utf8");
  assert.ok(shimContent.includes(".vibemaxxer\\scripts\\finish-push.mjs"));
  assert.ok(fs.existsSync(path.join(fakeBin, "vibemaxxer.cmd")));
  // Git Bash does not find .cmd files, and stumbles over Windows line endings.
  for (const name of ["finish-push", "vibemaxxer", "chompzilla"]) {
    const forBash = fs.readFileSync(path.join(fakeBin, name), "utf8");
    assert.ok(forBash.startsWith("#!/bin/sh\n") && forBash.includes(`/scripts/${name}.mjs"`) && !forBash.includes("\r"), name);
    // It would also rewrite `/api/users`, which Chompzilla sends to a server, into a Windows path.
    assert.equal(forBash.includes("MSYS_NO_PATHCONV=1"), name === "chompzilla", name);
  }

  // 4. status now sees up_to_date = true via SHA-256 comparison
  const stAfter = runInstaller(["status", "--repo", fakeRepo, "--bin-dir", fakeBin, "--json"]);
  assert.equal(stAfter.tools.find((t) => t.name === "tesla").up_to_date, true);
  assert.ok(stAfter.shims.every((s) => s.up_to_date));
  assert.deepEqual(stAfter.retired_present, []);

  // 5. Renamed tools: the old .exe stays until the new one is built, and already answers to the
  // new name. Then the new .exe takes over, and the old names become shims.
  const inBin = (name) => path.join(fakeBin, name);
  fs.writeFileSync(inBin("project-sync.exe"), "MZ-OLD-SYNC", "utf8");
  runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.ok(fs.existsSync(inBin("project-sync.exe")), "no replacement yet, so the old tool must stay");
  assert.match(fs.readFileSync(inBin("dyson.cmd"), "utf8"), /%~dp0project-sync\.exe/);
  assert.match(fs.readFileSync(inBin("dyson"), "utf8"), /\/project-sync\.exe" "\$@"/);
  fs.writeFileSync(path.join(path.dirname(teslaExe), "dyson.exe"), "MZ-NEW-SYNC", "utf8");
  const renamed = runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.deepEqual(renamed.retired_removed, ["project-sync.exe"]);
  for (const gone of ["project-sync.exe", "dyson.cmd", "dyson"]) assert.ok(!fs.existsSync(inBin(gone)), gone);
  for (const old of ["project-sync", "antigravity-sync"]) {
    assert.match(fs.readFileSync(inBin(`${old}.cmd`), "utf8"), /%~dp0dyson\.exe/);
    assert.match(fs.readFileSync(inBin(old), "utf8"), /\/dyson\.exe" "\$@"/);
  }

  // 6. uninstall removes all managed files cleanly
  const uninst = runInstaller(["uninstall", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.equal(uninst.ok, true);
  assert.ok(!fs.existsSync(path.join(fakeBin, "tesla.exe")));
  assert.ok(!fs.existsSync(path.join(fakeBin, "finish-push.cmd")));

  assert.deepEqual(fs.readdirSync(fakeBin), []);

  console.log("INSTALLER_TESTS_PASSED: 6/6");
} finally {
  fs.rmSync(tmpBase, { recursive: true, force: true });
}
