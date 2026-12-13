use crate::antigravity::{AntigravityBridge, build_discord_session_bootstrap};
use crate::auth::{ActionKind, AuthenticatedActor};
use crate::config::{AppConfig, ProjectPolicy};
use crate::db::{CommitRecord, Store, TaskRecord, generate_secret_token};
use anyhow::Result;
use chrono::Utc;
use serde::Serialize;
use serenity::all::{ChannelId, CreateMessage, Http, MessageId};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEvent {
    TaskCreated { task: TaskRecord },
    TaskUpdated { task: TaskRecord },
    CommitPosted { commit: CommitRecord },
    NotificationSent { profile_id: String, message: String },
    BindingUpdated { channel_id: u64, profile_id: String, project_id: String },
    StateRefresh,
}

#[derive(Debug, Clone)]
pub struct PendingUserPrompt {
    pub user_id: u64,
    pub channel_id: u64,
    pub message_id: u64,
    pub prompt: String,
    pub created_at: i64,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub store: Store,
    pub bridge: AntigravityBridge,
    pub events: broadcast::Sender<UiEvent>,
    pub discord_http: Arc<RwLock<Option<Arc<Http>>>>,
    pub ui_launch_token: Arc<String>,
    pub pending_prompts: Arc<RwLock<HashMap<u64, PendingUserPrompt>>>,
    pub notified_conversations: Arc<RwLock<HashMap<String, i64>>>,
    pub activity_sessions: Arc<RwLock<HashMap<String, u64>>>,
}

impl AppState {
    pub fn new(config: Arc<AppConfig>, store: Store) -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            config,
            store,
            bridge: AntigravityBridge::new(),
            events,
            discord_http: Arc::new(RwLock::new(None)),
            ui_launch_token: Arc::new(generate_secret_token("agui")),
            pending_prompts: Arc::new(RwLock::new(HashMap::new())),
            notified_conversations: Arc::new(RwLock::new(HashMap::new())),
            activity_sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn set_discord_http(&self, http: Arc<Http>) {
        if let Ok(mut guard) = self.discord_http.write() {
            *guard = Some(http);
        }
    }

    pub fn get_discord_http(&self) -> Option<Arc<Http>> {
        self.discord_http.read().ok().and_then(|g| g.clone())
    }

    pub fn emit(&self, ev: UiEvent) {
        let _ = self.events.send(ev);
    }

    pub fn mark_conversation_notified(&self, conversation_id: &str) {
        if conversation_id.trim().is_empty() {
            return;
        }
        if let Ok(mut map) = self.notified_conversations.write() {
            let now = Utc::now().timestamp();
            map.retain(|_, ts| now - *ts < 3600);
            map.insert(conversation_id.to_string(), now);
        }
    }

    pub fn was_recently_notified(&self, conversation_id: &str) -> bool {
        if conversation_id.trim().is_empty() {
            return false;
        }
        let now = Utc::now().timestamp();
        self.notified_conversations
            .read()
            .ok()
            .and_then(|m| m.get(conversation_id).copied())
            .is_some_and(|ts| now - ts < 180)
    }

    /// Creates a task, updates channel binding, optionally launches a live Antigravity conversation
    /// with the project's `context_file` bootstrap, and broadcasts to the UI.
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_prompt_task(
        &self,
        actor: &AuthenticatedActor,
        project: &ProjectPolicy,
        chat_id: Option<&str>,
        chat_title: Option<&str>,
        channel_id: u64,
        message_id: u64,
        thread_id: Option<u64>,
        prompt: &str,
        source_label: &str,
    ) -> Result<TaskRecord> {
        let _ = self.store.upsert_channel_binding(
            channel_id,
            &actor.profile.profile_id,
            &project.id,
            chat_id,
            chat_title,
        );
        self.emit(UiEvent::BindingUpdated {
            channel_id,
            profile_id: actor.profile.profile_id.clone(),
            project_id: project.id.clone(),
        });

        let task = self.store.create_task(
            &actor.profile.profile_id,
            &project.id,
            chat_id,
            actor.discord_id,
            actor.grant_id(),
            channel_id,
            message_id,
            thread_id,
            prompt,
            chat_id,
        )?;

        let _ = self.store.record_usage(
            &actor.profile.profile_id,
            actor.discord_id,
            actor.grant_id(),
            source_label,
            true,
            Some(&project.id),
        );

        let actor_label = if actor.is_owner() {
            "owner".to_string()
        } else {
            format!("guest:{}", actor.discord_id)
        };

        let model = self
            .config
            .profile_by_id(&actor.profile.profile_id)
            .map(|p| p.default_model.clone())
            .unwrap_or_else(|| "pro".to_string());

        let prev_chat = chat_id.map(|cid| crate::antigravity::ChatSummary {
            id: cid.to_string(),
            title: chat_title.unwrap_or(cid).to_string(),
            summary: String::new(),
            run_state: "RUN_STATE_IDLE".to_string(),
            update_time: String::new(),
            source: "discord_history".to_string(),
        });

        let bootstrap = build_discord_session_bootstrap(
            &actor.profile.profile_id,
            project,
            &task.task_id,
            channel_id,
            thread_id,
            &actor_label,
            prev_chat.as_ref(),
            prompt,
        );

        let title = format!(
            "[Discord] {}: {}",
            project.name,
            prompt.chars().take(36).collect::<String>()
        );

        let mut final_task = task.clone();
        if let Ok(Some(cid)) = self
            .bridge
            .create_discord_conversation(
                &self.config,
                &actor.profile.profile_id,
                project,
                &model,
                &title,
                &bootstrap,
            )
            .await
        {
            if let Ok(Some(updated)) =
                self.store
                    .update_task_status(&task.task_id, "running", Some(&cid), None)
            {
                final_task = updated;
            }
        }

        self.emit(UiEvent::TaskCreated {
            task: final_task.clone(),
        });
        Ok(final_task)
    }

    pub async fn post_discord_text(&self, channel_id: u64, reply_to: Option<u64>, text: &str) -> Result<()> {
        let Some(http) = self.get_discord_http() else {
            return Ok(());
        };
        let chunk_max = self
            .config
            .policy
            .global
            .max_reply_chunk_chars
            .clamp(500, 1950);

        let chunks = chunk_text(text, chunk_max);
        for (i, chunk) in chunks.into_iter().enumerate() {
            let mut msg = CreateMessage::new().content(chunk);
            if i == 0 {
                if let Some(mid) = reply_to.filter(|&id| id > 0) {
                    msg = msg.reference_message((ChannelId::new(channel_id), MessageId::new(mid)));
                }
            }
            ChannelId::new(channel_id).send_message(&http, msg).await?;
        }
        Ok(())
    }

    pub fn check_actor_action(
        &self,
        actor: &AuthenticatedActor,
        project_id: &str,
        tool_name: &str,
        kind: ActionKind,
    ) -> Result<(), crate::auth::AuthRejection> {
        actor.check_project_allowed(&self.config, project_id)?;
        actor.check_tool_and_quota(&self.config, &self.store, tool_name, kind)
    }
}

pub fn chunk_text(input: &str, max_chars: usize) -> Vec<String> {
    if input.chars().count() <= max_chars {
        return vec![input.to_string()];
    }
    let mut chunks = Vec::new();
    let mut cur = String::new();
    for line in input.split_inclusive('\n') {
        if cur.chars().count() + line.chars().count() > max_chars && !cur.is_empty() {
            chunks.push(cur);
            cur = String::new();
        }
        if line.chars().count() > max_chars {
            for ch in line.chars() {
                if cur.chars().count() >= max_chars {
                    chunks.push(cur);
                    cur = String::new();
                }
                cur.push(ch);
            }
        } else {
            cur.push_str(line);
        }
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks
}
