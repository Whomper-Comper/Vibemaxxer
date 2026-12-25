use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvPairReport {
    pub dir: String,
    pub env_file: Option<String>,
    pub example_file: Option<String>,
    pub missing_in_env: Vec<String>,
    pub extra_in_env: Vec<String>,
    pub empty_keys: Vec<String>,
    pub duplicate_keys: Vec<String>,
    pub gitignored: Option<bool>,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvAuditReport {
    pub root: String,
    pub ok: bool,
    pub pairs: Vec<EnvPairReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatusReport {
    pub source: String,
    pub in_sync: bool,
    pub agents_md_bytes: u64,
    pub agents_md_warn: bool,
    pub agents_md_over_cap: bool,
    pub scopes: Vec<SyncScope>,
}

/// Installed files of one agent, or `shared` for those every agent uses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncScope {
    pub name: String,
    pub target: String,
    pub in_sync: bool,
    pub checked_files: usize,
    pub modified: Vec<String>,
    pub missing_in_target: Vec<String>,
    pub extra_in_managed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolProbe {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCheck {
    pub agent: String,
    pub server: String,
    pub command: String,
    pub missing_paths: Vec<String>,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VenvCheck {
    pub path: String,
    pub ok: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub root: String,
    pub ok: bool,
    pub tools: Vec<ToolProbe>,
    pub git_email_noreply: bool,
    pub git_email_status: String,
    pub mcp_checks: Vec<McpCheck>,
    pub venv_checks: Vec<VenvCheck>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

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
    pub configured: bool,
    pub schema_files: usize,
    pub lazy_stub_bytes: u64,
    pub lazy_stub_tokens: u64,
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
pub struct TokenAuditReport {
    pub workspace: String,
    pub gemini_root: String,
    pub per_turn_fixed_bytes: u64,
    pub per_turn_fixed_tokens: u64,
    pub cached_mcp_schema_bytes: u64,
    pub cached_mcp_schema_tokens: u64,
    pub on_demand_workspace_bytes: u64,
    pub on_demand_workspace_tokens: u64,
    pub global_agents_md_bytes: u64,
    pub global_agents_md_warn: bool,
    pub global_agents_md_over_cap: bool,
    pub workspace_agents_md_bytes: u64,
    pub per_turn_breakdown: Vec<TokenItem>,
    pub top_hogs: Vec<TokenItem>,
    pub skills: Vec<SkillAudit>,
    pub mcp_servers: Vec<McpServerAudit>,
    pub brain_disk: BrainDiskSummary,
    pub recommendations: Vec<String>,
}

/// What Claude Code loads into every conversation from files on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeTokenReport {
    pub workspace: String,
    pub claude_root: String,
    pub per_turn_fixed_bytes: u64,
    pub per_turn_fixed_tokens: u64,
    pub skills: usize,
    pub commands: usize,
    pub per_turn_breakdown: Vec<TokenItem>,
    pub top_hogs: Vec<TokenItem>,
    pub recommendations: Vec<String>,
}
