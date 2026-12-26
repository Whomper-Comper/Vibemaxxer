use pharos::agents::{AgentArg, AgentHomes};
use pharos::doctor::{check_mcp_config, check_venv};
use pharos::env_check::audit_env_files;
use pharos::sync_check::check_sync_status;
use pharos::tokens::{run_claude_token_audit, run_token_audit};
use std::fs;
use std::path::{Path, PathBuf};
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
    assert!(
        !serialized.contains(canary),
        "Pharos must NEVER emit secret values"
    );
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

fn put(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// A small repository plus a home folder holding everything sync.mjs would install from it.
fn synced_home() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let (repo, home) = (tmp.path().join("repo"), tmp.path().join("home"));
    let copies: [(&str, &[&str]); 10] = [
        (
            "Agent-Instructions/rules/AGENTS.md",
            &[".gemini/AGENTS.md", ".claude/vibemaxxer/AGENTS.md"],
        ),
        (
            "Agent-Instructions/hooks/hooks.json",
            &[".gemini/config/hooks.json"],
        ),
        (
            "Agent-Instructions/hooks/safety-guard.mjs",
            &[
                ".vibemaxxer/hooks/safety-guard.mjs",
                ".gemini/config/hooks/safety-guard.mjs",
            ],
        ),
        (
            "Agent-Instructions/hooks/long-work-ping.mjs",
            &[
                ".vibemaxxer/hooks/long-work-ping.mjs",
                ".gemini/config/hooks/long-work-ping.mjs",
            ],
        ),
        (
            "claude/hooks/claude-hook-adapter.mjs",
            &[".vibemaxxer/hooks/claude-hook-adapter.mjs"],
        ),
        (
            "Agent-Instructions/scripts/finish-push.mjs",
            &[
                ".vibemaxxer/scripts/finish-push.mjs",
                ".gemini/config/scripts/finish-push.mjs",
            ],
        ),
        (
            "Agent-Instructions/scripts/finish-push/util.mjs",
            &[
                ".vibemaxxer/scripts/finish-push/util.mjs",
                ".gemini/config/scripts/finish-push/util.mjs",
            ],
        ),
        (
            "Agent-Instructions/scripts/vibemaxxer.mjs",
            &[".vibemaxxer/scripts/vibemaxxer.mjs"],
        ),
        (
            "Agent-Instructions/skills/demo/SKILL.md",
            &[
                ".gemini/config/skills/demo/SKILL.md",
                ".claude/skills/demo/SKILL.md",
            ],
        ),
        (
            "actions/tidy.md",
            &[
                ".vibemaxxer/actions/tidy.md",
                ".gemini/config/actions/tidy.md",
            ],
        ),
    ];
    for (src, dests) in copies {
        put(&repo, src, src);
        for d in dests {
            put(&home, d, src);
        }
    }
    put(&repo, "claude/rules/CLAUDE-OVERLAY.md", "overlay");
    put(&home, ".claude/vibemaxxer/CLAUDE-OVERLAY.md", "overlay");
    put(
        &home,
        ".claude/CLAUDE.md",
        "# Mine\n<!-- vibemaxxer:start -->\n@C:/x/vibemaxxer/AGENTS.md\n@C:/x/vibemaxxer/CLAUDE-OVERLAY.md\n<!-- vibemaxxer:end -->\n",
    );
    let hook = serde_json::json!([{ "hooks": [{ "command": "ant C:/x/.vibemaxxer/hooks/claude-hook-adapter.mjs" }] }]);
    put(
        &home,
        ".claude/settings.json",
        &serde_json::json!({ "hooks": { "PreToolUse": hook, "UserPromptSubmit": hook, "Stop": hook } })
            .to_string(),
    );
    put(
        &home,
        ".claude/commands/vm-tidy.md",
        "Follow C:/x/.vibemaxxer/actions/tidy.md",
    );
    (tmp, repo.join("Agent-Instructions"), home)
}

#[test]
fn sync_status_covers_shared_files_and_each_agent() {
    let (_tmp, source, home) = synced_home();
    let homes = AgentHomes::under(&home);
    let check = |agent| check_sync_status(&source, &homes, &homes.select(agent)).unwrap();

    let clean = check(None);
    let names: Vec<&str> = clean.scopes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["shared", "antigravity", "claude"]);
    assert!(clean.in_sync, "{clean:?}");

    // Drift in one agent is reported there and nowhere else.
    put(&home, ".gemini/AGENTS.md", "stale");
    fs::remove_file(home.join(".vibemaxxer/scripts/finish-push.mjs")).unwrap();
    put(&home, ".vibemaxxer/scripts/finish-push/old.mjs", "leftover");
    put(&home, ".claude/skills/demo/old.md", "leftover");
    put(&home, ".claude/settings.json", "{}");
    let drift = check(Some(AgentArg::All));
    assert!(!drift.in_sync);
    assert_eq!(
        drift.scopes[0].missing_in_target,
        ["scripts/finish-push.mjs"]
    );
    assert_eq!(
        drift.scopes[0].extra_in_managed,
        ["scripts/finish-push/old.mjs"]
    );
    assert_eq!(drift.scopes[1].modified, ["AGENTS.md"]);
    assert_eq!(drift.scopes[2].modified, ["settings.json"]);
    assert_eq!(drift.scopes[2].extra_in_managed, ["skills/demo/old.md"]);

    let one = check(Some(AgentArg::Antigravity));
    assert_eq!(one.scopes.len(), 2);
}

#[test]
fn claude_token_audit_follows_imports_once_and_counts_descriptions() {
    let tmp = TempDir::new().unwrap();
    let (ws, claude) = (tmp.path().join("ws"), tmp.path().join(".claude"));
    let rules = claude.join("vibemaxxer/AGENTS.md");
    put(&claude, "vibemaxxer/AGENTS.md", &"r".repeat(1000));
    let import = format!("@{}\n", rules.display());
    put(&claude, "CLAUDE.md", &import);
    // Imports its rules, and itself, which must not loop.
    put(&ws, "CLAUDE.md", "@AGENTS.md\n@CLAUDE.md\n@missing.md\n");
    put(&ws, "AGENTS.md", &"w".repeat(500));
    put(
        &claude,
        "skills/demo/SKILL.md",
        "---\nname: demo\n---\nlong body",
    );
    put(
        &claude,
        "commands/vm-tidy.md",
        "---\ndescription: x\n---\nlong body",
    );

    let report = run_claude_token_audit(&ws, &claude, 3);
    assert_eq!((report.skills, report.commands), (1, 1));
    let labels: Vec<&str> = report
        .per_turn_breakdown
        .iter()
        .map(|i| i.label.as_str())
        .collect();
    assert_eq!(labels[..2], ["Global AGENTS.md", "Workspace AGENTS.md"]);
    assert_eq!(labels.len(), 6, "{labels:?}");
    assert!(report.per_turn_fixed_bytes < 1000 + 500 + import.len() as u64 + 150);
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

    let checks = check_mcp_config("antigravity", &mcp_cfg);
    let json = serde_json::to_string(&checks).unwrap();
    assert!(
        !json.contains("TOP_SECRET"),
        "MCP env secrets must never appear"
    );
    assert!(checks.iter().find(|c| c.server == "good").unwrap().ok);
    assert!(!checks.iter().find(|c| c.server == "broken").unwrap().ok);

    // Claude Code: user-level servers plus those of projects that still exist.
    let claude_json = tmp.path().join(".claude.json");
    let server = serde_json::json!({ "command": "ant", "args": [missing.to_string_lossy()], "env": { "TOKEN": "TOP_SECRET" } });
    fs::write(
        &claude_json,
        serde_json::json!({
            "mcpServers": { "user": server },
            "projects": {
                tmp.path().to_string_lossy(): { "mcpServers": { "project": server } },
                "C:/gone/project": { "mcpServers": { "stale": server } }
            }
        })
        .to_string(),
    )
    .unwrap();
    let checks = check_mcp_config("claude", &claude_json);
    let names: Vec<&str> = checks.iter().map(|c| c.server.as_str()).collect();
    assert_eq!(names, ["user", "project"]);
    assert!(checks.iter().all(|c| !c.ok && c.agent == "claude"));
    assert!(
        !serde_json::to_string(&checks)
            .unwrap()
            .contains("TOP_SECRET")
    );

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
    fs::write(
        gem.join("antigravity/brain/conv-1/transcript.jsonl"),
        "{}\n",
    )
    .unwrap();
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
