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
    pub target: String,
    pub in_sync: bool,
    pub agents_md_bytes: u64,
    pub agents_md_warn: bool,
    pub agents_md_over_cap: bool,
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
