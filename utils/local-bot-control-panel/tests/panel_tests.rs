use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use local_bot_control_panel::config::{
    BotStore, BotTarget, LocalRuntime, ServerConfig, expand_windows_env_vars, is_valid_pm2_name,
    normalize_posix_dir, percent_encode_token, resolve_config_path, slugify_pm2,
    strip_windows_quotes,
};
use local_bot_control_panel::explorer::{
    EntryKind, MAX_EDITOR_READ_BYTES, MAX_EDITOR_WRITE_BYTES, delete_path, format_bytes, join_path,
    parent_path, parse_remote_list_records, read_file, validate_remote_path, write_file,
};
use local_bot_control_panel::local_ops::{
    LocalBotManager, LocalBotStatus, LogLevel, classify_line, detect_local_runtime,
    format_duration_secs, resolve_local_start_command, run_local_action, split_shell_args,
};
use local_bot_control_panel::remote_ops::{
    RemoteActionParams, auth_repo_url, build_ecosystem_cjs, build_remote_script,
    build_removal_script, build_scp_args, build_ssh_args, parse_status_output, sh_quote,
    wrap_bash_base64,
};
use local_bot_control_panel::win_job::{
    create_kill_on_close_job, host_memory_mb, process_memory_bytes,
};
use std::fs;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::tempdir;

#[test]
fn config_helpers_validation_backup_and_imports() {
    assert_eq!(strip_windows_quotes(r#" "C:\Bots\a" "#), r"C:\Bots\a");
    assert_eq!(strip_windows_quotes("'C:\\Bots\\b'"), r"C:\Bots\b");

    let expanded = expand_windows_env_vars("%USERPROFILE%\\Downloads");
    assert!(!expanded.to_string_lossy().contains("%USERPROFILE%"));

    // PM2 name validation
    assert!(is_valid_pm2_name("my_bot-1"));
    assert!(!is_valid_pm2_name(""));
    assert!(!is_valid_pm2_name("all"));
    assert!(!is_valid_pm2_name("12345"));
    assert!(!is_valid_pm2_name("-leading-dash"));
    assert!(!is_valid_pm2_name("bad name"));

    // POSIX dir normalization
    assert_eq!(
        normalize_posix_dir("/home/opc//bots/./alpha/").unwrap(),
        "/home/opc/bots/alpha"
    );
    assert!(normalize_posix_dir("/").is_err());
    assert!(normalize_posix_dir("relative/dir").is_err());
    assert!(normalize_posix_dir("/home/opc/../root").is_err());

    // Slugify edge cases
    assert_eq!(slugify_pm2("all"), "bot-all");
    assert_eq!(slugify_pm2("1234"), "bot-1234");
    assert_eq!(slugify_pm2("!!!"), "bot");
    assert!(slugify_pm2(&"a".repeat(80)).len() <= 48);

    // Token encoding & server masking
    assert_eq!(percent_encode_token("a+b/c@d"), "a%2Bb%2Fc%40d");
    let mut srv = ServerConfig {
        host: " 192.0.2.5 ".into(),
        port: " ".into(),
        user: " ".into(),
        key: r#""C:\Keys\vm.key""#.into(),
        token: "tok+1".into(),
    };
    srv.sanitize_paths();
    assert_eq!(srv.host, "192.0.2.5");
    assert_eq!(srv.port, "22");
    assert_eq!(srv.user, "opc");
    assert_eq!(srv.key, r"C:\Keys\vm.key");
    assert_eq!(srv.mask_values(), vec!["tok+1", "tok%2B1"]);

    // Duplicate local dirs (case-insensitive & trailing slash) must fail validation
    let mut store = BotStore::default();
    store
        .add_local(
            "Bot A",
            r"C:\Bots\Alpha\",
            "",
            LocalRuntime::Auto,
            "",
            "",
            "",
            "",
        )
        .unwrap();
    assert!(
        store
            .add_local(
                "Bot B",
                "c:/bots/alpha",
                "",
                LocalRuntime::Auto,
                "",
                "",
                "",
                ""
            )
            .is_err()
    );

    // save_atomic writes config and creates .pre-v3.bak on second save
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("bot-panel-config.json");
    store.save_atomic(&cfg_path).unwrap();
    assert!(cfg_path.is_file());
    store.save_atomic(&cfg_path).unwrap();
    assert!(
        dir.path()
            .join("bot-panel-config.json.pre-v3.bak")
            .is_file()
    );

    // resolve_config_path respects cli_config > library_root
    assert_eq!(resolve_config_path(Some(&cfg_path), None), cfg_path);
    assert_eq!(
        resolve_config_path(None, Some(dir.path())),
        dir.path().join("bot-panel-config.json")
    );

    // import_from_oracle_config merges idempotently without overwriting existing host
    let oracle_path = dir.path().join("oracle.json");
    fs::write(
        &oracle_path,
        r#"{"host":"192.0.2.99","user":"ubuntu","name":"Cloud Bot","dir":"/home/ubuntu/bots/cloud","app":"cloud-bot"}"#,
    )
    .unwrap();
    let added = store.import_from_oracle_config(&oracle_path).unwrap();
    assert_eq!(added, 1);
    assert_eq!(store.server.host, "192.0.2.99");
    assert_eq!(store.import_from_oracle_config(&oracle_path).unwrap(), 0);
}

#[test]
fn local_ops_runtime_detection_start_resolution_and_manager_lifecycle() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Runtime detection matrix
    let d_ant = root.join("ant_bot");
    fs::create_dir_all(&d_ant).unwrap();
    fs::write(d_ant.join("ant.lock"), "").unwrap();
    fs::write(
        d_ant.join("package.json"),
        r#"{"scripts":{"start":"ant index.ts"}}"#,
    )
    .unwrap();
    assert_eq!(detect_local_runtime(&d_ant), LocalRuntime::Ant);

    let d_pnpm = root.join("pnpm_bot");
    fs::create_dir_all(&d_pnpm).unwrap();
    fs::write(d_pnpm.join("pnpm-lock.yaml"), "").unwrap();
    assert_eq!(detect_local_runtime(&d_pnpm), LocalRuntime::NodePnpm);

    let d_npm = root.join("npm_bot");
    fs::create_dir_all(&d_npm).unwrap();
    fs::write(
        d_npm.join("package.json"),
        r#"{"scripts":{"dev":"node bot.js"}}"#,
    )
    .unwrap();
    assert_eq!(detect_local_runtime(&d_npm), LocalRuntime::NodeNpm);

    let d_rust = root.join("rust_bot");
    fs::create_dir_all(&d_rust).unwrap();
    fs::write(d_rust.join("Cargo.toml"), "[package]\nname=\"b\"\n").unwrap();
    assert_eq!(detect_local_runtime(&d_rust), LocalRuntime::RustCargo);

    let d_py = root.join("py_bot");
    fs::create_dir_all(d_py.join(".venv").join("Scripts")).unwrap();
    fs::write(d_py.join(".venv").join("Scripts").join("python.exe"), b"").unwrap();
    fs::write(d_py.join("bot.py"), "print('ok')\n").unwrap();
    assert_eq!(detect_local_runtime(&d_py), LocalRuntime::Python);

    let d_empty = root.join("empty_bot");
    fs::create_dir_all(&d_empty).unwrap();
    assert_eq!(detect_local_runtime(&d_empty), LocalRuntime::Custom);

    // resolve_local_start_command checks
    let mut store = BotStore::default();
    store
        .add_local(
            "AntBot",
            &d_ant.to_string_lossy(),
            "",
            LocalRuntime::Auto,
            "",
            "",
            "",
            "",
        )
        .unwrap();
    let (cmd, args) = resolve_local_start_command(&store.bots[0], &d_ant).unwrap();
    assert_eq!(cmd, "ant");
    assert_eq!(args, vec!["run", "start"]);

    store
        .add_local(
            "PyBot",
            &d_py.to_string_lossy(),
            "",
            LocalRuntime::Auto,
            "",
            "",
            "",
            "",
        )
        .unwrap();
    let (py_cmd, py_args) = resolve_local_start_command(&store.bots[1], &d_py).unwrap();
    assert!(py_cmd.ends_with(r".venv\Scripts\python.exe"));
    assert_eq!(py_args, vec!["bot.py"]);

    // Undetectable empty dir returns Err
    store
        .add_local(
            "Empty",
            &d_empty.to_string_lossy(),
            "",
            LocalRuntime::Auto,
            "",
            "",
            "",
            "",
        )
        .unwrap();
    assert!(resolve_local_start_command(&store.bots[2], &d_empty).is_err());

    // Local actions: missing .env, empty backup dir, empty custom cmd, unknown action, cancelled
    let bot = store.bots[2].clone();
    let mut out_lines = Vec::new();
    assert_eq!(
        run_local_action(
            &bot,
            "envshow",
            "",
            &[],
            Arc::new(AtomicBool::new(false)),
            |l, _| { out_lines.push(l) }
        ),
        1
    );
    assert_eq!(
        run_local_action(
            &bot,
            "backup",
            "",
            &[],
            Arc::new(AtomicBool::new(false)),
            |_, _| {}
        ),
        0
    );
    assert_eq!(
        run_local_action(
            &bot,
            "custom",
            "   ",
            &[],
            Arc::new(AtomicBool::new(false)),
            |_, _| {}
        ),
        1
    );
    assert_eq!(
        run_local_action(
            &bot,
            "no_such_action",
            "",
            &[],
            Arc::new(AtomicBool::new(false)),
            |_, _| {}
        ),
        1
    );
    assert_eq!(
        run_local_action(
            &bot,
            "custom",
            "Write-Output 'hi'",
            &[],
            Arc::new(AtomicBool::new(true)),
            |_, _| {}
        ),
        1
    );

    // Manager restart counter & natural exit polling
    let d_echo = root.join("echo_bot");
    fs::create_dir_all(&d_echo).unwrap();
    let id_echo = store
        .add_local(
            "Fast Exit",
            &d_echo.to_string_lossy(),
            "",
            LocalRuntime::Custom,
            "cmd.exe",
            "/c echo QUICK_OK",
            "",
            "",
        )
        .unwrap();
    let echo_bot = store.bots.iter().find(|b| b.id == id_echo).unwrap().clone();
    let mut mgr = LocalBotManager::new();
    mgr.start(&echo_bot, &[]).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && mgr.is_running(&id_echo) {
        mgr.poll_all();
        thread::sleep(Duration::from_millis(30));
    }
    assert!(matches!(
        mgr.status(&id_echo),
        LocalBotStatus::Exited { code: Some(0), .. }
    ));

    // Helpers
    assert_eq!(classify_line("FATAL crash", false), LogLevel::Error);
    assert_eq!(classify_line("⚠ low mem", false), LogLevel::Warn);
    assert_eq!(classify_line("✔ online", false), LogLevel::Success);
    assert_eq!(classify_line("plain", true), LogLevel::Warn);
    assert_eq!(
        split_shell_args(r#"-a "hello world" -b"#),
        vec!["-a", "hello world", "-b"]
    );
    assert_eq!(format_duration_secs(45), "45s");
    assert_eq!(format_duration_secs(125), "2m 5s");
    assert_eq!(format_duration_secs(7320), "2h 2m");
    assert_eq!(format_duration_secs(90_000), "1d 1h");
}

#[test]
fn remote_ops_scripts_quoting_args_and_status_edge_cases() {
    assert_eq!(sh_quote("it's ok"), "'it'\\''s ok'");
    assert!(wrap_bash_base64("echo hi").starts_with("bash -lc "));
    assert_eq!(
        auth_repo_url("https://github.com/org/repo.git", "tok+1"),
        "https://tok%2B1@github.com/org/repo.git"
    );
    assert_eq!(
        auth_repo_url("git@github.com:org/repo.git", "tok+1"),
        "git@github.com:org/repo.git"
    );

    let mut store = BotStore::default();
    store.server.host = "192.0.2.10".into();
    store.server.port = "2222".into();
    store.server.user = "ubuntu".into();
    store.server.key = r"C:\Keys\id_ed25519".into();
    store
        .add_remote(
            "Arena Bot",
            "https://github.com/org/arena.git",
            "dist/bot.js",
        )
        .unwrap();
    let bot = &store.bots[0];

    let eco = build_ecosystem_cjs(bot);
    assert!(eco.contains("\"dist/bot.js\""));
    assert!(eco.contains("\"arena-bot\""));

    let ssh = build_ssh_args(&store.server, "echo ok");
    assert!(ssh.windows(2).any(|w| w == ["-i", r"C:\Keys\id_ed25519"]));
    assert!(ssh.windows(2).any(|w| w == ["-p", "2222"]));
    assert!(ssh.iter().any(|a| a == "ubuntu@192.0.2.10"));

    let scp = build_scp_args(&store.server, "local.env", "/home/ubuntu/.env");
    assert!(scp.windows(2).any(|w| w == ["-P", "2222"]));
    assert!(
        scp.iter()
            .any(|a| a == "ubuntu@192.0.2.10:/home/ubuntu/.env")
    );

    // Solo, logs with filter+err, unknown action -> None
    let params = RemoteActionParams {
        log_lines: 50,
        log_filter: "error".into(),
        log_errors_only: true,
        custom_cmd: "uptime".into(),
        other_apps: vec!["other-bot".into()],
    };
    let solo = build_remote_script(&store.server, bot, "solo", &params).unwrap();
    assert!(solo.contains("pm2 stop 'other-bot'"));
    let logs = build_remote_script(&store.server, bot, "logs", &params).unwrap();
    assert!(logs.contains("--lines 50 --err"));
    assert!(logs.contains("grep -i --line-buffered -e 'error'"));
    assert!(build_remote_script(&store.server, bot, "does_not_exist", &params).is_none());

    // Removal script without deleting files + invalid bot ID guard
    let keep_files = build_removal_script(bot, &[], false).unwrap();
    assert!(keep_files.contains("Kept bot files"));
    assert!(!keep_files.contains("rm -rf -- \"$TARGET\""));

    let mut bad_bot = bot.clone();
    bad_bot.id = "../bad".into();
    assert!(build_removal_script(&bad_bot, &[], true).is_err());

    // parse_status_output edge cases
    let err_no_up = parse_status_output(255, "Permission denied (publickey)");
    assert!(
        err_no_up
            .error
            .as_deref()
            .unwrap()
            .contains("Permission denied")
    );
    let err_nonzero = parse_status_output(1, "@@UP up 1 hour\n");
    assert!(err_nonzero.error.is_some());
    let bad_pm2 = parse_status_output(0, "@@UP up 1 hour\n@@PM2 not-json\n");
    assert!(bad_pm2.error.is_none());
    assert!(bad_pm2.apps.is_empty());
}

#[test]
fn explorer_validation_limits_and_path_helpers() {
    // Remote path validation
    assert_eq!(validate_remote_path("", true).unwrap(), "");
    assert!(validate_remote_path("", false).is_err());
    assert_eq!(validate_remote_path("~", false).unwrap(), "~");
    assert_eq!(validate_remote_path("~/bots/", false).unwrap(), "~/bots");
    assert!(validate_remote_path("~/../etc", false).is_err());
    assert_eq!(validate_remote_path("/a/b/../c/", false).unwrap(), "/a/c");
    assert!(validate_remote_path("/bad\npath", false).is_err());

    // Cross-target path helpers
    assert_eq!(
        join_path(BotTarget::RemoteOracle, "/home/opc/", "bots"),
        "/home/opc/bots"
    );
    assert_eq!(join_path(BotTarget::RemoteOracle, "/", "etc"), "/etc");
    assert_eq!(
        parent_path(BotTarget::RemoteOracle, "/home/opc/bots"),
        "/home/opc"
    );
    assert_eq!(parent_path(BotTarget::RemoteOracle, "/home"), "/");
    assert_eq!(format_bytes(500), "500 B");
    assert_eq!(format_bytes(2048), "2.0 KB");
    assert_eq!(format_bytes(15 * 1024), "15 KB");

    // Local size limits & safety guards
    let dir = tempdir().unwrap();
    let mut store = BotStore::default();
    store
        .add_local(
            "Exp",
            &dir.path().to_string_lossy(),
            "",
            LocalRuntime::Auto,
            "",
            "",
            "",
            "",
        )
        .unwrap();
    let bot = &store.bots[0];
    let srv = &store.server;

    let huge = dir.path().join("huge.txt");
    fs::write(&huge, vec![b'a'; (MAX_EDITOR_READ_BYTES + 16) as usize]).unwrap();
    assert!(read_file(srv, bot, &huge.to_string_lossy()).is_err());

    let too_big_write = "x".repeat(MAX_EDITOR_WRITE_BYTES + 1);
    let target = dir.path().join("big_write.txt");
    assert!(write_file(srv, bot, &target.to_string_lossy(), &too_big_write).is_err());

    // Cannot delete filesystem root
    #[cfg(windows)]
    assert!(delete_path(srv, bot, r"C:\").is_err());

    // Remote record parsing: symlink, broken link, ignores '.' and '..'
    let sample = "l\tf\t10\t1700000000\t777\tlink_ok\t/target\0\
                  l\t?\t0\t1700000000\t777\tlink_broken\t/missing\0\
                  d\td\t4096\t1700000000\t755\t.\t\0";
    let entries = parse_remote_list_records(&B64.encode(sample.as_bytes())).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_symlink && entries[0].kind == EntryKind::File);
    assert_eq!(entries[0].link_target, "/target");
    assert!(entries[1].is_symlink && entries[1].kind == EntryKind::BrokenLink);
}

#[test]
fn win_job_and_headless_cli_oracle_import_work() {
    let _job = create_kill_on_close_job().unwrap();
    #[cfg(windows)]
    {
        let (used, total) = host_memory_mb().expect("host_memory_mb should succeed on Windows");
        assert!(total > 0 && used <= total);
        let mem = process_memory_bytes(std::process::id()).expect("current PID memory readable");
        assert!(mem > 0);
    }

    let exe = env!("CARGO_BIN_EXE_local-bot-panel");
    let dir = tempdir().unwrap();
    let oracle_cfg = dir.path().join("legacy_oracle.json");
    let out_cfg = dir.path().join("migrated.json");
    fs::write(
        &oracle_cfg,
        r#"{"host":"192.0.2.50","user":"opc","name":"Headless Bot","dir":"/home/opc/bots/headless","app":"headless-bot"}"#,
    )
    .unwrap();

    let status = Command::new(exe)
        .args([
            "--config",
            out_cfg.to_str().unwrap(),
            "--import-oracle",
            oracle_cfg.to_str().unwrap(),
            "--headless",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let loaded = BotStore::load_or_init(&out_cfg).unwrap();
    assert_eq!(loaded.version, 3);
    assert_eq!(loaded.server.host, "192.0.2.50");
    assert_eq!(loaded.bots.len(), 1);
    assert_eq!(loaded.bots[0].app, "headless-bot");
    assert_eq!(loaded.bots[0].target, BotTarget::RemoteOracle);
}
