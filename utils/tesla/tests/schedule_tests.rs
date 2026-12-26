//! Change selection, side-by-side scheduling, and separate compile/run limits.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use tesla::config::TeslaConfig;
use tesla::discover::{DiscoverOptions, DiscoveryPlan, ToolAvailability, discover_workspace};
use tesla::model::{CheckKind, CheckSpec, CheckStatus, PrepareStep, StackKind};
use tesla::resources::job_limit;
use tesla::runner::{RunOptions, execute_checks, execute_single_check};

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=testuser@users.noreply.github.com",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// `app` depends on `lib-a` (through a Windows-only table); `solo` depends on nothing.
fn workspace_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(
        root,
        "utils/Cargo.toml",
        "[workspace]\nmembers = [\"app\", \"lib-a\", \"solo\"]\n",
    );
    write(root, "utils/Cargo.lock", "");
    write(
        root,
        "utils/lib-a/Cargo.toml",
        "[package]\nname = \"lib-a\"\n",
    );
    write(root, "utils/lib-a/src/lib.rs", "// lib-a\n");
    write(
        root,
        "utils/app/Cargo.toml",
        "[package]\nname = \"app\"\n[target.'cfg(windows)'.dependencies]\nlib-a = { path = \"../lib-a\" }\n",
    );
    write(root, "utils/app/src/lib.rs", "// app\n");
    write(
        root,
        "utils/solo/Cargo.toml",
        "[package]\nname = \"solo\"\n",
    );
    write(root, "utils/solo/src/lib.rs", "// solo crate\n");
    write(root, "bot/Cargo.toml", "[package]\nname = \"bot\"\n");
    write(root, "README.md", "# Demo\n");
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "init"]);
    dir
}

fn plan_changed(root: &Path, config: &TeslaConfig) -> DiscoveryPlan {
    let tools = ToolAvailability {
        cargo: true,
        clippy: true,
        rustfmt: true,
        ant: Some("ant".to_string()),
        pnpm: true,
        npm: true,
        python: true,
        ruff: false,
    };
    let opts = DiscoverOptions {
        changed_only: true,
        ..Default::default()
    };
    discover_workspace(root, config, &opts, &tools).unwrap()
}

fn test_args(plan: &DiscoveryPlan, target: &str) -> Vec<String> {
    plan.checks
        .iter()
        .find(|c| c.target_rel == target && c.kind == CheckKind::Test)
        .unwrap_or_else(|| panic!("no test check for {target}: {:?}", plan.targets))
        .args
        .clone()
}

fn spec(id: &str, cwd: &Path, script: &str) -> CheckSpec {
    CheckSpec {
        id: id.to_string(),
        name: id.to_string(),
        target_rel: id.to_string(),
        stack: StackKind::Custom,
        kind: CheckKind::Custom,
        program: "powershell.exe".to_string(),
        args: vec!["-NoProfile".into(), "-Command".into(), script.to_string()],
        cwd: cwd.to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: 30,
        prepare: None,
        warn_only: false,
        skip_reason: None,
    }
}

#[test]
fn root_docs_select_nothing_but_root_build_files_select_everything() {
    let dir = workspace_repo();
    let root = dir.path();
    write(root, "README.md", "# Changed\n");
    assert!(
        plan_changed(root, &TeslaConfig::default())
            .targets
            .is_empty()
    );

    write(root, "rust-toolchain.toml", "[toolchain]\n");
    let plan = plan_changed(root, &TeslaConfig::default());
    assert_eq!(plan.targets.len(), 2, "{:?}", plan.targets);
    assert_eq!(
        test_args(&plan, "utils"),
        ["test", "--workspace", "--no-fail-fast"]
    );
}

#[test]
fn changed_member_also_selects_the_crates_that_depend_on_it() {
    let dir = workspace_repo();
    let root = dir.path();
    write(root, "utils/lib-a/src/lib.rs", "pub fn a() {}\n");
    let plan = plan_changed(root, &TeslaConfig::default());
    assert_eq!(plan.targets.len(), 1, "bot untouched: {:?}", plan.targets);
    assert_eq!(
        test_args(&plan, "utils"),
        ["test", "-p", "app", "-p", "lib-a", "--no-fail-fast"]
    );

    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "a"]);
    write(root, "utils/app/src/lib.rs", "pub fn b() {}\n");
    assert_eq!(
        test_args(&plan_changed(root, &TeslaConfig::default()), "utils"),
        ["test", "-p", "app", "--no-fail-fast"],
        "a dependent does not select its dependency"
    );
}

#[test]
fn workspace_lockfile_selects_all_members_and_new_files_are_seen() {
    let dir = workspace_repo();
    let root = dir.path();
    write(root, "utils/Cargo.lock", "# bumped\n");
    let plan = plan_changed(root, &TeslaConfig::default());
    assert_eq!(
        test_args(&plan, "utils"),
        ["test", "--workspace", "--no-fail-fast"]
    );

    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "lock"]);
    write(root, "utils/solo/tests/new_dir/case.rs", "// new\n");
    assert_eq!(
        test_args(&plan_changed(root, &TeslaConfig::default()), "utils"),
        ["test", "-p", "solo", "--no-fail-fast"]
    );
}

#[test]
fn renames_count_for_both_crates_and_subfolder_roots_work() {
    let dir = workspace_repo();
    let root = dir.path();
    git(
        root,
        &["mv", "utils/solo/src/lib.rs", "utils/app/src/moved.rs"],
    );
    // Run on utils/ itself, below the repository root.
    let plan = plan_changed(&root.join("utils"), &TeslaConfig::default());
    assert_eq!(
        test_args(&plan, "."),
        ["test", "-p", "app", "-p", "solo", "--no-fail-fast"]
    );
}

#[test]
fn custom_checks_follow_their_paths_when_only_changes_are_tested() {
    let dir = workspace_repo();
    let root = dir.path();
    let config: TeslaConfig = toml::from_str(
        "[[custom]]\nname = \"site\"\nprogram = \"ant\"\npaths = [\"website\"]\n\
         [[custom]]\nname = \"always\"\nprogram = \"ant\"\n",
    )
    .unwrap();
    let names = |plan: DiscoveryPlan| -> Vec<String> {
        plan.checks
            .into_iter()
            .filter(|c| c.stack == StackKind::Custom)
            .map(|c| c.name)
            .collect()
    };
    write(root, "website-old/a.md", "x");
    assert_eq!(names(plan_changed(root, &config)), ["always"]);
    write(root, "website/a.md", "x");
    assert_eq!(names(plan_changed(root, &config)), ["site", "always"]);
}

#[test]
fn light_checks_overlap_but_one_folder_stays_in_order() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    // Each side waits for a file the other side writes, so this only passes if they overlap.
    let meet = |mine: &str, other: &str| {
        format!(
            "Set-Content '../{mine}' x; \
             for ($i = 0; $i -lt 200 -and !(Test-Path '../{other}'); $i++) {{ Start-Sleep -Milliseconds 100 }}; \
             if (!(Test-Path '../{other}')) {{ exit 1 }}"
        )
    };
    let specs = vec![
        spec("a1", &a, &meet("a.txt", "b.txt")),
        spec("b1", &b, &meet("b.txt", "a.txt")),
        spec("a2", &a, "if (!(Test-Path '../a.txt')) { exit 1 }"),
    ];
    let out = execute_checks(&specs, RunOptions::default());
    let ids: Vec<&str> = out.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["a1", "b1", "a2"], "report keeps the planned order");
    assert!(out.iter().all(|o| o.status == CheckStatus::Pass), "{out:?}");
}

#[test]
fn fail_fast_skips_later_checks_in_the_group() {
    let dir = TempDir::new().unwrap();
    let specs = vec![
        spec("first", dir.path(), "exit 1"),
        spec("second", dir.path(), "exit 0"),
    ];
    let opts = RunOptions {
        fail_fast: true,
        ..Default::default()
    };
    assert_eq!(execute_checks(&specs, opts).len(), 1);
    assert_eq!(execute_checks(&specs, RunOptions::default()).len(), 2);
}

#[test]
fn slow_preparation_does_not_use_up_the_run_limit_and_its_failure_is_reported() {
    let dir = TempDir::new().unwrap();
    let prep = |script: &str, timeout_secs: u64| {
        Some(PrepareStep {
            args: vec!["-NoProfile".into(), "-Command".into(), script.to_string()],
            timeout_secs,
        })
    };
    let mut check = spec("t", dir.path(), "Write-Output ran");
    check.timeout_secs = 8;
    check.prepare = prep("Start-Sleep -Seconds 9", 30);
    let started = Instant::now();
    let ok = execute_single_check(&check, RunOptions::default());
    assert_eq!(ok.status, CheckStatus::Pass, "{ok:?}");
    assert!(started.elapsed() >= Duration::from_secs(9));

    check.prepare = prep("Write-Output 'error: does not build'; exit 3", 30);
    let failed = execute_single_check(&check, RunOptions::default());
    assert_eq!(failed.status, CheckStatus::Fail);
    assert_eq!(failed.exit_code, Some(3));
    assert!(failed.summary.contains("does not build"), "{failed:?}");

    check.prepare = prep("Start-Sleep -Seconds 30", 1);
    let slow = execute_single_check(&check, RunOptions::default());
    assert_eq!(slow.status, CheckStatus::TimedOut);
    assert!(slow.summary.contains("after 1s"), "{}", slow.summary);
}

#[test]
fn cargo_jobs_shrink_only_when_memory_is_tight() {
    assert_eq!(job_limit(12, 1_300), Some(4));
    assert_eq!(job_limit(12, 3_072), Some(6));
    assert_eq!(job_limit(12, 16_000), None);
    assert_eq!(job_limit(4, 500), None, "never below the floor");
}
