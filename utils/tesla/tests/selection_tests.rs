//! `--only` and `--filter`, and what a run says when there is nothing to check.

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;
use tesla::config::TeslaConfig;
use tesla::discover::{DiscoverOptions, DiscoveryPlan, ToolAvailability, discover_workspace};
use tesla::model::{CheckKind, CheckOutcome, CheckStatus, RunMode, RunReport, StackKind};
use tesla::report::render_human_report;

const CUSTOM: &str = r#"
[[custom]]
name = "adapter"
cwd = "claude"
program = "ant"
[[custom]]
name = "full path"
program = 'C:\Users\testuser\my tools\Ant.EXE'
[[custom]]
name = "script"
program = "python"
[[custom]]
name = "shell"
program = "powershell.exe"
"#;
const STACKS: &str = "Stacks found here: rust, ant, python, agent_instructions, custom.";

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

fn commit_all(root: &Path) {
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "init"]);
}

/// A Rust crate, an ANT package and an Agent-Instructions bundle. [`CUSTOM`] adds the rest.
fn mixed_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "Agent-Instructions/rules/AGENTS.md", "# Rules\n");
    write(root, "Agent-Instructions/scripts/sync.mjs", "");
    write(root, "Agent-Instructions/tests/hooks_test.mjs", "");
    write(
        root,
        "mcp server/package.json",
        r#"{"scripts":{"test":"ant test/smoke_test.mjs"}}"#,
    );
    write(
        root,
        "utils/tool/Cargo.toml",
        "[package]\nname = \"tool\"\n",
    );
    dir
}

fn options(only: &[&str], filter: Option<&str>) -> DiscoverOptions {
    DiscoverOptions {
        only_stacks: only.iter().map(|s| s.to_string()).collect(),
        path_filter: filter.map(str::to_string),
        ..Default::default()
    }
}

fn discover(root: &Path, custom: &str, opts: &DiscoverOptions) -> anyhow::Result<DiscoveryPlan> {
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
    let config: TeslaConfig = toml::from_str(custom).unwrap();
    discover_workspace(root, &config, opts, &tools)
}

fn names(root: &Path, opts: &DiscoverOptions) -> Vec<String> {
    let plan = discover(root, CUSTOM, opts).unwrap();
    assert_eq!(plan.no_checks, None);
    plan.checks.into_iter().map(|c| c.name).collect()
}

fn error(root: &Path, custom: &str, opts: &DiscoverOptions) -> String {
    discover(root, custom, opts).unwrap_err().to_string()
}

fn reason(root: &Path, custom: &str, opts: &DiscoverOptions) -> String {
    let plan = discover(root, custom, opts).unwrap();
    assert!(plan.checks.is_empty(), "{:?}", plan.checks);
    plan.no_checks.expect("an empty plan says why")
}

#[test]
fn only_picks_every_suite_that_the_tool_of_a_stack_runs() {
    let dir = mixed_repo();
    let only = |stacks: &[&str]| names(dir.path(), &options(stacks, None));
    let bundle = ["ant scripts/sync.mjs --dry-run", "ant tests/hooks_test.mjs"];

    assert_eq!(
        only(&["ant"]),
        [
            bundle[0],
            bundle[1],
            "ant test/smoke_test.mjs",
            "adapter",
            "full path"
        ]
    );
    assert_eq!(only(&["python"]), ["script"]);
    assert_eq!(
        only(&["custom"]),
        ["adapter", "full path", "script", "shell"]
    );
    assert_eq!(only(&["Agent-Instructions"]), bundle);
    assert_eq!(
        only(&[" PYTHON ", "", "agents"]),
        [bundle[0], bundle[1], "script"]
    );
}

#[test]
fn filter_accepts_paths_as_a_windows_shell_completes_them() {
    let dir = mixed_repo();
    let filtered = |text: &str| names(dir.path(), &options(&[], Some(text)));
    assert_eq!(filtered(r".\mcp server\"), ["ant test/smoke_test.mjs"]);
    assert_eq!(
        filtered(r"Utils\tool"),
        ["cargo clippy --all-targets", "cargo test"]
    );
    assert_eq!(
        filtered("adapt"),
        ["adapter"],
        "custom checks match by name"
    );
}

#[test]
fn a_selection_that_matches_nothing_is_an_error_naming_the_stacks_found() {
    let dir = mixed_repo();
    let root = dir.path();
    let failed = |only: &[&str], filter| error(root, CUSTOM, &options(only, filter));

    let unknown = format!("unknown stack \"banana\". {STACKS}");
    assert_eq!(failed(&["banana"], None), unknown);
    assert_eq!(failed(&["ant", "banana"], None), unknown);
    assert_eq!(
        failed(&["node"], None),
        format!("nothing matches --only node. {STACKS}")
    );
    assert_eq!(
        failed(&[], Some("zzz")),
        format!("nothing matches --filter \"zzz\". {STACKS}")
    );
    assert_eq!(
        failed(&["rust"], Some("mcp")),
        format!("nothing matches --only rust --filter \"mcp\". {STACKS}"),
        "each option alone matches something"
    );

    let empty = TempDir::new().unwrap();
    assert_eq!(
        error(empty.path(), "", &options(&["ant"], None)),
        "nothing matches --only ant. No test suite found here."
    );
}

#[test]
fn an_empty_plan_says_why() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let everything = options(&[], None);
    assert_eq!(reason(root, "", &everything), "no test suite found");

    write(root, "web/package.json", r#"{"name":"web"}"#);
    assert_eq!(reason(root, "", &everything), "no test suite found");
    assert_eq!(
        reason(root, "", &options(&["node"], None)),
        "no test suite found",
        "the stack is there, so asking for it is no mistake"
    );

    let quick = DiscoverOptions {
        mode: RunMode::Quick,
        ..options(&["custom"], None)
    };
    assert_eq!(reason(root, CUSTOM, &quick), "no check runs in quick mode");

    let skipped = DiscoverOptions {
        skip_kinds: vec!["custom".to_string()],
        ..everything
    };
    assert_eq!(
        reason(root, CUSTOM, &skipped),
        "--skip or skip_checks leaves nothing to run"
    );
}

#[test]
fn changed_says_whether_anything_changed_or_no_check_covers_it() {
    let dir = mixed_repo();
    let root = dir.path();
    write(root, "README.md", "# Demo\n");
    commit_all(root);
    let changed = |only: &[&str]| DiscoverOptions {
        changed_only: true,
        ..options(only, None)
    };

    let clean = "nothing changed since the last commit";
    assert_eq!(reason(root, "", &changed(&[])), clean);
    assert_eq!(reason(root, "", &changed(&["ant"])), clean);
    assert_eq!(
        error(root, "", &changed(&["python"])),
        "nothing matches --only python. Stacks found here: rust, ant, agent_instructions.",
        "a clean tree does not hide a wrong selection"
    );

    write(root, "README.md", "# Changed\n");
    assert_eq!(
        reason(root, "", &changed(&[])),
        "1 changed file but no check covers it"
    );
    write(root, "utils/tool/src/lib.rs", "");
    assert_eq!(
        reason(root, "", &changed(&["ant"])),
        "2 changed files but no --only ant check covers them"
    );
    assert_eq!(
        discover(root, "", &changed(&[])).unwrap().checks.len(),
        2,
        "the crate is covered"
    );
}

fn tesla(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tesla"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn cli_runs_ant_suites_and_exits_with_2_when_the_selection_is_wrong() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("my repo");
    write(
        &root,
        "my tools/ant.cmd",
        "@echo off\r\necho stand-in ran\r\n",
    );
    write(
        &root,
        ".tesla.toml",
        &format!(
            "[[custom]]\nname = \"suite\"\nprogram = '{}'\n",
            root.join("my tools").join("ant.cmd").display()
        ),
    );
    let root = root.to_str().unwrap();

    let ok = tesla(&["run", root, "--only", "ant", "--no-hygiene"]);
    let text = stdout(&ok);
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    assert!(text.starts_with("tesla [PASS] 1 passed ("), "{text}");
    assert!(text.contains("stand-in ran"), "{text}");

    let wrong = tesla(&["run", root, "--only", "banana", "--json"]);
    let message = String::from_utf8_lossy(&wrong.stderr).into_owned();
    assert_eq!(wrong.status.code(), Some(2));
    assert!(wrong.stdout.is_empty(), "scripts see no half-finished JSON");
    assert_eq!(
        message.trim_end(),
        "tesla error: unknown stack \"banana\". Stacks found here: ant, custom."
    );

    let missing = tesla(&["run", &format!("{root} typo")]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("not a folder"));
}

#[test]
fn cli_says_no_checks_instead_of_pass_when_nothing_runs() {
    let dir = mixed_repo();
    let root = dir.path();
    write(root, "README.md", "# Demo\n");
    write(root, "AGENTS.md", "# Demo\n");
    commit_all(root);
    let run = |extra: &str| tesla(&["run", root.to_str().unwrap(), "--changed", extra]);

    let text = run("--verbose");
    assert_eq!(text.status.code(), Some(0));
    assert!(
        stdout(&text).starts_with(
            "tesla [NO CHECKS] nothing changed since the last commit | hygiene clean ("
        ),
        "{text:?}"
    );

    // finish-push reads `overall_ok`, so an empty run must not look like a failed one.
    let out = run("--json");
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["overall_ok"], true);
    assert_eq!(json["no_checks"], "nothing changed since the last commit");

    write(root, "README.md", "[gone](./gone.md)\n");
    let failed = run("--verbose");
    assert_eq!(failed.status.code(), Some(1), "hygiene still counts");
    assert!(
        stdout(&failed).starts_with(
            "tesla [FAIL] no checks: 1 changed file but no check covers it | 1 hygiene finding ("
        ),
        "{failed:?}"
    );
}

fn outcome(kind: CheckKind, status: CheckStatus, summary: &str, tail: &[&str]) -> CheckOutcome {
    CheckOutcome {
        id: "id".to_string(),
        name: "check".to_string(),
        target: ".".to_string(),
        stack: StackKind::Custom,
        kind,
        status,
        exit_code: None,
        duration_ms: 0,
        summary: summary.to_string(),
        output_tail: tail.iter().map(|s| s.to_string()).collect(),
    }
}

fn report(checks: Vec<CheckOutcome>) -> RunReport {
    let mut report = RunReport {
        root: String::new(),
        mode: RunMode::Standard,
        duration_ms: 0,
        overall_ok: false,
        no_checks: None,
        totals: Default::default(),
        targets: Vec::new(),
        checks,
        hygiene_findings: Vec::new(),
        hygiene_ran: false,
    };
    report.recompute(false);
    report
}

#[test]
fn text_report_repeats_nothing_and_leaves_out_zero_counts() {
    let text = render_human_report(
        &report(vec![
            outcome(
                CheckKind::Test,
                CheckStatus::Pass,
                "12 passed, 0 failed",
                &[],
            ),
            outcome(CheckKind::Lint, CheckStatus::Pass, "Finished in 0.3s", &[]),
            outcome(
                CheckKind::Test,
                CheckStatus::Fail,
                "error: numbers differ",
                &["first", "error: numbers differ"],
            ),
            outcome(
                CheckKind::Test,
                CheckStatus::TimedOut,
                "Timed out after 5s",
                &["last"],
            ),
        ]),
        false,
    );
    assert!(
        text.starts_with("tesla [FAIL] 2 passed, 1 failed, 1 timed out (0.00s)\n"),
        "{text}"
    );
    assert!(text.contains("12 passed, 0 failed"), "{text}");
    assert!(!text.contains("Finished in"), "{text}");
    assert_eq!(text.matches("numbers differ").count(), 1, "{text}");
    assert!(text.contains("Timed out after 5s"), "{text}");
}

#[test]
fn checks_skipped_for_a_missing_tool_are_no_pass() {
    let skipped = || outcome(CheckKind::Test, CheckStatus::Skipped, "ANT not found", &[]);
    let all = report(vec![skipped(), skipped()]);
    assert!(all.overall_ok);
    let text = render_human_report(&all, false);
    assert!(
        text.starts_with("tesla [NO CHECKS] every check was skipped ("),
        "{text}"
    );
    assert!(text.contains("ANT not found"), "{text}");

    let some = report(vec![
        skipped(),
        outcome(CheckKind::Test, CheckStatus::Pass, "ok", &[]),
    ]);
    assert_eq!(some.no_checks, None);
}
