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
  // Create fake built release EXEs for vibetest & parm
  const vtExe = path.join(fakeRepo, "utils", "vibetest", "target", "release", "vibetest.exe");
  const parmExe = path.join(fakeRepo, "utils", "parm", "target", "release", "parm.exe");
  fs.mkdirSync(path.dirname(vtExe), { recursive: true });
  fs.mkdirSync(path.dirname(parmExe), { recursive: true });
  fs.writeFileSync(vtExe, "MZ-FAKE-VIBETEST", "utf8");
  fs.writeFileSync(parmExe, "MZ-FAKE-PARM", "utf8");

  // 1. status shows built vs not-built accurately
  const stBefore = runInstaller(["status", "--repo", fakeRepo, "--bin-dir", fakeBin, "--json"]);
  assert.equal(stBefore.ok, true);
  assert.equal(stBefore.tools.find((t) => t.name === "vibetest").built, true);
  assert.equal(stBefore.tools.find((t) => t.name === "et").built, false);
  assert.equal(stBefore.shim.installed, false);

  // 2. dry-run creates nothing
  const dry = runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--dry-run", "--json"]);
  assert.equal(dry.dry_run, true);
  assert.ok(dry.installed_bins.includes("vibetest.exe"));
  assert.ok(dry.installed_bins.includes("parm.exe"));
  assert.ok(!fs.existsSync(fakeBin), "dry-run must not create bin dir");

  // 3. install copies built binaries and creates finish-push.cmd shim
  const inst = runInstaller(["install", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.equal(inst.ok, true);
  assert.deepEqual(inst.installed_bins.sort(), ["parm.exe", "vibetest.exe"]);
  assert.ok(fs.existsSync(path.join(fakeBin, "vibetest.exe")));
  assert.ok(fs.existsSync(path.join(fakeBin, "parm.exe")));
  assert.ok(fs.existsSync(path.join(fakeBin, "finish-push.cmd")));
  const shimContent = fs.readFileSync(path.join(fakeBin, "finish-push.cmd"), "utf8");
  assert.ok(shimContent.includes("finish-push.mjs"));

  // 4. status now sees up_to_date = true via SHA-256 comparison
  const stAfter = runInstaller(["status", "--repo", fakeRepo, "--bin-dir", fakeBin, "--json"]);
  assert.equal(stAfter.tools.find((t) => t.name === "vibetest").up_to_date, true);
  assert.equal(stAfter.shim.up_to_date, true);

  // 5. uninstall removes all managed files cleanly
  const uninst = runInstaller(["uninstall", "--repo", fakeRepo, "--bin-dir", fakeBin, "--no-path", "--json"]);
  assert.equal(uninst.ok, true);
  assert.ok(!fs.existsSync(path.join(fakeBin, "vibetest.exe")));
  assert.ok(!fs.existsSync(path.join(fakeBin, "finish-push.cmd")));

  console.log("INSTALLER_TESTS_PASSED: 5/5");
} finally {
  fs.rmSync(tmpBase, { recursive: true, force: true });
}
