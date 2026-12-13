use crate::config::{AppConfig, ProjectPolicy, normalize_workspace_uri};
use anyhow::{Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveBridgeInfo {
    pub ls_address: String,
    pub csrf_token: String,
    pub conversation_id: Option<String>,
    pub project_id: Option<String>,
    pub last_heartbeat_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSummary {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub run_state: String,
    pub update_time: String,
    pub source: String, // "antigravity" | "discord_history"
}

#[derive(Debug, Deserialize)]
struct ProjectConfigJson {
    id: String,
    #[allow(dead_code)]
    name: Option<String>,
    #[serde(rename = "projectResources")]
    project_resources: Option<ProjectResourcesJson>,
}

#[derive(Debug, Deserialize)]
struct ProjectResourcesJson {
    resources: Option<Vec<ProjectResourceEntry>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectResourceEntry {
    folder_uri: Option<String>,
}

#[derive(Clone, Default)]
pub struct AntigravityBridge {
    /// Transient in-memory LS bridge per profile (CSRF tokens are NEVER written to disk).
    live: Arc<RwLock<HashMap<String, LiveBridgeInfo>>>,
    http: reqwest::Client,
}

impl AntigravityBridge {
    pub fn new() -> Self {
        Self {
            live: Arc::new(RwLock::new(HashMap::new())),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(6))
                .build()
                .unwrap_or_default(),
        }
    }

    pub fn update_heartbeat(&self, profile_id: &str, info: LiveBridgeInfo) {
        if let Ok(mut map) = self.live.write() {
            map.insert(profile_id.to_string(), info);
        }
    }

    pub fn get_live(&self, profile_id: &str) -> Option<LiveBridgeInfo> {
        let now = Utc::now().timestamp();
        self.live.read().ok().and_then(|m| {
            m.get(profile_id)
                .filter(|b| now - b.last_heartbeat_unix <= 600)
                .cloned()
        })
    }

    /// Resolves Antigravity's internal project UUID from `~/.gemini/config/projects/*.json`
    /// by matching normalized `folderUri` against the configured `ProjectPolicy.path`.
    pub fn resolve_ag_project_id(&self, config: &AppConfig, project: &ProjectPolicy) -> Option<String> {
        if !project.antigravity_project_id.trim().is_empty() {
            return Some(project.antigravity_project_id.trim().to_string());
        }
        let projects_dir = config.resolve_projects_dir()?;
        if !projects_dir.exists() {
            return None;
        }
        let target = normalize_workspace_uri(&project.path);
        let entries = fs::read_dir(&projects_dir).ok()?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else {
                continue;
            };
            let Ok(parsed) = serde_json::from_str::<ProjectConfigJson>(&raw) else {
                continue;
            };
            if let Some(resources) = parsed.project_resources.and_then(|r| r.resources) {
                for r in resources {
                    if let Some(uri) = r.folder_uri {
                        if normalize_workspace_uri(&uri) == target {
                            return Some(parsed.id);
                        }
                    }
                }
            }
        }
        None
    }

    pub async fn list_conversations(
        &self,
        config: &AppConfig,
        profile_id: &str,
        project: &ProjectPolicy,
    ) -> Vec<ChatSummary> {
        let Some(live) = self.get_live(profile_id) else {
            return Vec::new();
        };
        let ag_project_id = self
            .resolve_ag_project_id(config, project)
            .or_else(|| live.project_id.clone());

        let mut body = serde_json::json!({
            "pageSize": 25,
            "includeArchived": false
        });
        if let Some(pid) = ag_project_id.as_deref() {
            body["projectId"] = serde_json::Value::String(pid.to_string());
        }

        let url = format!(
            "http://{}/product.v1.ConversationService/ListConversations",
            live.ls_address
        );
        let resp = self
            .http
            .post(url)
            .header("Content-Type", "application/json")
            .header("Connect-Protocol-Version", "1")
            .header("x-antigravity-csrf-token", &live.csrf_token)
            .json(&body)
            .send()
            .await;

        let Ok(res) = resp else {
            return Vec::new();
        };
        if !res.status().is_success() {
            return Vec::new();
        }
        let Ok(val) = res.json::<serde_json::Value>().await else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Some(arr) = val.get("conversations").and_then(|v| v.as_array()) {
            for conv in arr {
                let id = conv
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                if id.is_empty() || !project.allows_chat(&id) {
                    continue;
                }
                let ann_title = conv
                    .pointer("/annotations/title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let summary = conv
                    .pointer("/state/summary")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let title = if !ann_title.is_empty() {
                    ann_title.to_string()
                } else if !summary.is_empty() {
                    summary.chars().take(60).collect()
                } else {
                    id.clone()
                };
                let run_state = conv
                    .pointer("/state/runState")
                    .and_then(|v| v.as_str())
                    .unwrap_or("RUN_STATE_IDLE")
                    .to_string();
                let update_time = conv
                    .pointer("/state/updateTime")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                out.push(ChatSummary {
                    id,
                    title,
                    summary,
                    run_state,
                    update_time,
                    source: "antigravity".to_string(),
                });
            }
        }
        out
    }

    pub async fn create_discord_conversation(
        &self,
        config: &AppConfig,
        profile_id: &str,
        project: &ProjectPolicy,
        model: &str,
        title: &str,
        bootstrap_prompt: &str,
    ) -> Result<Option<String>> {
        let Some(live) = self.get_live(profile_id) else {
            return Ok(None);
        };
        let ag_project_id = self
            .resolve_ag_project_id(config, project)
            .or(live.project_id);

        let mut body = serde_json::json!({
            "title": title,
            "model": if model.is_empty() { "pro" } else { model },
            "tags": ["discord", "discord-antigravity-mcp"],
            "prompt": [{ "text": bootstrap_prompt }]
        });
        if let Some(pid) = ag_project_id {
            body["projectId"] = serde_json::Value::String(pid);
        }

        let url = format!(
            "http://{}/product.v1.ConversationService/CreateConversation",
            live.ls_address
        );
        let res = self
            .http
            .post(url)
            .header("Content-Type", "application/json")
            .header("Connect-Protocol-Version", "1")
            .header("x-antigravity-csrf-token", &live.csrf_token)
            .json(&body)
            .send()
            .await
            .context("Failed calling CreateConversation")?;

        if !res.status().is_success() {
            return Ok(None);
        }
        let val: serde_json::Value = res.json().await?;
        let cid = val
            .pointer("/conversation/id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        Ok(cid)
    }
}

/// Safely resolves and reads an excerpt of a project's `context_file` (never escapes project root).
pub fn read_project_context_excerpt(project: &ProjectPolicy, max_chars: usize) -> Option<(String, String)> {
    let root = PathBuf::from(&project.path);
    if !root.exists() {
        return None;
    }

    let mut candidates = Vec::new();
    if !project.context_file.trim().is_empty() {
        candidates.push(project.context_file.trim().to_string());
    }
    for fallback in ["AGENTS.md", "HANDOFF.md", "README.md"] {
        if !candidates.iter().any(|c| c.eq_ignore_ascii_case(fallback)) {
            candidates.push(fallback.to_string());
        }
    }

    for rel in candidates {
        let rel_path = PathBuf::from(&rel);
        if rel_path.is_absolute()
            || rel_path
                .components()
                .any(|c| matches!(c, Component::ParentDir))
        {
            continue;
        }
        let full = root.join(&rel_path);
        if full.is_file() {
            if let Ok(raw) = fs::read_to_string(&full) {
                let excerpt: String = raw.chars().take(max_chars).collect();
                return Some((rel, excerpt));
            }
        }
    }
    None
}

/// Builds the session-start bootstrap prompt injected ONLY when launched/continued from Discord.
pub fn build_discord_session_bootstrap(
    profile_id: &str,
    project: &ProjectPolicy,
    task_id: &str,
    channel_id: u64,
    thread_id: Option<u64>,
    actor_label: &str,
    previous_chat: Option<&ChatSummary>,
    user_prompt: &str,
) -> String {
    let context_info = match read_project_context_excerpt(project, 1500) {
        Some((rel, excerpt)) => format!(
            "Context File: `{rel}` (read `{}` in full if needed)\n---\n{}\n---",
            PathBuf::from(&project.path).join(&rel).display(),
            excerpt.trim()
        ),
        None => format!(
            "Context File: `{}` (check AGENTS.md / HANDOFF.md / README.md inside `{}`)",
            project.context_file, project.path
        ),
    };

    let continuation_note = match previous_chat {
        Some(chat) => format!(
            "Continuing Chat: `{}` ({}) — {}\n",
            chat.title, chat.id, chat.summary
        ),
        None => String::new(),
    };

    format!(
        "[Discord Session Context]\n\
         Profile: {profile_id} | Project: {} ({}) | Path: {}\n\
         Task ID: {task_id} | Channel: {channel_id} | Thread: {} | Actor: {actor_label}\n\
         {continuation_note}\
         {context_info}\n\
         MCP Instructions: This session was started from Discord. Use the `discord-antigravity` MCP (`claim_task`, `complete_task`, `discord_notify_user`) to update status and send your final summary back to Discord.\n\
         ===\n\
         User Request:\n\
         {user_prompt}",
        project.name,
        project.id,
        project.path,
        thread_id
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".into())
    )
}
