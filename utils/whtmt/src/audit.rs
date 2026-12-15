use crate::model::{
    BrainDiskSummary, McpServerAudit, SkillAudit, TokenItem, WhtmtReport,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const AGENTS_MD_MAX_BYTES: u64 = 24_000;
pub const AGENTS_MD_WARN_BYTES: u64 = 19_000;

pub fn default_gemini_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".gemini"))
}

pub fn est_tokens(bytes: u64) -> u64 {
    if bytes == 0 { 0 } else { bytes.div_ceil(4) }
}

pub fn run_whtmt_audit(workspace: &Path, gemini_root: &Path, top_n: usize) -> WhtmtReport {
    let abs_ws = strip_verbatim(fs::canonicalize(workspace).unwrap_or_else(|_| workspace.to_path_buf()));
    let abs_gem = strip_verbatim(fs::canonicalize(gemini_root).unwrap_or_else(|_| gemini_root.to_path_buf()));

    let mut per_turn_items: Vec<TokenItem> = Vec::new();
    let mut on_demand_bytes = 0u64;

    // 1. Global ~/.gemini/AGENTS.md (always loaded)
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

    // 2. Workspace instruction files (loaded in this workspace)
    let mut seen_ws_files = BTreeSet::new();
    for fname in ["AGENTS.md", "AGENTS.override.md", "AGENT.md", "agent.MD"] {
        let p = abs_ws.join(fname);
        if p.is_file() && seen_ws_files.insert(fname.to_ascii_lowercase()) {
            let b = file_len(&p);
            per_turn_items.push(TokenItem {
                category: "workspace_rules".to_string(),
                label: format!("Workspace {fname}"),
                path: norm_slashes(&p),
                bytes: b,
                est_tokens: est_tokens(b),
            });
        }
    }
    for extra_rules in [abs_ws.join(".gemini").join("rules"), abs_ws.join(".agent").join("rules")] {
        if extra_rules.is_dir()
            && let Ok(rd) = fs::read_dir(&extra_rules)
        {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md") {
                    let b = file_len(&p);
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

    // 3. Skills idle frontmatter (config/skills/*/SKILL.md & plugins/*/skills/*/SKILL.md)
    let mut skills = Vec::new();
    collect_skills(
        &abs_gem.join("config").join("skills"),
        "user",
        &mut skills,
    );
    let plugins_dir = abs_gem.join("config").join("plugins");
    if plugins_dir.is_dir()
        && let Ok(rd) = fs::read_dir(&plugins_dir)
    {
        for ent in rd.flatten() {
            let plug_skills = ent.path().join("skills");
            if plug_skills.is_dir() {
                let src = format!(
                    "plugin:{}",
                    ent.file_name().to_string_lossy()
                );
                collect_skills(&plug_skills, &src, &mut skills);
            }
        }
    }
    skills.sort_by(|a, b| b.frontmatter_bytes.cmp(&a.frontmatter_bytes).then_with(|| a.name.cmp(&b.name)));

    for s in &skills {
        per_turn_items.push(TokenItem {
            category: "skill_idle".to_string(),
            label: format!("Skill '{}' idle header ({})", s.name, s.source),
            path: format!("skills/{}/SKILL.md", s.name),
            bytes: s.frontmatter_bytes,
            est_tokens: s.frontmatter_tokens,
        });
    }

    // 4. Configured MCP servers + cached tool schema files (~/.gemini/antigravity/mcp/<server>/)
    let mcp_servers = audit_mcp_servers(&abs_gem);
    for m in &mcp_servers {
        if m.schema_bytes > 0 {
            per_turn_items.push(TokenItem {
                category: "mcp_schemas".to_string(),
                label: format!("MCP '{}' ({} schema files)", m.server, m.schema_files),
                path: norm_slashes(&abs_gem.join("antigravity").join("mcp").join(&m.server)),
                bytes: m.schema_bytes,
                est_tokens: m.schema_tokens,
            });
        }
    }

    // 5. On-demand workspace docs (README.md, HANDOFF.md, docs/*.md)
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

    // Sort top hogs descending by bytes
    per_turn_items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.label.cmp(&b.label)));
    let per_turn_fixed_bytes: u64 = per_turn_items.iter().map(|i| i.bytes).sum();
    let per_turn_fixed_tokens = est_tokens(per_turn_fixed_bytes);
    let top_hogs = per_turn_items.iter().take(top_n.max(1)).cloned().collect();

    // Actionable recommendations
    let mut recommendations = Vec::new();
    if global_agents_md_bytes >= AGENTS_MD_MAX_BYTES {
        recommendations.push(format!(
            "Global AGENTS.md is {} bytes (>= {AGENTS_MD_MAX_BYTES} cap); trim into skills/docs immediately.",
            global_agents_md_bytes
        ));
    } else if global_agents_md_bytes >= AGENTS_MD_WARN_BYTES {
        recommendations.push(format!(
            "Global AGENTS.md is {} bytes (approaching {AGENTS_MD_MAX_BYTES} cap); move examples into skills/.",
            global_agents_md_bytes
        ));
    }
    let bloated_skills: Vec<&SkillAudit> = skills.iter().filter(|s| s.frontmatter_bytes > 380).collect();
    if !bloated_skills.is_empty() {
        let names: Vec<String> = bloated_skills.iter().take(4).map(|s| s.name.clone()).collect();
        recommendations.push(format!(
            "{} skill(s) have >380-byte idle descriptions ({}); tightening descriptions cuts per-turn overhead.",
            bloated_skills.len(),
            names.join(", ")
        ));
    }
    let heavy_mcps: Vec<&McpServerAudit> = mcp_servers.iter().filter(|m| m.schema_tokens >= 1000).collect();
    if !heavy_mcps.is_empty() {
        let desc: Vec<String> = heavy_mcps
            .iter()
            .map(|m| format!("{} (~{} tok)", m.server, m.schema_tokens))
            .collect();
        recommendations.push(format!(
            "Heavy MCP schema footprint: {}. Disable or plugin-toggle when unused.",
            desc.join(", ")
        ));
    }
    if brain_disk.media_and_scratch_bytes > 100 * 1024 * 1024 {
        recommendations.push(format!(
            "~/.gemini/antigravity/brain holds {} MB of temp media/scratch; prune old media safely with A SOCK.",
            brain_disk.media_and_scratch_bytes / (1024 * 1024)
        ));
    }
    if recommendations.is_empty() {
        recommendations.push("Per-turn token footprint and ~/.gemini context overhead look lean.".to_string());
    }

    WhtmtReport {
        workspace: norm_slashes(&abs_ws),
        gemini_root: norm_slashes(&abs_gem),
        per_turn_fixed_bytes,
        per_turn_fixed_tokens,
        on_demand_workspace_bytes: on_demand_bytes,
        on_demand_workspace_tokens: est_tokens(on_demand_bytes),
        global_agents_md_bytes,
        global_agents_md_warn: global_agents_md_bytes >= AGENTS_MD_WARN_BYTES,
        global_agents_md_over_cap: global_agents_md_bytes >= AGENTS_MD_MAX_BYTES,
        per_turn_breakdown: per_turn_items,
        top_hogs,
        skills,
        mcp_servers,
        brain_disk,
        recommendations,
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
        let full_bytes = dir_total_bytes(&p);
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
    let mut names = BTreeSet::new();

    // Never inspect or store `env` maps from mcp_config.json!
    let mcp_cfg = gemini_root.join("config").join("mcp_config.json");
    if mcp_cfg.is_file()
        && let Ok(raw) = fs::read_to_string(&mcp_cfg)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(obj) = val.get("mcpServers").and_then(|v| v.as_object())
    {
        for k in obj.keys() {
            names.insert(k.clone());
        }
    }

    let mcp_cache_dir = gemini_root.join("antigravity").join("mcp");
    if mcp_cache_dir.is_dir()
        && let Ok(rd) = fs::read_dir(&mcp_cache_dir)
    {
        for ent in rd.flatten() {
            if ent.path().is_dir() {
                names.insert(ent.file_name().to_string_lossy().to_string());
            }
        }
    }

    let mut out = Vec::new();
    for server in names {
        let sdir = mcp_cache_dir.join(&server);
        let (files, bytes) = if sdir.is_dir() {
            count_files_and_bytes(&sdir)
        } else {
            (0, 0)
        };
        out.push(McpServerAudit {
            server,
            enabled: None,
            schema_files: files,
            schema_bytes: bytes,
            schema_tokens: est_tokens(bytes),
        });
    }
    out.sort_by(|a, b| b.schema_bytes.cmp(&a.schema_bytes).then_with(|| a.server.cmp(&b.server)));
    out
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

fn dir_total_bytes(root: &Path) -> u64 {
    count_files_and_bytes(root).1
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

fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn norm_slashes(p: &Path) -> String {
    strip_verbatim(p.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}
