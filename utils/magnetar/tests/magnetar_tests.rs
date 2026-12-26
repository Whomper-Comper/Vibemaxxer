use magnetar::disk::audit::run_audit;
use magnetar::disk::clean::run_clean;
use magnetar::disk::model::{AuditOptions, CleanScope, CleanSelection};
use magnetar::library::{load_library_hints, match_project};
use magnetar::ports::procs::{is_protected_process, kill_pids};
use magnetar::ports::tcp::check_ports;
use std::fs;
use std::net::TcpListener;
use tempfile::TempDir;

#[test]
fn surgical_build_cleanup_preserves_release_exes_and_dry_run_is_safe() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path();

    fs::write(repo.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::create_dir_all(repo.join("target/debug")).unwrap();
    fs::create_dir_all(repo.join("target/release/deps")).unwrap();
    fs::write(repo.join("target/debug/junk.bin"), vec![1u8; 4096]).unwrap();
    fs::write(repo.join("target/release/deps/dep.rlib"), vec![2u8; 2048]).unwrap();
    fs::write(repo.join("target/release/demo.pdb"), vec![3u8; 1024]).unwrap();
    fs::write(repo.join("target/release/tool.exe"), b"MZ-KEEP-ME").unwrap();
    fs::write(repo.join("debug.log"), b"temp log").unwrap();

    let opts = AuditOptions {
        scope: CleanScope::Repo,
        repo_dir: repo.to_path_buf(),
        library_dir: None,
        gemini_root: None,
        active_conv: None,
    };

    let audit = run_audit(&opts).unwrap();
    assert!(audit.tier1_bytes >= 7168);
    assert!(
        audit
            .preserved_exes
            .iter()
            .any(|e| e.path.ends_with("target/release/tool.exe"))
    );

    let dry = run_clean(
        &opts,
        &CleanSelection {
            builds: true,
            logs: true,
            dry_run: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(dry.dry_run);
    assert!(repo.join("target/debug/junk.bin").exists());
    assert!(repo.join("debug.log").exists());

    let real = run_clean(
        &opts,
        &CleanSelection {
            builds: true,
            logs: true,
            dry_run: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(real.ok);
    assert!(real.preserved_exes_verified);
    assert!(!repo.join("target/debug").exists());
    assert!(!repo.join("target/release/deps").exists());
    assert!(!repo.join("target/release/demo.pdb").exists());
    assert!(!repo.join("debug.log").exists());
    assert_eq!(
        fs::read(repo.join("target/release/tool.exe")).unwrap(),
        b"MZ-KEEP-ME"
    );
}

#[test]
fn gemini_cleanup_protects_active_conv_plans_transcripts_and_config() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    let gemini = tmp.path().join(".gemini");
    fs::create_dir_all(&repo).unwrap();

    fs::create_dir_all(gemini.join("config")).unwrap();
    fs::write(gemini.join("AGENTS.md"), "# Keep").unwrap();
    fs::write(gemini.join("config/hooks.json"), "{}").unwrap();
    fs::create_dir_all(gemini.join("antigravity/brain/active-123/.tempmediaStorage")).unwrap();
    fs::write(
        gemini.join("antigravity/brain/active-123/.tempmediaStorage/img.png"),
        vec![1u8; 512],
    )
    .unwrap();

    fs::create_dir_all(gemini.join("antigravity/brain/old-999/scratch")).unwrap();
    fs::write(
        gemini.join("antigravity/brain/old-999/implementation_plan.md"),
        "# Plan",
    )
    .unwrap();
    fs::write(
        gemini.join("antigravity/brain/old-999/transcript.jsonl"),
        "{}\n",
    )
    .unwrap();
    fs::write(
        gemini.join("antigravity/brain/old-999/screenshot.png"),
        vec![9u8; 2048],
    )
    .unwrap();
    fs::write(
        gemini.join("antigravity/brain/old-999/scratch/tmp.txt"),
        vec![8u8; 1024],
    )
    .unwrap();

    let opts = AuditOptions {
        scope: CleanScope::Gemini,
        repo_dir: repo,
        library_dir: None,
        gemini_root: Some(gemini.clone()),
        active_conv: Some("active-123".to_string()),
    };

    let clean = run_clean(
        &opts,
        &CleanSelection {
            gemini_media: true,
            gemini_scratch: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(clean.ok);
    assert!(gemini.join("AGENTS.md").exists());
    assert!(gemini.join("config/hooks.json").exists());
    assert!(
        gemini
            .join("antigravity/brain/active-123/.tempmediaStorage/img.png")
            .exists()
    );
    assert!(
        gemini
            .join("antigravity/brain/old-999/implementation_plan.md")
            .exists()
    );
    assert!(
        gemini
            .join("antigravity/brain/old-999/transcript.jsonl")
            .exists()
    );
    assert!(
        !gemini
            .join("antigravity/brain/old-999/screenshot.png")
            .exists()
    );
    assert!(!gemini.join("antigravity/brain/old-999/scratch").exists());
}

#[test]
fn detects_live_ephemeral_tcp_listener_and_free_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy_port = listener.local_addr().unwrap().port();

    let report = check_ports(&[busy_port], &[]).unwrap();
    assert!(
        !report.all_free,
        "Bound port {busy_port} must be detected as busy"
    );
    assert_eq!(report.results.len(), 1);
    let entry = &report.results[0];
    assert!(!entry.free);
    assert!(
        entry.owners.iter().any(|o| o.pid == std::process::id()),
        "Owner PID should match current test process"
    );

    drop(listener);
    let after = check_ports(&[busy_port], &[]).unwrap();
    assert!(
        after.all_free,
        "Dropped port {busy_port} should now be free"
    );
}

#[test]
fn matches_library_json_canonical_entries_and_legacy_projects() {
    let tmp = TempDir::new().unwrap();

    // Canonical project-library `entries` schema
    let canonical_lib = tmp.path().join("library_canonical.json");
    fs::write(
        &canonical_lib,
        serde_json::json!({
            "settings": { "root_dir": "C:/Projects" },
            "entries": [
                {
                    "id": "web-apps/demo-web",
                    "name": "demo-web",
                    "relative_path": "web-apps/demo-web",
                    "profiles": [{ "open_url": "http://127.0.0.1:4173" }]
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let c_hints = load_library_hints(Some(&canonical_lib));
    assert_eq!(
        match_project(4173, None, &c_hints).as_deref(),
        Some("demo-web")
    );
    assert_eq!(
        match_project(
            9999,
            Some("C:/Projects/web-apps/demo-web/bin/app.exe"),
            &c_hints
        )
        .as_deref(),
        Some("demo-web")
    );

    // Legacy `projects` schema
    let legacy_lib = tmp.path().join("library_legacy.json");
    fs::write(
        &legacy_lib,
        serde_json::json!({
            "projects": [
                {
                    "name": "discord-bot",
                    "path": "C:/Projects/discord-bot",
                    "port": 3141
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let l_hints = load_library_hints(Some(&legacy_lib));
    assert_eq!(
        match_project(3141, None, &l_hints).as_deref(),
        Some("discord-bot")
    );
}

#[test]
fn refuses_protected_system_and_self_pids() {
    assert!(is_protected_process(0, "System Idle Process").is_some());
    assert!(is_protected_process(4, "System").is_some());
    assert!(is_protected_process(1234, "svchost.exe").is_some());
    assert!(is_protected_process(1234, "explorer.exe").is_some());
    assert!(is_protected_process(std::process::id(), "magnetar_tests.exe").is_some());

    let self_kill = kill_pids(&[std::process::id()], false, true).unwrap();
    assert!(
        !self_kill.ok,
        "Killing own PID must be rejected even in dry-run"
    );
    assert_eq!(self_kill.targets.len(), 1);
    assert!(!self_kill.targets[0].terminated);
}

#[test]
fn locks_command_names_the_program_and_sets_the_exit_code() {
    let tmp = TempDir::new().unwrap();
    let locks = |extra: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_magnetar"))
            .arg("locks")
            .arg(tmp.path())
            .args(extra)
            .output()
            .unwrap()
    };
    let free = locks(&[]);
    assert_eq!(free.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&free.stdout).contains("Nothing holds"));

    let held = fs::File::create(tmp.path().join("held.txt")).unwrap();
    let busy = locks(&["--json"]);
    drop(held);
    assert_eq!(busy.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&busy.stdout).unwrap();
    assert_eq!(report["holders"][0]["pid"], std::process::id());
}
