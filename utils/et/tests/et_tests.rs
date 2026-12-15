use et::doctor::{check_mcp_config, check_venv};
use et::env_check::audit_env_files;
use et::sync_check::check_sync_status;
use std::fs;
use tempfile::TempDir;

#[test]
fn env_diff_never_leaks_secret_values() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    let canary = "SUPER_SECRET_CANARY_VALUE_987654321";
    fs::write(
        root.join(".env.example"),
        "API_KEY=placeholder\nREQUIRED_MISSING=foo\nEMPTY_KEY=bar\n",
    )
    .unwrap();
    fs::write(
        root.join(".env"),
        format!("API_KEY={canary}\nEMPTY_KEY=\nEXTRA_KEY=extra_secret\nAPI_KEY=dup_secret\n"),
    )
    .unwrap();

    let report = audit_env_files(root).unwrap();
    let serialized = serde_json::to_string(&report).unwrap();
    assert!(!serialized.contains(canary), "ET must NEVER emit secret values");
    assert!(!serialized.contains("extra_secret"));
    assert!(!serialized.contains("dup_secret"));

    assert!(!report.ok);
    assert_eq!(report.pairs.len(), 1);
    let pair = &report.pairs[0];
    assert_eq!(pair.missing_in_env, vec!["REQUIRED_MISSING"]);
    assert_eq!(pair.extra_in_env, vec!["EXTRA_KEY"]);
    assert_eq!(pair.empty_keys, vec!["EMPTY_KEY"]);
    assert_eq!(pair.duplicate_keys, vec!["API_KEY"]);
}

#[test]
fn sync_status_detects_in_sync_modified_and_missing() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("Agent-Instructions");
    let dst = tmp.path().join(".gemini");

    fs::create_dir_all(src.join("rules")).unwrap();
    fs::create_dir_all(src.join("hooks")).unwrap();
    fs::create_dir_all(src.join("scripts")).unwrap();
    fs::create_dir_all(src.join("skills/demo")).unwrap();
    fs::create_dir_all(dst.join("config/hooks")).unwrap();
    fs::create_dir_all(dst.join("config/scripts")).unwrap();
    fs::create_dir_all(dst.join("config/skills/demo")).unwrap();

    let files = [
        ("rules/AGENTS.md", "AGENTS.md", "# Rules\n"),
        ("hooks/hooks.json", "config/hooks.json", "{}\n"),
        ("hooks/safety-guard.mjs", "config/hooks/safety-guard.mjs", "// guard\n"),
        ("hooks/long-work-ping.mjs", "config/hooks/long-work-ping.mjs", "// ping\n"),
        ("scripts/finish-push.mjs", "config/scripts/finish-push.mjs", "// push\n"),
        ("skills/demo/SKILL.md", "config/skills/demo/SKILL.md", "# Skill\n"),
    ];
    for (s, d, body) in files {
        fs::write(src.join(s), body).unwrap();
        fs::write(dst.join(d), body).unwrap();
    }

    let clean = check_sync_status(&src, &dst).unwrap();
    assert!(clean.in_sync);
    assert_eq!(clean.checked_files, 6);

    // Mutate one file & remove another
    fs::write(dst.join("AGENTS.md"), "# Stale Rules\n").unwrap();
    fs::remove_file(dst.join("config/scripts/finish-push.mjs")).unwrap();
    let drifted = check_sync_status(&src, &dst).unwrap();
    assert!(!drifted.in_sync);
    assert_eq!(drifted.modified, vec!["AGENTS.md"]);
    assert_eq!(drifted.missing_in_target, vec!["config/scripts/finish-push.mjs"]);
}

#[test]
fn doctor_checks_mcp_paths_and_broken_venv() {
    let tmp = TempDir::new().unwrap();
    let existing = tmp.path().join("ok.mjs");
    fs::write(&existing, "// ok").unwrap();
    let missing = tmp.path().join("missing.mjs");

    let mcp_cfg = tmp.path().join("mcp_config.json");
    fs::write(
        &mcp_cfg,
        serde_json::json!({
            "mcpServers": {
                "good": { "command": "ant", "args": [existing.to_string_lossy()], "env": { "TOKEN": "TOP_SECRET" } },
                "broken": { "command": "ant", "args": [missing.to_string_lossy()] }
            }
        })
        .to_string(),
    )
    .unwrap();

    let checks = check_mcp_config(&mcp_cfg);
    let json = serde_json::to_string(&checks).unwrap();
    assert!(!json.contains("TOP_SECRET"), "MCP env secrets must never appear");
    assert!(checks.iter().find(|c| c.server == "good").unwrap().ok);
    assert!(!checks.iter().find(|c| c.server == "broken").unwrap().ok);

    let broken_venv = tmp.path().join(".venv");
    fs::create_dir_all(&broken_venv).unwrap();
    let vc = check_venv(&broken_venv);
    assert!(!vc.ok);
}
