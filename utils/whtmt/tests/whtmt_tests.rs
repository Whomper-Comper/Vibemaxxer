use std::fs;
use tempfile::TempDir;
use whtmt::audit::run_whtmt_audit;

#[test]
fn measures_rules_skill_frontmatter_mcp_schemas_and_brain_without_secret_leaks() {
    let tmp = TempDir::new().unwrap();
    let ws = tmp.path().join("ws");
    let gem = tmp.path().join(".gemini");
    fs::create_dir_all(ws.join("docs")).unwrap();
    fs::create_dir_all(gem.join("config/skills/big-skill")).unwrap();
    fs::create_dir_all(gem.join("antigravity/mcp/demo-mcp")).unwrap();
    fs::create_dir_all(gem.join("antigravity/brain/conv-1/.tempmediaStorage")).unwrap();

    fs::write(gem.join("AGENTS.md"), "a".repeat(20_000)).unwrap();
    fs::write(ws.join("AGENTS.md"), "# Workspace\n").unwrap();
    fs::write(ws.join("README.md"), "# Readme\n").unwrap();

    let long_desc = "x".repeat(420);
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
        "{\"name\":\"tool_a\"}",
    )
    .unwrap();

    fs::write(gem.join("antigravity/brain/conv-1/plan.md"), "# Plan\n").unwrap();
    fs::write(gem.join("antigravity/brain/conv-1/transcript.jsonl"), "{}\n").unwrap();
    fs::write(
        gem.join("antigravity/brain/conv-1/.tempmediaStorage/img.png"),
        vec![7u8; 4096],
    )
    .unwrap();

    let report = run_whtmt_audit(&ws, &gem, 5);
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("SUPER_SECRET_TOKEN"), "WHTMT? must never serialize MCP env secrets");

    assert_eq!(report.global_agents_md_bytes, 20_000);
    assert!(report.global_agents_md_warn);
    assert!(!report.global_agents_md_over_cap);
    assert_eq!(report.skills.len(), 1);
    assert!(report.skills[0].frontmatter_bytes > 380);
    assert_eq!(report.mcp_servers.len(), 1);
    assert_eq!(report.mcp_servers[0].schema_files, 1);
    assert_eq!(report.brain_disk.conversations, 1);
    assert_eq!(report.brain_disk.media_and_scratch_bytes, 4096);
    assert!(!report.recommendations.is_empty());
}
