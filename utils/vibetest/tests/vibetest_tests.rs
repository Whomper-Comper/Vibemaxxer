use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::thread;
use std::time::Duration;
use tempfile::TempDir;
use vibetest::config::{HygieneConfig, VibetestConfig};
use vibetest::discover::{DiscoverOptions, ToolAvailability, discover_workspace};
use vibetest::hygiene::run_hygiene;
use vibetest::model::{CheckKind, CheckSpec, CheckStatus, FindingSeverity, RunMode, StackKind};
use vibetest::runner::{
    RunOptions, compact_tail, execute_checks, execute_single_check, strip_ansi,
};
use vibetest::safety::{forbidden_exe_builder_reason, script_body_has_exe_builder};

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

    // Verification commands must be allowed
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
fn hygiene_detects_secrets_personal_paths_links_caps_and_library_manifest() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    // Valid README & AGENTS with one valid link and one broken link + fenced code block ignored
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

    // Forbidden secret file vs allowed example file
    fs::write(root.join(".env"), "TOKEN=abc\n").unwrap();
    fs::write(root.join(".env.example"), "TOKEN=placeholder\n").unwrap();

    // Synthetic secret values & personal path vs safe placeholder & vibetest:ignore
    let fake_pem = format!("{}PRIVATE KEY-----", "-----BEGIN ");
    let fake_aws = format!("{}IOSFODNN7EXAMPLE", "AKIA");
    let fake_gh = format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let fake_user_path = format!(r"C:\Users\{}\Projects", "RealPersonName");
    let safe_placeholder = r"C:\Users\YOUR_USER\Projects";
    let ignored_line = format!(r"C:\Users\{}\Tmp // vibetest:ignore", "IgnoredPerson");

    fs::write(
        root.join("sample.txt"),
        format!(
            "{fake_pem}\n{fake_aws}\n{fake_gh}\n{fake_user_path}\n{safe_placeholder}\n{ignored_line}\n"
        ),
    )
    .unwrap();

    // Oversized rules/AGENTS.md
    fs::create_dir_all(root.join("rules")).unwrap();
    fs::write(root.join("rules").join("AGENTS.md"), "a".repeat(25_000)).unwrap();

    // Invalid library.json registering Vibecode-QOL & traversal path
    fs::write(
        root.join("library.json"),
        r#"{"schema_version":1,"entries":[{"id":"tools/Vibecode-QOL","relative_path":"../escape"}]}"#,
    )
    .unwrap();

    let findings = run_hygiene(root, &HygieneConfig::default());

    assert!(
        findings
            .iter()
            .any(|f| f.rule == "hygiene/secret-file" && f.path == ".env"),
        "expected .env secret-file finding: {findings:?}"
    );
    assert!(
        !findings.iter().any(|f| f.path == ".env.example"),
        ".env.example must not trigger secret-file"
    );
    assert!(
        findings
            .iter()
            .filter(|f| f.rule == "hygiene/secret-value" && f.path == "sample.txt")
            .count()
            >= 3,
        "expected PEM, AWS, and GitHub token findings: {findings:?}"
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
    assert_eq!(links.len(), 1, "expected exactly 1 broken link: {links:?}");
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

    // 1. Rust crate with default features
    let rust_dir = root.join("crates").join("my-tool");
    fs::create_dir_all(&rust_dir).unwrap();
    fs::write(
        rust_dir.join("Cargo.toml"),
        "[package]\nname = \"my-tool\"\nversion = \"0.1.0\"\n\n[features]\ndefault = [\"extra\"]\nextra = []\n",
    )
    .unwrap();

    // 2. ANT project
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

    // 3. Node/pnpm project with a Rule 3 forbidden build in test script
    let node_dir = root.join("web");
    fs::create_dir_all(&node_dir).unwrap();
    fs::write(node_dir.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();
    fs::write(
        node_dir.join("package.json"),
        r#"{"name":"web","scripts":{"typecheck":"tsc --noEmit","test":"electron-builder"}}"#,
    )
    .unwrap();

    // 4. Python project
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

    // 5. Agent-Instructions bundle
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

    let cfg = VibetestConfig::default();
    let tools = mock_tools();

    // Full mode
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

    // Rust full checks include no-default-features + fmt
    assert!(
        full.checks
            .iter()
            .any(|c| c.id.ends_with(":no-default-features"))
    );
    assert!(full.checks.iter().any(|c| c.id.ends_with(":fmt")));

    // Node test script containing electron-builder must be skipped by Rule 3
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

    // Quick mode omits tests & fmt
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

    // Only + filter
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
        warn_only: false,
        skip_reason: None,
    };

    let results = execute_checks(&[pass_spec.clone(), blocked_spec], RunOptions::default());
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].status, CheckStatus::Pass);
    assert!(
        results[0].output_tail.is_empty(),
        "passing checks must omit output_tail by default to save tokens"
    );
    assert_eq!(results[1].status, CheckStatus::Fail);
    assert_eq!(results[1].exit_code, Some(126));
    assert!(results[1].summary.contains("Rule 3"));

    // Verbose retains output tail on pass
    let verbose = execute_single_check(
        &pass_spec,
        RunOptions {
            verbose: true,
            ..Default::default()
        },
    );
    assert_eq!(verbose.output_tail.len(), 2);

    // Strip ANSI & tail cap helpers
    assert_eq!(strip_ansi("\x1b[31mERR\x1b[0m\r"), "ERR");
    let many: Vec<String> = (0..50).map(|i| format!("line-{i}")).collect();
    let tail = compact_tail(&many, 5, 1024);
    assert_eq!(
        tail,
        vec!["line-45", "line-46", "line-47", "line-48", "line-49"]
    );
}

#[test]
fn cli_binary_init_detect_hygiene_and_run_json_work_end_to_end() {
    let exe = env!("CARGO_BIN_EXE_vibetest");
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::write(root.join("README.md"), "# Clean Repo\n").unwrap();
    fs::write(root.join("AGENTS.md"), "# Agent Rules\n").unwrap();

    // 1. init creates .vibetest.toml and refuses duplicate without --force
    let init1 = Command::new(exe)
        .args(["init", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(init1.status.success());
    assert!(root.join(".vibetest.toml").is_file());
    let init2 = Command::new(exe)
        .args(["init", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!init2.status.success());

    // Add a fast custom passing check to .vibetest.toml
    fs::write(
        root.join(".vibetest.toml"),
        "timeout_secs = 15\n\n[[custom]]\nname = \"Quick Echo\"\nprogram = \"cmd.exe\"\nargs = [\"/c\", \"echo\", \"ALL_GOOD\"]\nmodes = [\"standard\"]\n",
    )
    .unwrap();

    // 2. detect --json
    let det = Command::new(exe)
        .args(["detect", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(det.status.success());
    let det_json: serde_json::Value = serde_json::from_slice(&det.stdout).unwrap();
    assert_eq!(det_json.as_array().unwrap().len(), 1);

    // 3. hygiene --json (clean)
    let hyg = Command::new(exe)
        .args(["hygiene", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(hyg.status.success());
    let hyg_json: serde_json::Value = serde_json::from_slice(&hyg.stdout).unwrap();
    assert_eq!(hyg_json["overall_ok"], true);

    // 4. run --json (compact, passing check omits output_tail)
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
