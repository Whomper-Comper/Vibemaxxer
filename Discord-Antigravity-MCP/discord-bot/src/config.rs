use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalConfig {
    pub bridge_bind: String,
    pub ui_bind: String,
    pub database_path: String,
    pub long_work_threshold_secs: u64,
    pub ping_on_complete: bool,
    pub ping_on_error: bool,
    pub use_threads_for_tasks: bool,
    pub max_reply_chunk_chars: usize,
    pub mention_browse_keywords: Vec<String>,
    pub github_poll_interval_secs: u64,
    pub github_seed_mode: String,
    pub github_embed_color: u32,
    pub ui_enabled: bool,
    pub discord_activity_enabled: bool,
    pub activity_origin: String,
    pub antigravity_projects_dir: String,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            bridge_bind: "127.0.0.1:7842".to_string(),
            ui_bind: "127.0.0.1:3141".to_string(),
            database_path: "./data/bot.db".to_string(),
            long_work_threshold_secs: 120,
            ping_on_complete: true,
            ping_on_error: true,
            use_threads_for_tasks: true,
            max_reply_chunk_chars: 1900,
            mention_browse_keywords: vec![
                "projects".into(),
                "chats".into(),
                "switch".into(),
                "stop".into(),
                "status".into(),
                "help".into(),
            ],
            github_poll_interval_secs: 60,
            github_seed_mode: "silent".to_string(),
            github_embed_color: 0x2f71e3,
            ui_enabled: true,
            discord_activity_enabled: false,
            activity_origin: String::new(),
            antigravity_projects_dir: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GitHubProfileConfig {
    pub username: String,
    pub channel_id: u64,
    pub repos: Vec<String>,
    pub token_env: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectPolicy {
    pub id: String,
    pub name: String,
    pub path: String,
    pub antigravity_project_id: String,
    pub context_file: String,
    pub allowed_chats: Vec<String>,
    pub allow_new_chats: bool,
    pub color: Option<String>,
}

impl Default for ProjectPolicy {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            path: String::new(),
            antigravity_project_id: String::new(),
            context_file: "AGENTS.md".to_string(),
            allowed_chats: vec!["*".to_string()],
            allow_new_chats: true,
            color: None,
        }
    }
}

impl ProjectPolicy {
    pub fn allows_chat(&self, chat_id: &str) -> bool {
        self.allowed_chats
            .iter()
            .any(|c| c == "*" || c.eq_ignore_ascii_case(chat_id))
    }

    pub fn embed_color(&self) -> u32 {
        self.color
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or(0x2f71e3)
    }

    pub fn css_color(&self) -> Option<String> {
        let c = self.embed_color();
        self.color
            .as_deref()
            .and_then(parse_hex_color)
            .map(|_| format!("#{c:06x}"))
    }
}

pub fn parse_hex_color(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix('#')
        .or_else(|| trimmed.strip_prefix("0x"))
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuestPolicy {
    pub discord_id: u64,
    pub label: String,
    pub allowed_projects: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub can_queue_actions: bool,
    pub can_send_messages: bool,
    pub max_per_hour: i64,
    pub max_per_day: i64,
    pub max_total: Option<i64>,
    pub expires_at_unix: Option<i64>,
}

impl Default for GuestPolicy {
    fn default() -> Self {
        Self {
            discord_id: 0,
            label: "guest".to_string(),
            allowed_projects: Vec::new(),
            allowed_tools: vec![
                "get_mcp_context".to_string(),
                "list_pending_tasks".to_string(),
                "get_github_history".to_string(),
            ],
            can_queue_actions: true,
            can_send_messages: false,
            max_per_hour: 10,
            max_per_day: 30,
            max_total: None,
            expires_at_unix: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilePolicy {
    pub owner_discord_id: u64,
    pub default_channel_id: u64,
    pub notify_channel_id: u64,
    pub long_work_threshold_secs: Option<u64>,
    pub default_model: String,
    pub github: GitHubProfileConfig,
    pub projects: Vec<ProjectPolicy>,
    pub guests: Vec<GuestPolicy>,
}

impl Default for ProfilePolicy {
    fn default() -> Self {
        Self {
            owner_discord_id: 0,
            default_channel_id: 0,
            notify_channel_id: 0,
            long_work_threshold_secs: None,
            default_model: "pro".to_string(),
            github: GitHubProfileConfig::default(),
            projects: Vec::new(),
            guests: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PolicyFile {
    pub global: GlobalConfig,
    pub profiles: HashMap<String, ProfilePolicy>,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub discord_token: String,
    pub discord_guild_id: Option<u64>,
    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub owner_discord_ids: HashSet<u64>,
    pub policy_path: PathBuf,
    pub policy: PolicyFile,
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let _ = dotenvy::dotenv();

        let policy_path = PathBuf::from(
            env::var("POLICY_PATH").unwrap_or_else(|_| "./access-policy.toml".to_string()),
        );
        let mut policy = if policy_path.exists() {
            let raw = fs::read_to_string(&policy_path)
                .with_context(|| format!("Failed to read policy file {}", policy_path.display()))?;
            toml::from_str::<PolicyFile>(&raw)
                .with_context(|| format!("Invalid TOML in {}", policy_path.display()))?
        } else {
            PolicyFile::default()
        };

        // Env overrides for [global]
        if let Ok(v) = env::var("BRIDGE_BIND") {
            if !v.trim().is_empty() {
                policy.global.bridge_bind = v.trim().to_string();
            }
        }
        if let Ok(v) = env::var("UI_BIND") {
            if !v.trim().is_empty() {
                policy.global.ui_bind = v.trim().to_string();
            }
        }
        if let Ok(v) = env::var("DATABASE_PATH") {
            if !v.trim().is_empty() {
                policy.global.database_path = v.trim().to_string();
            }
        }
        if let Ok(v) = env::var("LONG_WORK_THRESHOLD_SECS") {
            if let Ok(secs) = v.trim().parse::<u64>() {
                policy.global.long_work_threshold_secs = secs;
            }
        }
        if let Ok(v) = env::var("GITHUB_POLL_INTERVAL_SECS") {
            if let Ok(secs) = v.trim().parse::<u64>() {
                policy.global.github_poll_interval_secs = secs;
            }
        }

        let mut owner_discord_ids: HashSet<u64> = env::var("OWNER_DISCORD_IDS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|s| s.trim().parse::<u64>().ok())
            .filter(|&id| id > 0)
            .collect();

        for profile in policy.profiles.values() {
            if profile.owner_discord_id > 0 {
                owner_discord_ids.insert(profile.owner_discord_id);
            }
        }

        let discord_token = env::var("DISCORD_TOKEN").unwrap_or_default();
        let discord_guild_id = env::var("DISCORD_GUILD_ID")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&id| id > 0);
        let discord_client_id = env::var("DISCORD_CLIENT_ID").unwrap_or_default();
        let discord_client_secret = env::var("DISCORD_CLIENT_SECRET").unwrap_or_default();

        Ok(Self {
            discord_token,
            discord_guild_id,
            discord_client_id,
            discord_client_secret,
            owner_discord_ids,
            policy_path,
            policy,
        })
    }

    pub fn from_policy_for_test(policy: PolicyFile) -> Self {
        let mut owners = HashSet::new();
        for p in policy.profiles.values() {
            if p.owner_discord_id > 0 {
                owners.insert(p.owner_discord_id);
            }
        }
        Self {
            discord_token: String::new(),
            discord_guild_id: None,
            discord_client_id: String::new(),
            discord_client_secret: String::new(),
            owner_discord_ids: owners,
            policy_path: PathBuf::from("access-policy.toml"),
            policy,
        }
    }

    pub fn profile_by_id(&self, profile_id: &str) -> Option<&ProfilePolicy> {
        self.policy.profiles.get(profile_id)
    }

    pub fn profile_for_owner(&self, discord_id: u64) -> Option<(&str, &ProfilePolicy)> {
        self.policy
            .profiles
            .iter()
            .find(|(_, p)| p.owner_discord_id == discord_id)
            .map(|(k, v)| (k.as_str(), v))
    }

    pub fn resolve_projects_dir(&self) -> Option<PathBuf> {
        let custom = self.policy.global.antigravity_projects_dir.trim();
        if !custom.is_empty() {
            return Some(PathBuf::from(custom));
        }
        env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(|home| Path::new(&home).join(".gemini").join("config").join("projects"))
    }
}

pub fn normalize_workspace_uri(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches(['/', '\\']);
    let without_scheme = trimmed
        .strip_prefix("file:///")
        .or_else(|| trimmed.strip_prefix("file://"))
        .unwrap_or(trimmed);
    let decoded = without_scheme
        .replace("%3A", ":")
        .replace("%3a", ":")
        .replace("%20", " ")
        .replace("%28", "(")
        .replace("%29", ")");
    decoded.replace('\\', "/").to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_project_hex_colors_and_falls_back() {
        assert_eq!(parse_hex_color("#e11d48"), Some(0xe11d48));
        assert_eq!(parse_hex_color("0x3b82f6"), Some(0x3b82f6));
        assert_eq!(parse_hex_color("10b981"), Some(0x10b981));
        assert_eq!(parse_hex_color("invalid"), None);
        assert_eq!(parse_hex_color("#123"), None);

        let proj = ProjectPolicy {
            color: Some("#f59e0b".to_string()),
            ..ProjectPolicy::default()
        };
        assert_eq!(proj.embed_color(), 0xf59e0b);
        assert_eq!(proj.css_color().as_deref(), Some("#f59e0b"));

        let default_proj = ProjectPolicy::default();
        assert_eq!(default_proj.embed_color(), 0x2f71e3);
        assert_eq!(default_proj.css_color(), None);
    }
}
