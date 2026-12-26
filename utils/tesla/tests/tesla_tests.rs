use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::thread;
use std::time::Duration;
use tempfile::TempDir;
use tesla::config::{HygieneConfig, TeslaConfig};
use tesla::discover::{DiscoverOptions, ToolAvailability, discover_workspace};
use tesla::hygiene::run_hygiene;
use tesla::logs::{RollOptions, compact_failure_tail, roll_log, summarize_stats};
use tesla::model::{CheckKind, CheckSpec, CheckStatus, FindingSeverity, RunMode, StackKind};
use tesla::runner::{RunOptions, compact_tail, execute_checks, execute_single_check, strip_ansi};
use tesla::safety::{forbidden_exe_builder_reason, script_body_has_exe_builder};

fn s(v: &str) -> String {
    v.to_string()
}

fn mock_tools() -> ToolAvailability {
    ToolAvailability {
        cargo: true,
        clippy: true,
        rustfmt: true,
        ant: Some("ant".to_string()),
        pnpm: true,
        npm: true,
        python: true,
        ruff: false,
    }
}

#[test]
fn safety_guard_blocks_rule3_exe_builders_and_allows_verifiers() {
    assert!(forbidden_exe_builder_reason("ant", &[s("compile"), s("app.ts")]).is_some());
    assert!(
        forbidden_exe_builder_reason("ant", &[s("x"), s("pyinstaller"), s("app.py")]).is_some()
    );
    assert!(forbidden_exe_builder_reason("pyinstaller", &[s("main.py")]).is_some());
    assert!(forbidden_exe_builder_reason("python", &[s("-m"), s("nuitka"), s("app.py")]).is_some());
    assert!(forbidden_exe_builder_reason("cargo", &[s("build"), s("--release")]).is_some());
    assert!(forbidden_exe_builder_reason("cargo", &[s("tauri"), s("build")]).is_some());
    assert!(forbidden_exe_builder_reason("tauri", &[s("build")]).is_some());
    assert!(forbidden_exe_builder_reason("electron-builder", &[]).is_some());
    assert!(forbidden_exe_builder_reason("electron-forge", &[s("make")]).is_some());
    assert!(forbidden_exe_builder_reason("iscc", &[s("setup.iss")]).is_some());
    assert!(forbidden_exe_builder_reason("npx", &[s("electron-builder")]).is_some());
    assert!(
        forbidden_exe_builder_reason("cmd.exe", &[s("/c"), s("ant compile main.ts -o out.exe")])
            .is_some()
    );
    assert!(script_body_has_exe_builder("echo hi && ant compile index.ts -o a.exe").is_some());

    assert!(forbidden_exe_builder_reason("cargo", &[s("test")]).is_none());
    assert!(forbidden_exe_builder_reason("cargo", &[s("clippy"), s("--all-targets")]).is_none());
    assert!(
        forbidden_exe_builder_reason("cargo", &[s("check"), s("--no-default-features")]).is_none()
    );
    assert!(forbidden_exe_builder_reason("ant", &[s("test/mcp_test.mjs")]).is_none());
    assert!(forbidden_exe_builder_reason("ant", &[s("run"), s("test")]).is_none());
    assert!(forbidden_exe_builder_reason("python", &[s("-m"), s("pytest"), s("-q")]).is_none());
    assert!(script_body_has_exe_builder("ant test/run.mjs && echo done").is_none());
}

#[test]
fn hygiene_detects_secrets_personal_paths_links_caps_and_supports_both_ignore_markers() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    fs::write(root.join("EXISTS.md"), "ok\n").unwrap();
    fs::write(
        root.join("README.md"),
        "# Demo\n\nSee [Good](./EXISTS.md) and [Missing](./DOES_NOT_EXIST.md).\n\
         Also `inline [ignored](./nope.md)` and [web](https://example.com).\n\
         ```markdown\n\
         [in-fence](./also-ignored.md)\n\
         ```\n",
    )
    .unwrap();
    fs::write(root.join("AGENTS.md"), "# Agent rules\n").unwrap();

    fs::write(root.join(".env"), "TOKEN=abc\n").unwrap();
    fs::write(root.join(".env.example"), "TOKEN=placeholder\n").unwrap();

    let fake_pem = format!("{}PRIVATE KEY-----", "-----BEGIN ");
    let fake_aws = format!("{}IOSFODNN7EXAMPLE", "AKIA");
    let fake_gh = format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let fake_user_path = format!(r"C:\Users\{}\Projects", "RealPersonName");
    let safe_placeholder = r"C:\Users\YOUR_USER\Projects";
    let ignored_tesla = format!(r"C:\Users\{}\Tmp // tesla:ignore", "IgnoredOne");
    let ignored_legacy = format!(r"C:\Users\{}\Tmp // vibetest:ignore", "IgnoredTwo");

    fs::write(
        root.join("sample.txt"),
        format!(
            "{fake_pem}\n{fake_aws}\n{fake_gh}\n{fake_user_path}\n{safe_placeholder}\n{ignored_tesla}\n{ignored_legacy}\n"
        ),
    )
    .unwrap();

    fs::create_dir_all(root.join("rules")).unwrap();
    fs::write(root.join("rules").join("AGENTS.md"), "a".repeat(25_000)).unwrap();

    fs::write(
        root.join("library.json"),
        r#"{"schema_version":1,"entries":[{"id":"tools/Vibecode-QOL","relative_path":"../escape"}]}"#,
    )
    .unwrap();

    let findings = run_hygiene(root, &HygieneConfig::default());

    assert!(
        findings
            .iter()
            .any(|f| f.rule == "hygiene/secret-file" && f.path == ".env")
    );
    assert!(!findings.iter().any(|f| f.path == ".env.example"));
    assert!(
        findings
            .iter()
            .filter(|f| f.rule == "hygiene/secret-value" && f.path == "sample.txt")
            .count()
            >= 3
    );
    let pii: Vec<_> = findings
        .iter()
        .filter(|f| f.rule == "hygiene/personal-path")
        .collect();
    assert_eq!(
        pii.len(),
        1,
        "expected exactly 1 personal-path finding: {pii:?}"
    );
    assert!(pii[0].message.contains("RealPersonName"));

    let links: Vec<_> = findings
        .iter()
        .filter(|f| f.rule == "hygiene/markdown-links")
        .collect();
    assert_eq!(links.len(), 1);
    assert!(links[0].message.contains("DOES_NOT_EXIST.md"));

    assert!(
        findings
            .iter()
            .any(|f| { f.rule == "hygiene/agents-md-cap" && f.severity == FindingSeverity::Error })
    );
    assert!(
        findings
            .iter()
            .filter(|f| f.rule == "hygiene/library-manifest")
            .count()
            >= 2
    );
}

#[test]
fn discovery_detects_multi_stack_workspace_and_respects_modes_and_filters() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    let rust_dir = root.join("crates").join("my-tool");
    fs::create_dir_all(&rust_dir).unwrap();
    fs::write(
        rust_dir.join("Cargo.toml"),
        "[package]\nname = \"my-tool\"\nversion = \"0.1.0\"\n\n[features]\ndefault = [\"extra\"]\nextra = []\n",
    )
    .unwrap();

    let ant_dir = root.join("mcp");
    fs::create_dir_all(ant_dir.join("test")).unwrap();
    fs::write(ant_dir.join("ant.lock"), "").unwrap();
    fs::write(
        ant_dir.join("package.json"),
        r#"{"name":"demo-mcp","scripts":{"test":"ant test/smoke_test.mjs"}}"#,
    )
    .unwrap();
    fs::write(
        ant_dir.join("test").join("smoke_test.mjs"),
        "console.log('ok');",
    )
    .unwrap();

    let node_dir = root.join("web");
    fs::create_dir_all(&node_dir).unwrap();
    fs::write(node_dir.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();
    fs::write(
        node_dir.join("package.json"),
        r#"{"name":"web","scripts":{"typecheck":"tsc --noEmit","test":"electron-builder"}}"#,
    )
    .unwrap();

    let py_dir = root.join("pyapp");
    fs::create_dir_all(py_dir.join("tests")).unwrap();
    fs::write(
        py_dir.join("pyproject.toml"),
        "[project]\nname = \"pyapp\"\n",
    )
    .unwrap();
    fs::write(py_dir.join("main.py"), "def add(a, b):\n    return a + b\n").unwrap();
    fs::write(
        py_dir.join("tests").join("test_add.py"),
        "def test_ok():\n    assert 1 == 1\n",
    )
    .unwrap();

    let agent_dir = root.join("Agent-Instructions");
    fs::create_dir_all(agent_dir.join("rules")).unwrap();
    fs::create_dir_all(agent_dir.join("scripts")).unwrap();
    fs::create_dir_all(agent_dir.join("tests")).unwrap();
    fs::write(agent_dir.join("rules").join("AGENTS.md"), "# Rules\n").unwrap();
    fs::write(
        agent_dir.join("scripts").join("sync.mjs"),
        "console.log('dry');",
    )
    .unwrap();
    fs::write(
        agent_dir.join("tests").join("hooks_test.mjs"),
        "console.log('ok');",
    )
    .unwrap();

    let cfg = TeslaConfig::default();
    let tools = mock_tools();

    let full = discover_workspace(
        root,
        &cfg,
        &DiscoverOptions {
            mode: RunMode::Full,
            ..Default::default()
        },
        &tools,
    )
    .unwrap();

    assert!(full.targets.iter().any(|t| t.stack == StackKind::Rust));
    assert!(full.targets.iter().any(|t| t.stack == StackKind::Ant));
    assert!(full.targets.iter().any(|t| t.stack == StackKind::Node));
    assert!(full.targets.iter().any(|t| t.stack == StackKind::Python));
    assert!(
        full.targets
            .iter()
            .any(|t| t.stack == StackKind::AgentInstructions)
    );
    assert!(
        full.checks
            .iter()
            .any(|c| c.id.ends_with(":no-default-features"))
    );
    assert!(full.checks.iter().any(|c| c.id.ends_with(":fmt")));

    let node_test = full
        .checks
        .iter()
        .find(|c| c.id == "node:web:test")
        .expect("expected node:web:test");
    assert!(
        node_test
            .skip_reason
            .as_deref()
            .unwrap_or("")
            .contains("Rule 3")
    );

    let quick = discover_workspace(
        root,
        &cfg,
        &DiscoverOptions {
            mode: RunMode::Quick,
            ..Default::default()
        },
        &tools,
    )
    .unwrap();
    assert!(quick.checks.iter().all(|c| c.kind != CheckKind::Test));
    assert!(quick.checks.iter().all(|c| c.kind != CheckKind::Format));

    let filtered = discover_workspace(
        root,
        &cfg,
        &DiscoverOptions {
            mode: RunMode::Standard,
            only_stacks: vec![s("rust")],
            path_filter: Some(s("my-tool")),
            skip_kinds: vec![s("clippy")],
            ..Default::default()
        },
        &tools,
    )
    .unwrap();
    assert_eq!(filtered.targets.len(), 1);
    assert_eq!(filtered.checks.len(), 1);
    assert_eq!(filtered.checks[0].kind, CheckKind::Test);
}

#[test]
fn runner_enforces_timeout_and_kills_windows_process_tree() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    let pid_file = root.join("child.pid");
    let script_path = root.join("hang.ps1");
    fs::write(
        &script_path,
        format!(
            "$child = Start-Process -FilePath 'powershell.exe' -ArgumentList '-NoProfile','-Command','Start-Sleep -Seconds 30' -PassThru -WindowStyle Hidden\n\
             Set-Content -Path '{}' -Value $child.Id\n\
             Write-Output \"CHILD_PID=$($child.Id)\"\n\
             [Console]::Out.Flush()\n\
             Start-Sleep -Seconds 30\n",
            pid_file.display()
        ),
    )
    .unwrap();

    let spec = CheckSpec {
        id: "custom:hang".to_string(),
        name: "Hanging check".to_string(),
        target_rel: ".".to_string(),
        stack: StackKind::Custom,
        kind: CheckKind::Custom,
        program: "powershell.exe".to_string(),
        args: vec![
            s("-NoProfile"),
            s("-ExecutionPolicy"),
            s("Bypass"),
            s("-File"),
            script_path.to_string_lossy().to_string(),
        ],
        cwd: root.to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: 2,
        prepare: None,
        warn_only: false,
        skip_reason: None,
    };

    let outcome = execute_single_check(&spec, RunOptions::default());
    assert_eq!(outcome.status, CheckStatus::TimedOut);
    assert_eq!(outcome.exit_code, Some(124));
    assert!(outcome.summary.contains("Timed out"));

    if let Ok(raw_pid) = fs::read_to_string(&pid_file)
        && let Ok(cpid) = raw_pid.trim().parse::<u32>()
    {
        thread::sleep(Duration::from_millis(250));
        let alive = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {cpid}"), "/NH"])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&alive.stdout);
        assert!(
            !stdout.contains(&cpid.to_string()),
            "Timed-out check leaked grandchild PID {cpid}: {stdout}"
        );
    }
}

#[test]
fn runner_keeps_passing_output_compact_and_blocks_rule3_custom_check() {
    let dir = TempDir::new().unwrap();
    let pass_spec = CheckSpec {
        id: "custom:ok".to_string(),
        name: "Echo ok".to_string(),
        target_rel: ".".to_string(),
        stack: StackKind::Custom,
        kind: CheckKind::Custom,
        program: "cmd.exe".to_string(),
        args: vec![s("/c"), s("echo line1 && echo line2")],
        cwd: dir.path().to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: 10,
        prepare: None,
        warn_only: false,
        skip_reason: None,
    };
    let blocked_spec = CheckSpec {
        id: "custom:blocked".to_string(),
        name: "Forbidden EXE build".to_string(),
        target_rel: ".".to_string(),
        stack: StackKind::Custom,
        kind: CheckKind::Custom,
        program: "ant".to_string(),
        args: vec![s("compile"), s("app.ts"), s("-o"), s("app.exe")],
        cwd: dir.path().to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: 10,
        prepare: None,
        warn_only: false,
        skip_reason: None,
    };

    let results = execute_checks(&[pass_spec.clone(), blocked_spec], RunOptions::default());
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].status, CheckStatus::Pass);
    assert!(results[0].output_tail.is_empty());
    assert_eq!(results[1].status, CheckStatus::Fail);
    assert_eq!(results[1].exit_code, Some(126));
    assert!(results[1].summary.contains("Rule 3"));

    let verbose = execute_single_check(
        &pass_spec,
        RunOptions {
            verbose: true,
            ..Default::default()
        },
    );
    assert_eq!(verbose.output_tail.len(), 2);

    assert_eq!(strip_ansi("\x1b[31mERR\x1b[0m\r"), "ERR");
    let many: Vec<String> = (0..50).map(|i| format!("line-{i}")).collect();
    let tail = compact_tail(&many, 5, 1024);
    assert_eq!(
        tail,
        vec!["line-45", "line-46", "line-47", "line-48", "line-49"]
    );
}

#[test]
fn log_compaction_rolls_ansi_dedups_folds_frames_and_compacts_failure_tails() {
    let mut log = String::new();
    log.push_str("\x1b[32mStarting build...\x1b[0m\n");
    for i in 0..25 {
        log.push_str(&format!(
            "2026-12-14T10:00:{i:02}Z INFO heartbeat 0x7ff{i:02x}\n"
        ));
    }
    log.push_str("\x1b[31merror[E0308]: mismatched types\x1b[0m\n");
    log.push_str("  --> src/main.rs:42:9\n");
    log.push_str("    at handler (C:/app/src/server.ts:19:5)\n");
    log.push_str("    at router (C:/app/node_modules/pkg/index.js:10:1)\n");
    log.push_str("    at next (C:/app/node_modules/pkg/next.js:22:3)\n");
    for i in 0..10 {
        log.push_str(&format!("ERROR connection failed addr=0xabc{i}\n"));
    }

    let report = roll_log(
        "build.log",
        &log,
        &RollOptions {
            budget: 15,
            context: 1,
            keep_external: false,
        },
    );

    assert!(report.output_lines <= 15);
    assert!(report.folded_frames >= 2);
    assert!(report.deduped_lines >= 9);
    assert!(report.error_count >= 11);
    assert!(report.lines.iter().all(|l| !l.contains('\x1b')));
    assert!(report.lines.iter().any(|l| l.contains("folded 2 external")));
    assert!(
        report
            .project_refs
            .iter()
            .any(|r| r.contains("src/main.rs:42:9"))
    );
    assert!(
        report
            .project_refs
            .iter()
            .any(|r| r.contains("server.ts:19:5"))
    );

    let raw_lines: Vec<String> = log.lines().map(|l| l.to_string()).collect();
    let tail = compact_failure_tail(&raw_lines, 12, 2048);
    assert!(tail.len() <= 12);
    assert!(tail.iter().any(|l| l.contains("folded 2 external")));
    assert!(tail.iter().any(|l| l.contains("[×10]")));

    let stats = summarize_stats(
        "test.log",
        "INFO ok\nERROR timeout 12ms\nERROR timeout 45ms\nERROR timeout 89ms\n",
    );
    assert_eq!(stats.input_lines, 4);
    assert_eq!(stats.error_count, 3);
    assert_eq!(stats.top_repeated.len(), 1);
    assert_eq!(stats.top_repeated[0].count, 3);
}

#[test]
fn cli_binary_init_detect_hygiene_run_and_legacy_config_work_end_to_end() {
    let exe = env!("CARGO_BIN_EXE_tesla");
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::write(root.join("README.md"), "# Clean Repo\n").unwrap();
    fs::write(root.join("AGENTS.md"), "# Agent Rules\n").unwrap();

    // Legacy .vibetest.toml fallback works
    fs::write(root.join(".vibetest.toml"), "timeout_secs = 42\n").unwrap();
    assert_eq!(TeslaConfig::load_or_default(root).unwrap().timeout_secs, 42);
    fs::remove_file(root.join(".vibetest.toml")).unwrap();

    // 1. init creates .tesla.toml and refuses duplicate without --force
    let init1 = Command::new(exe)
        .args(["init", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(init1.status.success());
    assert!(root.join(".tesla.toml").is_file());
    let init2 = Command::new(exe)
        .args(["init", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!init2.status.success());

    fs::write(
        root.join(".tesla.toml"),
        "timeout_secs = 15\n\n[[custom]]\nname = \"Quick Echo\"\nprogram = \"cmd.exe\"\nargs = [\"/c\", \"echo\", \"ALL_GOOD\"]\nmodes = [\"standard\"]\n",
    )
    .unwrap();

    let det = Command::new(exe)
        .args(["detect", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(det.status.success());
    let det_json: serde_json::Value = serde_json::from_slice(&det.stdout).unwrap();
    assert_eq!(det_json.as_array().unwrap().len(), 1);

    let hyg = Command::new(exe)
        .args(["hygiene", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(hyg.status.success());
    let hyg_json: serde_json::Value = serde_json::from_slice(&hyg.stdout).unwrap();
    assert_eq!(hyg_json["overall_ok"], true);

    let run = Command::new(exe)
        .args(["run", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(run.status.success());
    let run_stdout = String::from_utf8_lossy(&run.stdout);
    let run_json: serde_json::Value = serde_json::from_str(run_stdout.trim()).unwrap();
    assert_eq!(run_json["overall_ok"], true);
    assert_eq!(run_json["totals"]["passed"], 1);
    assert!(run_json["checks"][0].get("output_tail").is_none());
}
