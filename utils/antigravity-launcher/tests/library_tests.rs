use antigravity_library::model::{
    AppEntry, LaunchMode, LaunchProfile, LibraryManifest, RunStats,
};
use antigravity_library::runner::{LogStream, ProcessManager, ProcessStatus};
use antigravity_library::scanner::{SyncOptions, sync_library};
use std::collections::BTreeMap;
use std::fs;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[test]
fn manifest_round_trip_and_validation() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let app_dir = root.join("tools").join("demo");
    fs::create_dir_all(&app_dir).unwrap();

    let mut manifest = LibraryManifest::default();
    manifest.settings.root_dir = root.to_string_lossy().to_string();
    manifest.entries.push(AppEntry {
        id: "tools/demo".to_string(),
        name: "Demo".to_string(),
        group: "tools".to_string(),
        relative_path: r"tools\demo".to_string(),
        description: "Test app".to_string(),
        runtime: "Rust".to_string(),
        tags: vec!["cli".to_string()],
        pinned: true,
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
    });

    assert!(manifest.validate(root).is_empty());

    let manifest_path = root.join("library.json");
    manifest.save_atomic(&manifest_path).unwrap();
    let reloaded = LibraryManifest::load(&manifest_path).unwrap();
    assert_eq!(reloaded.entries.len(), 1);
    assert_eq!(reloaded.entries[0].id, "tools/demo");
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

    let launcher_dir = root.join("launcher");
    fs::create_dir_all(&launcher_dir).unwrap();
    fs::write(launcher_dir.join("Cargo.toml"), "[package]\nname=\"launcher\"\n").unwrap();

    let mut manifest = LibraryManifest::default();
    manifest.settings.root_dir = root.to_string_lossy().to_string();

    let r1 = sync_library(&mut manifest, SyncOptions::default()).unwrap();
    assert_eq!(r1.added.len(), 2);
    assert!(manifest.entries.iter().any(|e| e.id == "tools/my-rust-app"));
    assert!(manifest.entries.iter().any(|e| e.id == "web-apps/my-next-app"));
    assert!(!manifest.entries.iter().any(|e| e.id.contains("ignored-helper")));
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
    assert!(!manifest.entries.iter().any(|e| e.id == "web-apps/my-next-app"));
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
    let alive = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {cpid}"), "/NH"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&alive.stdout);
    assert!(
        !stdout.contains(&cpid.to_string()),
        "Child PID {cpid} should have been terminated with job object; tasklist output: {stdout}"
    );
}
