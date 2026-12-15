use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenItem {
    pub category: String,
    pub label: String,
    pub path: String,
    pub bytes: u64,
    pub est_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillAudit {
    pub name: String,
    pub source: String,
    pub frontmatter_bytes: u64,
    pub frontmatter_tokens: u64,
    pub full_bytes: u64,
    pub full_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerAudit {
    pub server: String,
    pub enabled: Option<bool>,
    pub schema_files: usize,
    pub schema_bytes: u64,
    pub schema_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrainDiskSummary {
    pub conversations: usize,
    pub plans_md_bytes: u64,
    pub transcripts_jsonl_bytes: u64,
    pub media_and_scratch_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhtmtReport {
    pub workspace: String,
    pub gemini_root: String,
    pub per_turn_fixed_bytes: u64,
    pub per_turn_fixed_tokens: u64,
    pub on_demand_workspace_bytes: u64,
    pub on_demand_workspace_tokens: u64,
    pub global_agents_md_bytes: u64,
    pub global_agents_md_warn: bool,
    pub global_agents_md_over_cap: bool,
    pub per_turn_breakdown: Vec<TokenItem>,
    pub top_hogs: Vec<TokenItem>,
    pub skills: Vec<SkillAudit>,
    pub mcp_servers: Vec<McpServerAudit>,
    pub brain_disk: BrainDiskSummary,
    pub recommendations: Vec<String>,
}
