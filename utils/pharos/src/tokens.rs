use crate::common::{
    AGENTS_MD_MAX_BYTES, AGENTS_MD_WARN_BYTES, SKILL_HEADER_WARN_BYTES,
    WORKSPACE_AGENTS_WARN_BYTES, est_tokens, is_reparse_or_symlink, norm_slashes, strip_verbatim,
};
use crate::model::{
    BrainDiskSummary, ClaudeTokenReport, McpServerAudit, SkillAudit, TokenAuditReport, TokenItem,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn run_token_audit(workspace: &Path, gemini_root: &Path, top_n: usize) -> TokenAuditReport {
    let abs_ws =
        strip_verbatim(fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf()));
    let abs_gem =
        strip_verbatim(fs::canonicalize(gemini_root).unwrap_or_else(|_| gemini_root.to_path_buf()));

    let mut per_turn_items: Vec<TokenItem> = Vec::new();
    let mut on_demand_bytes = 0u64;

    // 1. Global ~/.gemini/AGENTS.md (always injected every turn)
    let global_agents = abs_gem.join("AGENTS.md");
    let global_agents_md_bytes = file_len(&global_agents);
    if global_agents_md_bytes > 0 {
        per_turn_items.push(TokenItem {
            category: "global_rules".to_string(),
            label: "Global AGENTS.md".to_string(),
            path: norm_slashes(&global_agents),
            bytes: global_agents_md_bytes,
            est_tokens: est_tokens(global_agents_md_bytes),
        });
    }

    // 2. Workspace instruction files (always injected in this workspace)
    let mut seen_ws_files = BTreeSet::new();
    let mut workspace_agents_md_bytes = 0u64;
    for fname in ["AGENTS.md", "AGENTS.override.md", "AGENT.md", "agent.MD"] {
        let p = abs_ws.join(fname);
        if p.is_file() && seen_ws_files.insert(fname.to_ascii_lowercase()) {
            let b = file_len(&p);
            workspace_agents_md_bytes += b;
            per_turn_items.push(TokenItem {
                category: "workspace_rules".to_string(),
                label: format!("Workspace {fname}"),
                path: norm_slashes(&p),
                bytes: b,
                est_tokens: est_tokens(b),
            });
        }
    }
    for extra_rules in [
        abs_ws.join(".gemini").join("rules"),
        abs_ws.join(".agent").join("rules"),
    ] {
        if extra_rules.is_dir()
            && let Ok(rd) = fs::read_dir(&extra_rules)
        {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md") {
                    let b = file_len(&p);
                    workspace_agents_md_bytes += b;
                    per_turn_items.push(TokenItem {
                        category: "workspace_rules".to_string(),
                        label: format!(
                            "Workspace rule {}",
                            p.file_name().and_then(|n| n.to_str()).unwrap_or("")
                        ),
                        path: norm_slashes(&p),
                        bytes: b,
                        est_tokens: est_tokens(b),
                    });
                }
            }
        }
    }

    // 3. Skills idle frontmatter (injected every turn)
    let mut skills = Vec::new();
    collect_skills(&abs_gem.join("config").join("skills"), "user", &mut skills);
    let plugins_dir = abs_gem.join("config").join("plugins");
    if plugins_dir.is_dir()
        && let Ok(rd) = fs::read_dir(&plugins_dir)
    {
        for ent in rd.flatten() {
            let plug_skills = ent.path().join("skills");
            if plug_skills.is_dir() {
                let src = format!("plugin:{}", ent.file_name().to_string_lossy());
                collect_skills(&plug_skills, &src, &mut skills);
            }
        }
    }
    skills.sort_by(|a, b| {
        b.frontmatter_bytes
            .cmp(&a.frontmatter_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });

    for s in &skills {
        per_turn_items.push(TokenItem {
            category: "skill_idle".to_string(),
            label: format!("Skill '{}' idle header ({})", s.name, s.source),
            path: format!("skills/{}/SKILL.md", s.name),
            bytes: s.frontmatter_bytes,
            est_tokens: s.frontmatter_tokens,
        });
    }

    // 4. MCP servers: distinguish lightweight lazy tool-name stubs (per-turn) from on-disk cached schemas (on-demand)
    let mcp_servers = audit_mcp_servers(&abs_gem);
    let mut cached_mcp_schema_bytes = 0u64;
    for m in &mcp_servers {
        cached_mcp_schema_bytes += m.schema_bytes;
        if m.configured && m.lazy_stub_bytes > 0 {
            per_turn_items.push(TokenItem {
                category: "mcp_lazy_stub".to_string(),
                label: format!(
                    "MCP '{}' lazy tool index ({} tools)",
                    m.server, m.schema_files
                ),
                path: norm_slashes(&abs_gem.join("antigravity").join("mcp").join(&m.server)),
                bytes: m.lazy_stub_bytes,
                est_tokens: m.lazy_stub_tokens,
            });
        }
    }

    // 5. On-demand workspace docs
    for fname in ["README.md", "HANDOFF.md"] {
        let p = abs_ws.join(fname);
        if p.is_file() {
            on_demand_bytes += file_len(&p);
        }
    }
    let docs_dir = abs_ws.join("docs");
    if docs_dir.is_dir()
        && let Ok(rd) = fs::read_dir(&docs_dir)
    {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md") {
                on_demand_bytes += file_len(&p);
            }
        }
    }

    // 6. Brain disk breakdown
    let brain_disk = audit_brain_disk(&abs_gem.join("antigravity").join("brain"));

    per_turn_items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.label.cmp(&b.label)));
    let per_turn_fixed_bytes: u64 = per_turn_items.iter().map(|i| i.bytes).sum();
    let per_turn_fixed_tokens = est_tokens(per_turn_fixed_bytes);
    let top_hogs = per_turn_items.iter().take(top_n.max(1)).cloned().collect();

    let mut recommendations = Vec::new();
    if global_agents_md_bytes >= AGENTS_MD_MAX_BYTES {
        recommendations.push(format!(
            "Global AGENTS.md is {global_agents_md_bytes} B (>= {AGENTS_MD_MAX_BYTES} B cap); trim into skills/docs immediately."
        ));
    } else if global_agents_md_bytes >= AGENTS_MD_WARN_BYTES {
        recommendations.push(format!(
            "Global AGENTS.md is {global_agents_md_bytes} B (approaching {AGENTS_MD_MAX_BYTES} B cap); move details into skills/."
        ));
    }
    if workspace_agents_md_bytes > WORKSPACE_AGENTS_WARN_BYTES {
        recommendations.push(format!(
            "Workspace AGENTS.md is {workspace_agents_md_bytes} B (> {WORKSPACE_AGENTS_WARN_BYTES} B target); move verbose catalogs to docs/."
        ));
    }
    let bloated_skills: Vec<&SkillAudit> = skills
        .iter()
        .filter(|s| s.frontmatter_bytes > SKILL_HEADER_WARN_BYTES)
        .collect();
    if !bloated_skills.is_empty() {
        let names: Vec<String> = bloated_skills
            .iter()
            .take(5)
            .map(|s| s.name.clone())
            .collect();
        recommendations.push(format!(
            "{} skill(s) have >{SKILL_HEADER_WARN_BYTES}-byte idle descriptions ({}); tightening descriptions cuts per-turn overhead.",
            bloated_skills.len(),
            names.join(", ")
        ));
    }
    let stale_mcps: Vec<&McpServerAudit> = mcp_servers
        .iter()
        .filter(|m| !m.configured && m.schema_bytes > 0)
        .collect();
    if !stale_mcps.is_empty() {
        let names: Vec<String> = stale_mcps.iter().map(|m| m.server.clone()).collect();
        recommendations.push(format!(
            "Unconfigured/plugin MCP cache folder(s) on disk: {}. Disable unused plugins if not needed.",
            names.join(", ")
        ));
    }
    if brain_disk.media_and_scratch_bytes > 100 * 1024 * 1024 {
        recommendations.push(format!(
            "~/.gemini/antigravity/brain holds {} MB of temp media/scratch; prune old media safely with `magnetar clean --scope gemini --gemini-media --gemini-scratch`.",
            brain_disk.media_and_scratch_bytes / (1024 * 1024)
        ));
    }
    if recommendations.is_empty() {
        recommendations
            .push("Per-turn token footprint and ~/.gemini context overhead look lean.".to_string());
    }

    TokenAuditReport {
        workspace: norm_slashes(&abs_ws),
        gemini_root: norm_slashes(&abs_gem),
        per_turn_fixed_bytes,
        per_turn_fixed_tokens,
        cached_mcp_schema_bytes,
        cached_mcp_schema_tokens: est_tokens(cached_mcp_schema_bytes),
        on_demand_workspace_bytes: on_demand_bytes,
        on_demand_workspace_tokens: est_tokens(on_demand_bytes),
        global_agents_md_bytes,
        global_agents_md_warn: global_agents_md_bytes >= AGENTS_MD_WARN_BYTES,
        global_agents_md_over_cap: global_agents_md_bytes >= AGENTS_MD_MAX_BYTES,
        workspace_agents_md_bytes,
        per_turn_breakdown: per_turn_items,
        top_hogs,
        skills,
        mcp_servers,
        brain_disk,
        recommendations,
    }
}

/// Claude Code: CLAUDE.md files with their `@` imports, and skill and command descriptions.
/// Plugins, MCP tools and the built-in prompt are not on disk in a countable form.
pub fn run_claude_token_audit(
    workspace: &Path,
    claude_root: &Path,
    top_n: usize,
) -> ClaudeTokenReport {
    let ws =
        strip_verbatim(fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf()));
    let mut items = Vec::new();
    let mut seen = BTreeSet::new();
    for (category, file) in [
        ("global_rules", claude_root.join("CLAUDE.md")),
        ("workspace_rules", ws.join("CLAUDE.md")),
        ("workspace_rules", ws.join(".claude").join("CLAUDE.md")),
        ("workspace_rules", ws.join("CLAUDE.local.md")),
    ] {
        add_with_imports(category, &file, 0, &mut seen, &mut items);
    }

    let mut skills = Vec::new();
    collect_skills(&claude_root.join("skills"), "user", &mut skills);
    collect_skills(&ws.join(".claude").join("skills"), "project", &mut skills);
    let mut long = Vec::new();
    for s in &skills {
        if s.frontmatter_bytes > SKILL_HEADER_WARN_BYTES {
            long.push(s.name.clone());
        }
        items.push(token_item(
            "skill_idle",
            format!("Skill '{}' description ({})", s.name, s.source),
            format!("skills/{}/SKILL.md", s.name),
            s.frontmatter_bytes,
        ));
    }
    let mut commands = 0;
    for dir in [
        claude_root.join("commands"),
        ws.join(".claude").join("commands"),
    ] {
        for ent in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            commands += 1;
            let name = ent.file_name().to_string_lossy().replace(".md", "");
            items.push(token_item(
                "command_idle",
                format!("Command '/{name}' description"),
                norm_slashes(&path),
                extract_frontmatter_bytes(&raw),
            ));
        }
    }

    items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.label.cmp(&b.label)));
    let bytes = items.iter().map(|i| i.bytes).sum();
    let mut recommendations = Vec::new();
    for item in items.iter().filter(|i| i.category.ends_with("_rules")) {
        if item.bytes >= AGENTS_MD_WARN_BYTES {
            recommendations.push(format!(
                "{} is {} B; move details into skills or docs.",
                item.label, item.bytes
            ));
        }
    }
    if !long.is_empty() {
        long.sort();
        recommendations.push(format!(
            "{} skill(s) have descriptions over {SKILL_HEADER_WARN_BYTES} B ({}); shorter ones cost less in every conversation.",
            long.len(),
            long.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if recommendations.is_empty() {
        recommendations.push("Instruction files and descriptions look lean.".to_string());
    }
    ClaudeTokenReport {
        workspace: norm_slashes(&ws),
        claude_root: norm_slashes(claude_root),
        per_turn_fixed_bytes: bytes,
        per_turn_fixed_tokens: est_tokens(bytes),
        skills: skills.len(),
        commands,
        top_hogs: items.iter().take(top_n.max(1)).cloned().collect(),
        per_turn_breakdown: items,
        recommendations,
    }
}

fn token_item(category: &str, label: String, path: String, bytes: u64) -> TokenItem {
    TokenItem {
        category: category.to_string(),
        label,
        path,
        bytes,
        est_tokens: est_tokens(bytes),
    }
}

/// Adds a CLAUDE.md file and the files it imports with `@path` (up to 5 levels, as Claude Code does).
fn add_with_imports(
    category: &str,
    file: &Path,
    depth: usize,
    seen: &mut BTreeSet<PathBuf>,
    items: &mut Vec<TokenItem>,
) {
    let Ok(real) = fs::canonicalize(file) else {
        return;
    };
    let Ok(text) = fs::read_to_string(&real) else {
        return;
    };
    if !seen.insert(real) {
        return;
    }
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let scope = if category == "global_rules" {
        "Global"
    } else {
        "Workspace"
    };
    items.push(token_item(
        category,
        format!("{scope} {name}"),
        norm_slashes(file),
        text.len() as u64,
    ));
    if depth >= 5 {
        return;
    }
    let base = file.parent().unwrap_or(Path::new("."));
    for import in text.lines().filter_map(|l| l.trim().strip_prefix('@')) {
        let import = import.trim();
        let path = match import.strip_prefix("~/") {
            Some(rest) => std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(rest))
                .unwrap_or_default(),
            // join() keeps absolute imports as they are.
            None => base.join(import),
        };
        add_with_imports(category, &path, depth + 1, seen, items);
    }
}

fn collect_skills(dir: &Path, source: &str, out: &mut Vec<SkillAudit>) {
    if !dir.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_dir() {
            continue;
        }
        let skill_md = p.join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&skill_md) else {
            continue;
        };
        let fm_bytes = extract_frontmatter_bytes(&raw);
        let full_bytes = count_files_and_bytes(&p).1;
        let name = ent.file_name().to_string_lossy().to_string();
        out.push(SkillAudit {
            name,
            source: source.to_string(),
            frontmatter_bytes: fm_bytes,
            frontmatter_tokens: est_tokens(fm_bytes),
            full_bytes,
            full_tokens: est_tokens(full_bytes),
        });
    }
}

pub fn extract_frontmatter_bytes(raw: &str) -> u64 {
    let trimmed = raw.trim_start_matches('\u{feff}');
    if let Some(rest) = trimmed.strip_prefix("---")
        && let Some(end) = rest.find("\n---")
    {
        return (end + 7) as u64;
    }
    raw.len().min(300) as u64
}

fn audit_mcp_servers(gemini_root: &Path) -> Vec<McpServerAudit> {
    let mut configured_set = BTreeSet::new();
    let mut all_names = BTreeSet::new();

    // Never inspect or store `env` maps from mcp_config.json!
    let mcp_cfg = gemini_root.join("config").join("mcp_config.json");
    if mcp_cfg.is_file()
        && let Ok(raw) = fs::read_to_string(&mcp_cfg)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(obj) = val.get("mcpServers").and_then(|v| v.as_object())
    {
        for k in obj.keys() {
            configured_set.insert(k.clone());
            all_names.insert(k.clone());
        }
    }

    let mcp_cache_dir = gemini_root.join("antigravity").join("mcp");
    if mcp_cache_dir.is_dir()
        && let Ok(rd) = fs::read_dir(&mcp_cache_dir)
    {
        for ent in rd.flatten() {
            if ent.path().is_dir() {
                all_names.insert(ent.file_name().to_string_lossy().to_string());
            }
        }
    }

    let mut out = Vec::new();
    for server in all_names {
        let sdir = mcp_cache_dir.join(&server);
        let (files, bytes, stub_bytes) = if sdir.is_dir() {
            inspect_mcp_cache_dir(&server, &sdir)
        } else {
            (0, 0, 0)
        };
        let configured = configured_set.contains(&server);
        out.push(McpServerAudit {
            server,
            configured,
            schema_files: files,
            lazy_stub_bytes: stub_bytes,
            lazy_stub_tokens: est_tokens(stub_bytes),
            schema_bytes: bytes,
            schema_tokens: est_tokens(bytes),
        });
    }
    out.sort_by(|a, b| {
        b.schema_bytes
            .cmp(&a.schema_bytes)
            .then_with(|| a.server.cmp(&b.server))
    });
    out
}

fn inspect_mcp_cache_dir(server: &str, dir: &Path) -> (usize, u64, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    // Antigravity injects `# <server>\nLazy:\n<toolName>\n` per tool name (not full schema JSON).
    let mut stub_bytes = (server.len() + 10) as u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(m) = fs::symlink_metadata(&cur) else {
            continue;
        };
        if is_reparse_or_symlink(&m) {
            continue;
        }
        if m.is_file() {
            files += 1;
            bytes += m.len();
            if let Some(stem) = cur.file_stem().and_then(|s| s.to_str()) {
                stub_bytes += (stem.len() + 1) as u64;
            }
        } else if m.is_dir()
            && let Ok(rd) = fs::read_dir(&cur)
        {
            for ent in rd.flatten() {
                stack.push(ent.path());
            }
        }
    }
    if files == 0 {
        stub_bytes = 0;
    }
    (files, bytes, stub_bytes)
}

fn audit_brain_disk(brain_dir: &Path) -> BrainDiskSummary {
    let mut summary = BrainDiskSummary {
        conversations: 0,
        plans_md_bytes: 0,
        transcripts_jsonl_bytes: 0,
        media_and_scratch_bytes: 0,
        total_bytes: 0,
    };
    if !brain_dir.is_dir() {
        return summary;
    }
    let Ok(rd) = fs::read_dir(brain_dir) else {
        return summary;
    };
    for ent in rd.flatten() {
        let conv = ent.path();
        let Ok(meta) = fs::symlink_metadata(&conv) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) || !meta.is_dir() {
            continue;
        }
        summary.conversations += 1;
        let mut stack = vec![conv];
        while let Some(cur) = stack.pop() {
            let Ok(cm) = fs::symlink_metadata(&cur) else {
                continue;
            };
            if is_reparse_or_symlink(&cm) {
                continue;
            }
            if cm.is_dir() {
                if let Ok(crd) = fs::read_dir(&cur) {
                    for c in crd.flatten() {
                        stack.push(c.path());
                    }
                }
            } else if cm.is_file() {
                let len = cm.len();
                summary.total_bytes += len;
                let lc = cur.to_string_lossy().to_ascii_lowercase();
                if lc.ends_with(".md") {
                    summary.plans_md_bytes += len;
                } else if lc.ends_with(".jsonl") {
                    summary.transcripts_jsonl_bytes += len;
                } else if lc.contains(".tempmediastorage")
                    || lc.contains("\\scratch\\")
                    || lc.contains("/scratch/")
                    || lc.ends_with(".png")
                    || lc.ends_with(".jpg")
                    || lc.ends_with(".webp")
                    || lc.ends_with(".webm")
                    || lc.ends_with(".mp4")
                {
                    summary.media_and_scratch_bytes += len;
                }
            }
        }
    }
    summary
}

fn file_len(p: &Path) -> u64 {
    fs::symlink_metadata(p)
        .ok()
        .filter(|m| !is_reparse_or_symlink(m) && m.is_file())
        .map(|m| m.len())
        .unwrap_or(0)
}

fn count_files_and_bytes(root: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(m) = fs::symlink_metadata(&cur) else {
            continue;
        };
        if is_reparse_or_symlink(&m) {
            continue;
        }
        if m.is_file() {
            files += 1;
            bytes += m.len();
        } else if m.is_dir()
            && let Ok(rd) = fs::read_dir(&cur)
        {
            for ent in rd.flatten() {
                stack.push(ent.path());
            }
        }
    }
    (files, bytes)
}
