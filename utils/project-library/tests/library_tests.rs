use project_library::model::{
    AppEntry, LaunchMode, LaunchProfile, LibraryManifest, RunStats, resolve_root_and_manifest,
    title_case,
};
use project_library::runner::{LogStream, ProcessManager, ProcessStatus, profile_summary};
use project_library::scanner::{SyncOptions, read_git_branch, sync_library};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn sample_entry(id: &str, group: &str, rel: &str) -> AppEntry {
    AppEntry {
        id: id.to_string(),
        name: "Demo".to_string(),
        group: group.to_string(),
        relative_path: rel.to_string(),
        description: "Test app".to_string(),
        runtime: "Rust".to_string(),
        tags: vec!["cli".to_string()],
        pinned: false,
        archived: false,
        missing: false,
        managed_by_sync: true,
        default_profile: 0,
        profiles: vec![LaunchProfile {
            name: "Run".to_string(),
            command: "cmd.exe".to_string(),
            args: vec!["/c".to_string(), "echo".to_string(), "hi".to_string()],
            cwd_subpath: None,
            url: None,
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        }],
        stats: RunStats::default(),
    }
}

#[test]
fn manifest_round_trip_and_validation() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let app_dir = root.join("tools").join("demo");
    fs::create_dir_all(&app_dir).unwrap();

    let mut manifest = LibraryManifest::default();
    manifest.settings.root_dir = root.to_string_lossy().to_string();
    let mut entry = sample_entry("tools/demo", "tools", r"tools\demo");
    entry.pinned = true;
    manifest.entries.push(entry);

    assert!(manifest.validate(root).is_empty());

    let manifest_path = root.join("library.json");
    manifest.save_atomic(&manifest_path).unwrap();
    let reloaded = LibraryManifest::load(&manifest_path).unwrap();
    assert_eq!(reloaded.entries.len(), 1);
    assert_eq!(reloaded.entries[0].id, "tools/demo");
}

#[test]
fn manifest_validation_catches_invalid_entries_and_ensure_group_orders_before_archive() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("tools").join("ok")).unwrap();

    let mut manifest = LibraryManifest {
        schema_version: 0,
        ..Default::default()
    };

    // Group insertion orders custom group before archive (order 99)
    manifest.ensure_group("ml_tools");
    assert_eq!(manifest.group_label("ml_tools"), "Ml Tools");
    assert_eq!(manifest.group_label("unknown-thing"), "Unknown Thing");
    assert_eq!(title_case("my_cool-app"), "My Cool App");
    let ml_order = manifest
        .groups
        .iter()
        .find(|g| g.id == "ml_tools")
        .unwrap()
        .order;
    let arch_order = manifest
        .groups
        .iter()
        .find(|g| g.id == "archive")
        .unwrap()
        .order;
    assert!(ml_order < arch_order);

    // Invalid entry 1: empty id, empty name, unknown group, traversal relative_path, empty profiles
    let mut bad1 = sample_entry("", "nope", r"..\escape");
    bad1.name = "  ".to_string();
    bad1.profiles.clear();
    manifest.entries.push(bad1);

    // Invalid entry 2: duplicate id, missing dir while missing=false, bad default_profile,
    // empty command for Console mode, unsafe cwd_subpath
    let mut bad2 = sample_entry("tools/dup", "tools", r"tools\does-not-exist");
    bad2.default_profile = 5;
    bad2.profiles[0].name = String::new();
    bad2.profiles[0].command = "  ".to_string();
    bad2.profiles[0].cwd_subpath = Some(r"..\outside".to_string());
    let dup_copy = sample_entry("tools/dup", "tools", r"tools\ok");
    manifest.entries.push(bad2);
    manifest.entries.push(dup_copy);

    let errs = manifest.validate(root);
    assert!(errs.iter().any(|e| e.contains("schema_version")));
    assert!(errs.iter().any(|e| e.contains("empty id")));
    assert!(errs.iter().any(|e| e.contains("empty name")));
    assert!(errs.iter().any(|e| e.contains("unknown group")));
    assert!(errs.iter().any(|e| e.contains("unsafe relative_path")));
    assert!(errs.iter().any(|e| e.contains("at least 1 profile")));
    assert!(errs.iter().any(|e| e.contains("Duplicate entry id")));
    assert!(errs.iter().any(|e| e.contains("does not exist")));
    assert!(errs.iter().any(|e| e.contains("out of bounds")));
    assert!(
        errs.iter()
            .any(|e| e.contains("requires a non-empty command"))
    );
    assert!(errs.iter().any(|e| e.contains("unsafe cwd_subpath")));

    // OpenFolder profile with empty command + missing=true entry should be valid
    let mut clean = LibraryManifest::default();
    let mut open_entry = sample_entry("tools/ghost", "tools", r"tools\ghost");
    open_entry.missing = true;
    open_entry.profiles = vec![LaunchProfile::default()];
    assert_eq!(
        open_entry.active_profile().unwrap().mode,
        LaunchMode::OpenFolder
    );
    assert_eq!(
        open_entry.resolve_cwd(root, &LaunchProfile::default()),
        root.join(r"tools\ghost")
    );
    clean.entries.push(open_entry);
    assert!(clean.validate(root).is_empty());

    // CLI root override takes precedence in resolve_root_and_manifest
    let (resolved_root, resolved_manifest) = resolve_root_and_manifest(Some(root));
    assert_eq!(resolved_root, root);
    assert_eq!(resolved_manifest, root.join("library.json"));
}

#[test]
fn scanner_discovers_preserves_custom_and_prunes() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    // Create sample projects
    let rust_proj = root.join("tools").join("my-rust-app");
    fs::create_dir_all(&rust_proj).unwrap();
    fs::write(
        rust_proj.join("Cargo.toml"),
        "[package]\nname = \"my-rust-app\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();

    let node_proj = root.join("web-apps").join("my-next-app");
    fs::create_dir_all(&node_proj).unwrap();
    fs::write(node_proj.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();
    fs::write(
        node_proj.join("package.json"),
        r#"{"name":"my-next-app","description":"Next app","scripts":{"dev":"next dev"}}"#,
    )
    .unwrap();

    let ignored_proj = root.join("tools").join("ignored-helper");
    fs::create_dir_all(&ignored_proj).unwrap();
    fs::write(ignored_proj.join(".libraryignore"), "").unwrap();

    let ignored_group = root.join("a-game").join("assets");
    fs::create_dir_all(&ignored_group).unwrap();
    fs::write(root.join("a-game").join(".libraryignore"), "").unwrap();

    let launcher_dir = root.join("launcher");
    fs::create_dir_all(&launcher_dir).unwrap();
    fs::write(
        launcher_dir.join("Cargo.toml"),
        "[package]\nname=\"launcher\"\n",
    )
    .unwrap();

    let mut manifest = LibraryManifest::default();
    manifest.settings.root_dir = root.to_string_lossy().to_string();

    let r1 = sync_library(&mut manifest, SyncOptions::default()).unwrap();
    assert_eq!(r1.added.len(), 2);
    assert!(manifest.entries.iter().any(|e| e.id == "tools/my-rust-app"));
    let next_entry = manifest
        .entries
        .iter()
        .find(|e| e.id == "web-apps/my-next-app")
        .unwrap();
    assert_eq!(next_entry.runtime, "Node / pnpm");
    assert_eq!(next_entry.profiles[0].command, "pnpm.cmd");
    assert_eq!(next_entry.profiles[0].args, vec!["dev"]);
    assert_eq!(
        next_entry.profiles[0].url.as_deref(),
        Some("http://localhost:3000")
    );
    assert!(
        !manifest
            .entries
            .iter()
            .any(|e| e.id.contains("ignored-helper"))
    );
    assert!(!manifest.entries.iter().any(|e| e.id.contains("launcher")));

    // Customize profile & pin, then re-sync to ensure custom metadata is preserved
    let rust_entry = manifest
        .entries
        .iter_mut()
        .find(|e| e.id == "tools/my-rust-app")
        .unwrap();
    rust_entry.pinned = true;
    rust_entry.profiles[0].name = "Custom Cargo Profile".to_string();

    let r2 = sync_library(&mut manifest, SyncOptions::default()).unwrap();
    assert!(r2.added.is_empty());
    let rust_after = manifest
        .entries
        .iter()
        .find(|e| e.id == "tools/my-rust-app")
        .unwrap();
    assert!(rust_after.pinned);
    assert_eq!(rust_after.profiles[0].name, "Custom Cargo Profile");

    // Delete node project -> marks missing, then --prune removes it
    fs::remove_dir_all(&node_proj).unwrap();
    let r3 = sync_library(&mut manifest, SyncOptions::default()).unwrap();
    assert_eq!(r3.marked_missing, vec!["web-apps/my-next-app".to_string()]);
    assert!(
        manifest
            .entries
            .iter()
            .find(|e| e.id == "web-apps/my-next-app")
            .unwrap()
            .missing
    );

    let r4 = sync_library(
        &mut manifest,
        SyncOptions {
            prune: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r4.pruned, vec!["web-apps/my-next-app".to_string()]);
    assert!(
        !manifest
            .entries
            .iter()
            .any(|e| e.id == "web-apps/my-next-app")
    );
}

#[test]
fn scanner_detects_ant_python_extension_gradle_ps1_archive_and_readme() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    // 1. ANT + Vite project with README summary
    let ant_proj = root.join("web-apps").join("ant-vite");
    fs::create_dir_all(&ant_proj).unwrap();
    fs::write(ant_proj.join("ant.lock"), "").unwrap();
    fs::write(
        ant_proj.join("package.json"),
        r#"{"name":"ant-vite","scripts":{"dev":"vite"}}"#,
    )
    .unwrap();
    fs::write(
        ant_proj.join("README.md"),
        "# Title\n\n![badge](x)\n\nA fast **ANT** Vite dashboard for local testing.\n",
    )
    .unwrap();

    // 2. Python project with local .venv
    let py_proj = root.join("ai").join("py-trainer");
    fs::create_dir_all(py_proj.join(".venv").join("Scripts")).unwrap();
    fs::write(
        py_proj.join(".venv").join("Scripts").join("python.exe"),
        b"",
    )
    .unwrap();
    fs::write(py_proj.join("app.py"), "print('hi')\n").unwrap();

    // 3. Browser extension
    let ext_proj = root.join("tools").join("my-ext");
    fs::create_dir_all(&ext_proj).unwrap();
    fs::write(
        ext_proj.join("manifest.json"),
        r#"{"name":"Cool Ext","description":"Helps with browsing"}"#,
    )
    .unwrap();

    // 4. Gradle project
    let java_proj = root.join("games").join("mc-mod");
    fs::create_dir_all(&java_proj).unwrap();
    fs::write(java_proj.join("gradlew.bat"), "@echo off\n").unwrap();

    // 5. PowerShell launch_gui.ps1 project
    let ps_proj = root.join("tools").join("gui-srv");
    fs::create_dir_all(&ps_proj).unwrap();
    fs::write(ps_proj.join("launch_gui.ps1"), "Write-Output ok\n").unwrap();

    // 6. Archive project with an EXE (must remain archived and use GuiWindow + OpenFolder)
    let arch_proj = root.join("archive").join("old-app");
    fs::create_dir_all(&arch_proj).unwrap();
    fs::write(arch_proj.join("legacy.exe"), b"").unwrap();

    let mut manifest = LibraryManifest::default();
    manifest.settings.root_dir = root.to_string_lossy().to_string();
    let report = sync_library(&mut manifest, SyncOptions::default()).unwrap();
    assert_eq!(report.added.len(), 6);

    let ant = manifest
        .entries
        .iter()
        .find(|e| e.id == "web-apps/ant-vite")
        .unwrap();
    assert_eq!(ant.runtime, "ANT");
    assert_eq!(ant.profiles[0].command, "ant");
    assert_eq!(
        ant.profiles[0].url.as_deref(),
        Some("http://localhost:5173")
    );
    assert!(ant.description.contains("ANT Vite dashboard"));

    let py = manifest
        .entries
        .iter()
        .find(|e| e.id == "ai/py-trainer")
        .unwrap();
    assert_eq!(py.runtime, "Python");
    assert_eq!(py.profiles[0].command, r".venv\Scripts\python.exe");
    assert_eq!(py.profiles[0].args, vec!["app.py"]);

    let ext = manifest
        .entries
        .iter()
        .find(|e| e.id == "tools/my-ext")
        .unwrap();
    assert_eq!(ext.runtime, "Browser Extension");
    assert_eq!(ext.name, "Cool Ext");
    assert_eq!(ext.description, "Helps with browsing");

    let java = manifest
        .entries
        .iter()
        .find(|e| e.id == "games/mc-mod")
        .unwrap();
    assert_eq!(java.runtime, "Gradle / Java");
    assert_eq!(java.profiles[0].command, "cmd.exe");

    let ps = manifest
        .entries
        .iter()
        .find(|e| e.id == "tools/gui-srv")
        .unwrap();
    assert_eq!(ps.profiles[0].url.as_deref(), Some("http://127.0.0.1:8765"));

    let arch = manifest
        .entries
        .iter()
        .find(|e| e.id == "archive/old-app")
        .unwrap();
    assert!(arch.archived);
    assert_eq!(arch.profiles.len(), 2);
    assert_eq!(arch.profiles[0].mode, LaunchMode::GuiWindow);
    assert_eq!(arch.profiles[1].mode, LaunchMode::OpenFolder);

    // Validate whole manifest passes
    assert!(manifest.validate(root).is_empty());
}

#[test]
fn read_git_branch_handles_branch_detached_and_worktree() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    // Non-git folder
    assert_eq!(read_git_branch(root), None);

    // Standard .git directory with branch ref
    let repo_a = root.join("repo-a");
    fs::create_dir_all(repo_a.join(".git")).unwrap();
    fs::write(
        repo_a.join(".git").join("HEAD"),
        "ref: refs/heads/feat/tests\n",
    )
    .unwrap();
    assert_eq!(read_git_branch(&repo_a).as_deref(), Some("feat/tests"));

    // Detached HEAD SHA
    let repo_b = root.join("repo-b");
    fs::create_dir_all(repo_b.join(".git")).unwrap();
    fs::write(
        repo_b.join(".git").join("HEAD"),
        "0123456789abcdef0123456789abcdef01234567\n",
    )
    .unwrap();
    assert_eq!(read_git_branch(&repo_b).as_deref(), Some("0123456"));

    // Git worktree with `.git` file pointing to relative gitdir
    let real_git = root.join("real-gitdir");
    let wt = root.join("worktree-c");
    fs::create_dir_all(&real_git).unwrap();
    fs::create_dir_all(&wt).unwrap();
    fs::write(real_git.join("HEAD"), "ref: refs/heads/wt-branch\n").unwrap();
    fs::write(wt.join(".git"), "gitdir: ../real-gitdir\n").unwrap();
    assert_eq!(read_git_branch(&wt).as_deref(), Some("wt-branch"));
}

#[test]
fn runner_handles_errors_logs_and_natural_exit() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let app_dir = root.join("tools").join("quick-echo");
    fs::create_dir_all(&app_dir).unwrap();

    let mut pm = ProcessManager::new();
    // Missing directory fails
    let missing_app = sample_entry("tools/missing", "tools", r"tools\missing");
    assert!(pm.launch(&missing_app, 0, root).is_err());

    // Empty profiles fails
    let mut no_prof = sample_entry("tools/quick-echo", "tools", r"tools\quick-echo");
    no_prof.profiles.clear();
    assert!(pm.launch(&no_prof, 0, root).is_err());

    // Missing cwd_subpath fails
    let mut bad_cwd = sample_entry("tools/quick-echo", "tools", r"tools\quick-echo");
    bad_cwd.profiles[0].cwd_subpath = Some("does-not-exist".to_string());
    assert!(pm.launch(&bad_cwd, 0, root).is_err());

    // Stopping a non-running app is a no-op
    assert!(pm.stop("tools/quick-echo").is_ok());
    assert_eq!(
        profile_summary(&LaunchProfile::default()),
        "Opens project folder in Windows Explorer"
    );

    // Launch quick stdout + stderr process and wait for natural exit
    let mut app = sample_entry("tools/quick-echo", "tools", r"tools\quick-echo");
    app.profiles[0].args = vec![
        "/c".to_string(),
        "echo OUT_LINE & echo ERR_LINE 1>&2".to_string(),
    ];
    pm.launch(&app, 0, root).unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && pm.is_running(&app.id) {
        pm.poll_all();
        thread::sleep(Duration::from_millis(40));
    }
    assert!(!pm.is_running(&app.id));
    assert!(matches!(
        pm.status(&app.id),
        ProcessStatus::Exited { code: Some(0), .. }
    ));

    // Give pipe reader threads a brief moment to flush
    thread::sleep(Duration::from_millis(80));
    let logs = pm.copy_logs(&app.id);
    assert!(
        logs.iter()
            .any(|l| l.stream == LogStream::Stdout && l.text.contains("OUT_LINE"))
    );
    assert!(
        logs.iter()
            .any(|l| l.stream == LogStream::Stderr && l.text.contains("ERR_LINE"))
    );
    assert!(logs.iter().any(|l| l.stream == LogStream::System));

    pm.clear_logs(&app.id);
    assert!(pm.copy_logs(&app.id).is_empty());
    pm.push_system_log(&app.id, "manual note");
    assert_eq!(pm.copy_logs(&app.id).len(), 1);
}

#[test]
fn runner_captures_output_and_kills_process_tree() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let app_dir = root.join("tools").join("runner-probe");
    fs::create_dir_all(&app_dir).unwrap();

    // Script spawns a child powershell sleep process and prints both parent & child PIDs.
    fs::write(
        app_dir.join("probe.ps1"),
        r#"$child = Start-Process -FilePath 'powershell.exe' -ArgumentList '-NoProfile','-Command','Start-Sleep -Seconds 30' -PassThru -WindowStyle Hidden
Write-Output "CHILD_PID=$($child.Id)"
Write-Output "READY"
[Console]::Out.Flush()
Start-Sleep -Seconds 30
"#,
    )
    .unwrap();

    let app = AppEntry {
        id: "tools/runner-probe".to_string(),
        name: "Runner Probe".to_string(),
        group: "tools".to_string(),
        relative_path: r"tools\runner-probe".to_string(),
        description: String::new(),
        runtime: "PowerShell".to_string(),
        tags: vec![],
        pinned: false,
        archived: false,
        missing: false,
        managed_by_sync: true,
        default_profile: 0,
        profiles: vec![LaunchProfile {
            name: "Run Probe".to_string(),
            command: "powershell.exe".to_string(),
            args: vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                "probe.ps1".to_string(),
            ],
            cwd_subpath: None,
            url: None,
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        }],
        stats: RunStats::default(),
    };

    let mut pm = ProcessManager::new();
    pm.launch(&app, 0, root).unwrap();
    assert!(pm.is_running(&app.id));

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut child_pid: Option<u32> = None;
    let mut saw_ready = false;
    while Instant::now() < deadline {
        pm.poll_all();
        for line in pm.copy_logs(&app.id) {
            if line.stream == LogStream::Stdout {
                if let Some(pid_str) = line.text.strip_prefix("CHILD_PID=") {
                    child_pid = pid_str.trim().parse().ok();
                }
                if line.text.trim() == "READY" {
                    saw_ready = true;
                }
            }
        }
        if child_pid.is_some() && saw_ready {
            break;
        }
        thread::sleep(Duration::from_millis(80));
    }

    let cpid = child_pid.expect("Expected CHILD_PID from probe script");
    assert!(saw_ready, "Expected READY line from probe script");

    pm.stop(&app.id).unwrap();
    assert!(!pm.is_running(&app.id));
    assert!(matches!(pm.status(&app.id), ProcessStatus::Exited { .. }));

    // Give Windows a brief moment to finalize process termination in Job Object, then verify child PID is dead.
    thread::sleep(Duration::from_millis(250));
    let alive = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {cpid}"), "/NH"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&alive.stdout);
    assert!(
        !stdout.contains(&cpid.to_string()),
        "Child PID {cpid} should have been terminated with job object; tasklist output: {stdout}"
    );
}

#[test]
fn project_sync_cli_end_to_end() {
    let exe = env!("CARGO_BIN_EXE_project-sync");
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    let proj = root.join("tools").join("cli-demo");
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        proj.join("Cargo.toml"),
        "[package]\nname = \"cli-demo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();

    // 1. dry-run must NOT write library.json
    let dry = Command::new(exe)
        .args(["--root", root.to_str().unwrap(), "sync", "--dry-run"])
        .output()
        .unwrap();
    assert!(dry.status.success());
    assert!(!root.join("library.json").exists());

    // 2. sync writes library.json
    let sync_out = Command::new(exe)
        .args(["--root", root.to_str().unwrap(), "sync"])
        .output()
        .unwrap();
    assert!(sync_out.status.success());
    assert!(root.join("library.json").is_file());

    // 3. validate succeeds
    let val = Command::new(exe)
        .args(["--root", root.to_str().unwrap(), "validate"])
        .output()
        .unwrap();
    assert!(val.status.success());
    assert!(String::from_utf8_lossy(&val.stdout).contains("OK:"));
    assert!(!String::from_utf8_lossy(&val.stdout).contains("Note:"));

    // Instructions that Claude Code would not load are a note, not an error
    let agents_md = root.join("tools").join("cli-demo").join("AGENTS.md");
    fs::write(&agents_md, "# Rules").unwrap();
    let val = Command::new(exe)
        .args(["--root", root.to_str().unwrap(), "validate"])
        .output()
        .unwrap();
    assert!(val.status.success());
    assert!(String::from_utf8_lossy(&val.stdout).contains("Note: 'tools/cli-demo'"));
    fs::write(agents_md.with_file_name("CLAUDE.md"), "@AGENTS.md").unwrap();
    assert!(
        LibraryManifest::load(&root.join("library.json"))
            .unwrap()
            .notes(root)
            .is_empty()
    );

    // 4. set-profile adds & makes default
    let setp = Command::new(exe)
        .args([
            "--root",
            root.to_str().unwrap(),
            "set-profile",
            "--id",
            "tools/cli-demo",
            "--name",
            "Dev Server",
            "--cmd",
            "ant",
            "--args",
            "dev",
            "--url",
            "http://localhost:4100",
            "--make-default",
        ])
        .output()
        .unwrap();
    assert!(setp.status.success());

    // 5. list --group tools --json reflects updated default profile
    let list = Command::new(exe)
        .args([
            "--root",
            root.to_str().unwrap(),
            "list",
            "--group",
            "tools",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(list.status.success());
    let entries: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    let arr = entries.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["default_profile"], 1);
    assert_eq!(arr[0]["profiles"][1]["name"], "Dev Server");
    assert_eq!(arr[0]["profiles"][1]["url"], "http://localhost:4100");

    // 6. validate fails on invalid manifest
    fs::write(
        root.join("library.json"),
        r#"{"schema_version":0,"entries":[{"id":"bad","name":"","group":"missing","relative_path":"../bad","profiles":[]}]}"#,
    )
    .unwrap();
    let bad_val = Command::new(exe)
        .args(["--root", root.to_str().unwrap(), "validate"])
        .output()
        .unwrap();
    assert!(!bad_val.status.success());
}
