use pwp::library::{load_library_hints, match_project};
use pwp::ports::check_ports;
use pwp::procs::{is_protected_process, kill_pids};
use std::fs;
use std::net::TcpListener;
use tempfile::TempDir;

#[test]
fn detects_live_ephemeral_tcp_listener_and_free_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy_port = listener.local_addr().unwrap().port();

    let report = check_ports(&[busy_port], &[]).unwrap();
    assert!(!report.all_free, "Bound port {busy_port} must be detected as busy");
    assert_eq!(report.results.len(), 1);
    let entry = &report.results[0];
    assert!(!entry.free);
    assert!(
        entry.owners.iter().any(|o| o.pid == std::process::id()),
        "Owner PID should match current test process"
    );

    drop(listener);
    let after = check_ports(&[busy_port], &[]).unwrap();
    assert!(after.all_free, "Dropped port {busy_port} should now be free");
}

#[test]
fn matches_library_json_by_port_and_path() {
    let tmp = TempDir::new().unwrap();
    let lib_file = tmp.path().join("library.json");
    fs::write(
        &lib_file,
        serde_json::json!({
            "projects": [
                {
                    "name": "demo-web",
                    "path": "C:/Projects/demo-web",
                    "url": "http://127.0.0.1:4173"
                },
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

    let hints = load_library_hints(Some(&lib_file));
    assert_eq!(match_project(4173, None, &hints).as_deref(), Some("demo-web"));
    assert_eq!(match_project(3141, None, &hints).as_deref(), Some("discord-bot"));
    assert_eq!(
        match_project(9999, Some("C:/Projects/demo-web/bin/app.exe"), &hints).as_deref(),
        Some("demo-web")
    );
}

#[test]
fn refuses_protected_system_and_self_pids() {
    assert!(is_protected_process(0, "System Idle Process").is_some());
    assert!(is_protected_process(4, "System").is_some());
    assert!(is_protected_process(1234, "svchost.exe").is_some());
    assert!(is_protected_process(1234, "explorer.exe").is_some());
    assert!(is_protected_process(std::process::id(), "pwp_tests.exe").is_some());

    let self_kill = kill_pids(&[std::process::id()], false, true).unwrap();
    assert!(!self_kill.ok, "Killing own PID must be rejected even in dry-run");
    assert_eq!(self_kill.targets.len(), 1);
    assert!(!self_kill.targets[0].terminated);
}
