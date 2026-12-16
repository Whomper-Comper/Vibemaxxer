use pharos::doctor::{check_mcp_config, check_venv};
use pharos::env_check::audit_env_files;
use pharos::sync_check::check_sync_status;
use pharos::tokens::run_token_audit;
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
    assert!(!serialized.contains(canary), "Pharos must NEVER emit secret values");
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

#[test]
fn token_audit_separates_lazy_mcp_stubs_from_cached_schemas_and_checks_caps() {
    let tmp = TempDir::new().unwrap();
    let ws = tmp.path().join("ws");
    let gem = tmp.path().join(".gemini");
    fs::create_dir_all(ws.join("docs")).unwrap();
    fs::create_dir_all(gem.join("config/skills/big-skill")).unwrap();
    fs::create_dir_all(gem.join("antigravity/mcp/demo-mcp")).unwrap();
    fs::create_dir_all(gem.join("antigravity/mcp/orphan-mcp")).unwrap();
    fs::create_dir_all(gem.join("antigravity/brain/conv-1/.tempmediaStorage")).unwrap();

    fs::write(gem.join("AGENTS.md"), "a".repeat(20_000)).unwrap();
    fs::write(ws.join("AGENTS.md"), "b".repeat(5_000)).unwrap();
    fs::write(ws.join("README.md"), "# Readme\n").unwrap();

    let long_desc = "x".repeat(300);
    fs::write(
        gem.join("config/skills/big-skill/SKILL.md"),
        format!("---\nname: big-skill\ndescription: {long_desc}\n---\n# Body\n"),
    )
    .unwrap();

    fs::write(
        gem.join("config/mcp_config.json"),
        r#"{"mcpServers":{"demo-mcp":{"command":"ant","env":{"API_KEY":"SUPER_SECRET_TOKEN"}}}}"#,
    )
    .unwrap();
    fs::write(
        gem.join("antigravity/mcp/demo-mcp/tool_a.json"),
        "{\"name\":\"tool_a\",\"schema\":\"".to_string() + &"z".repeat(4000) + "\"}",
    )
    .unwrap();
    fs::write(
        gem.join("antigravity/mcp/orphan-mcp/stale.json"),
        "{\"name\":\"stale\"}",
    )
    .unwrap();

    fs::write(gem.join("antigravity/brain/conv-1/plan.md"), "# Plan\n").unwrap();
    fs::write(gem.join("antigravity/brain/conv-1/transcript.jsonl"), "{}\n").unwrap();
    fs::write(
        gem.join("antigravity/brain/conv-1/.tempmediaStorage/img.png"),
        vec![7u8; 4096],
    )
    .unwrap();

    let report = run_token_audit(&ws, &gem, 5);
    let json = serde_json::to_string(&report).unwrap();
    assert!(
        !json.contains("SUPER_SECRET_TOKEN"),
        "Pharos must never serialize MCP env secrets"
    );

    assert_eq!(report.global_agents_md_bytes, 20_000);
    assert!(report.global_agents_md_warn);
    assert!(!report.global_agents_md_over_cap);
    assert_eq!(report.workspace_agents_md_bytes, 5_000);
    assert!(report.cached_mcp_schema_bytes >= 4000);
    // Per-turn fixed bytes should NOT count the 4000-byte lazy-loaded schema JSON verbatim
    assert!(report.per_turn_fixed_bytes < 26_000);
    assert_eq!(report.skills.len(), 1);
    assert_eq!(report.mcp_servers.len(), 2);
    assert!(
        report
            .mcp_servers
            .iter()
            .find(|m| m.server == "demo-mcp")
            .unwrap()
            .configured
    );
    assert!(
        !report
            .mcp_servers
            .iter()
            .find(|m| m.server == "orphan-mcp")
            .unwrap()
            .configured
    );
    assert!(
        report
            .recommendations
            .iter()
            .any(|r| r.contains("Workspace AGENTS.md"))
    );
    assert!(
        report
            .recommendations
            .iter()
            .any(|r| r.contains("orphan-mcp"))
    );
    assert_eq!(report.brain_disk.conversations, 1);
    assert_eq!(report.brain_disk.media_and_scratch_bytes, 4096);
}
