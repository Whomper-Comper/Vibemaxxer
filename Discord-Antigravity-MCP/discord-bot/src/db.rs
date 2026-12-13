use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRecord {
    pub profile_id: String,
    pub owner_discord_id: u64,
    pub default_channel_id: Option<u64>,
    pub notify_channel_id: Option<u64>,
    pub long_work_threshold_secs: u64,
    pub github_username: Option<String>,
    pub github_channel_id: Option<u64>,
    pub github_etag: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessGrantRecord {
    pub grant_id: String,
    pub profile_id: String,
    pub grantee_discord_id: u64,
    pub label: String,
    pub can_read_context: bool,
    pub can_send_messages: bool,
    pub can_queue_actions: bool,
    pub allowed_projects: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub max_per_hour: i64,
    pub max_per_day: i64,
    pub max_total: Option<i64>,
    pub expires_at: Option<i64>,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSummary {
    pub used_hour: i64,
    pub used_day: i64,
    pub used_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelBinding {
    pub channel_id: u64,
    pub profile_id: String,
    pub project_id: String,
    pub chat_id: Option<String>,
    pub chat_title: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub task_id: String,
    pub profile_id: String,
    pub project_id: String,
    pub chat_id: Option<String>,
    pub requested_by_discord_id: u64,
    pub grant_id: Option<String>,
    pub channel_id: u64,
    pub message_id: u64,
    pub thread_id: Option<u64>,
    pub prompt: String,
    pub status: String,
    pub conversation_id: Option<String>,
    pub result_summary: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitRecord {
    pub profile_id: String,
    pub repo: String,
    pub sha: String,
    pub message: String,
    pub author: String,
    pub url: String,
    pub posted_at: i64,
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_secret_token(prefix: &str) -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("{prefix}_{}", hex::encode(bytes))
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open SQLite DB at {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS profiles (
                profile_id TEXT PRIMARY KEY,
                owner_discord_id INTEGER UNIQUE NOT NULL,
                mcp_token_hash TEXT UNIQUE NOT NULL,
                default_channel_id INTEGER,
                notify_channel_id INTEGER,
                long_work_threshold_secs INTEGER NOT NULL DEFAULT 120,
                github_username TEXT,
                github_channel_id INTEGER,
                github_etag TEXT,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS access_grants (
                grant_id TEXT PRIMARY KEY,
                profile_id TEXT NOT NULL REFERENCES profiles(profile_id) ON DELETE CASCADE,
                grantee_discord_id INTEGER NOT NULL,
                label TEXT NOT NULL DEFAULT 'guest',
                guest_token_hash TEXT UNIQUE,
                can_read_context INTEGER NOT NULL DEFAULT 1,
                can_send_messages INTEGER NOT NULL DEFAULT 0,
                can_queue_actions INTEGER NOT NULL DEFAULT 1,
                allowed_projects_json TEXT NOT NULL DEFAULT '[]',
                allowed_tools_json TEXT NOT NULL DEFAULT '[]',
                max_per_hour INTEGER NOT NULL DEFAULT 10,
                max_per_day INTEGER NOT NULL DEFAULT 30,
                max_total INTEGER,
                expires_at INTEGER,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL,
                UNIQUE(profile_id, grantee_discord_id)
            );

            CREATE TABLE IF NOT EXISTS usage_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                actor_discord_id INTEGER NOT NULL,
                grant_id TEXT,
                action_type TEXT NOT NULL,
                allowed INTEGER NOT NULL,
                reason TEXT,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_usage_grant_time ON usage_logs(grant_id, created_at);

            CREATE TABLE IF NOT EXISTS channel_bindings (
                channel_id INTEGER PRIMARY KEY,
                profile_id TEXT NOT NULL REFERENCES profiles(profile_id) ON DELETE CASCADE,
                project_id TEXT NOT NULL,
                chat_id TEXT,
                chat_title TEXT,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tasks (
                task_id TEXT PRIMARY KEY,
                profile_id TEXT NOT NULL REFERENCES profiles(profile_id) ON DELETE CASCADE,
                project_id TEXT NOT NULL,
                chat_id TEXT,
                requested_by_discord_id INTEGER NOT NULL,
                grant_id TEXT,
                channel_id INTEGER NOT NULL,
                message_id INTEGER NOT NULL DEFAULT 0,
                thread_id INTEGER,
                prompt TEXT NOT NULL,
                status TEXT NOT NULL,
                conversation_id TEXT,
                result_summary TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_tasks_profile_status ON tasks(profile_id, status, created_at);

            CREATE TABLE IF NOT EXISTS seen_commits (
                profile_id TEXT NOT NULL,
                repo TEXT NOT NULL,
                sha TEXT NOT NULL,
                message TEXT NOT NULL DEFAULT '',
                author TEXT NOT NULL DEFAULT '',
                url TEXT NOT NULL DEFAULT '',
                posted_at INTEGER NOT NULL,
                PRIMARY KEY (profile_id, repo, sha)
            );
            "#,
        )?;
        Ok(())
    }

    /// Ensures a profile exists in SQLite; returns `Some(plaintext_token)` ONLY when newly created.
    pub fn ensure_profile(
        &self,
        profile_id: &str,
        owner_discord_id: u64,
        default_channel_id: Option<u64>,
        notify_channel_id: Option<u64>,
        long_work_threshold_secs: u64,
        github_username: Option<&str>,
        github_channel_id: Option<u64>,
    ) -> Result<Option<String>> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        let existing: Option<String> = conn
            .query_row(
                "SELECT profile_id FROM profiles WHERE profile_id = ?1",
                params![profile_id],
                |r| r.get(0),
            )
            .optional()?;

        if existing.is_some() {
            conn.execute(
                "UPDATE profiles SET
                    owner_discord_id = ?2,
                    default_channel_id = COALESCE(default_channel_id, ?3),
                    notify_channel_id = COALESCE(notify_channel_id, ?4),
                    github_username = COALESCE(?5, github_username),
                    github_channel_id = COALESCE(github_channel_id, ?6),
                    updated_at = ?7
                 WHERE profile_id = ?1",
                params![
                    profile_id,
                    owner_discord_id as i64,
                    default_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                    notify_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                    github_username.filter(|s| !s.trim().is_empty()),
                    github_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                    now
                ],
            )?;
            return Ok(None);
        }

        let token = generate_secret_token("agm");
        let token_hash = hash_token(&token);
        conn.execute(
            "INSERT INTO profiles (
                profile_id, owner_discord_id, mcp_token_hash, default_channel_id,
                notify_channel_id, long_work_threshold_secs, github_username, github_channel_id, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                profile_id,
                owner_discord_id as i64,
                token_hash,
                default_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                notify_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                long_work_threshold_secs as i64,
                github_username.filter(|s| !s.trim().is_empty()),
                github_channel_id.filter(|&v| v > 0).map(|v| v as i64),
                now
            ],
        )?;
        Ok(Some(token))
    }

    pub fn rotate_profile_token(&self, profile_id: &str) -> Result<String> {
        let token = generate_secret_token("agm");
        let token_hash = hash_token(&token);
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        let changed = conn.execute(
            "UPDATE profiles SET mcp_token_hash = ?2, updated_at = ?3 WHERE profile_id = ?1",
            params![profile_id, token_hash, now],
        )?;
        anyhow::ensure!(changed > 0, "Profile '{}' not found", profile_id);
        Ok(token)
    }

    pub fn get_profile(&self, profile_id: &str) -> Result<Option<ProfileRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT profile_id, owner_discord_id, default_channel_id, notify_channel_id,
                    long_work_threshold_secs, github_username, github_channel_id, github_etag, updated_at
             FROM profiles WHERE profile_id = ?1",
            params![profile_id],
            Self::row_to_profile,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn get_profile_by_owner(&self, owner_discord_id: u64) -> Result<Option<ProfileRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT profile_id, owner_discord_id, default_channel_id, notify_channel_id,
                    long_work_threshold_secs, github_username, github_channel_id, github_etag, updated_at
             FROM profiles WHERE owner_discord_id = ?1",
            params![owner_discord_id as i64],
            Self::row_to_profile,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_profiles(&self) -> Result<Vec<ProfileRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT profile_id, owner_discord_id, default_channel_id, notify_channel_id,
                    long_work_threshold_secs, github_username, github_channel_id, github_etag, updated_at
             FROM profiles ORDER BY profile_id",
        )?;
        let rows = stmt
            .query_map([], Self::row_to_profile)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn find_profile_by_token_hash(&self, token_hash: &str) -> Result<Option<ProfileRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT profile_id, owner_discord_id, default_channel_id, notify_channel_id,
                    long_work_threshold_secs, github_username, github_channel_id, github_etag, updated_at
             FROM profiles WHERE mcp_token_hash = ?1",
            params![token_hash],
            Self::row_to_profile,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn update_profile_channels(
        &self,
        profile_id: &str,
        default_channel_id: Option<u64>,
        notify_channel_id: Option<u64>,
        long_work_threshold_secs: Option<u64>,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE profiles SET
                default_channel_id = COALESCE(?2, default_channel_id),
                notify_channel_id = COALESCE(?3, notify_channel_id),
                long_work_threshold_secs = COALESCE(?4, long_work_threshold_secs),
                updated_at = ?5
             WHERE profile_id = ?1",
            params![
                profile_id,
                default_channel_id.map(|v| v as i64),
                notify_channel_id.map(|v| v as i64),
                long_work_threshold_secs.map(|v| v as i64),
                now
            ],
        )?;
        Ok(())
    }

    pub fn update_github_settings(
        &self,
        profile_id: &str,
        username: Option<&str>,
        channel_id: Option<u64>,
        etag: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE profiles SET
                github_username = COALESCE(?2, github_username),
                github_channel_id = COALESCE(?3, github_channel_id),
                github_etag = COALESCE(?4, github_etag),
                updated_at = ?5
             WHERE profile_id = ?1",
            params![
                profile_id,
                username,
                channel_id.map(|v| v as i64),
                etag,
                now
            ],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_grant(
        &self,
        profile_id: &str,
        grantee_discord_id: u64,
        label: &str,
        can_read_context: bool,
        can_send_messages: bool,
        can_queue_actions: bool,
        allowed_projects: &[String],
        allowed_tools: &[String],
        max_per_hour: i64,
        max_per_day: i64,
        max_total: Option<i64>,
        expires_at: Option<i64>,
        issue_token: bool,
    ) -> Result<(AccessGrantRecord, Option<String>)> {
        let now = Utc::now().timestamp();
        let projects_json = serde_json::to_string(allowed_projects)?;
        let tools_json = serde_json::to_string(allowed_tools)?;
        let plaintext = if issue_token {
            Some(generate_secret_token("agg"))
        } else {
            None
        };
        let token_hash = plaintext.as_deref().map(hash_token);

        let conn = self.conn.lock().unwrap();
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT grant_id FROM access_grants WHERE profile_id = ?1 AND grantee_discord_id = ?2",
                params![profile_id, grantee_discord_id as i64],
                |r| r.get(0),
            )
            .optional()?;

        let grant_id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        conn.execute(
            "INSERT INTO access_grants (
                grant_id, profile_id, grantee_discord_id, label, guest_token_hash,
                can_read_context, can_send_messages, can_queue_actions,
                allowed_projects_json, allowed_tools_json,
                max_per_hour, max_per_day, max_total, expires_at, enabled, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 1, ?15)
             ON CONFLICT(profile_id, grantee_discord_id) DO UPDATE SET
                label = excluded.label,
                guest_token_hash = COALESCE(excluded.guest_token_hash, access_grants.guest_token_hash),
                can_read_context = excluded.can_read_context,
                can_send_messages = excluded.can_send_messages,
                can_queue_actions = excluded.can_queue_actions,
                allowed_projects_json = excluded.allowed_projects_json,
                allowed_tools_json = excluded.allowed_tools_json,
                max_per_hour = excluded.max_per_hour,
                max_per_day = excluded.max_per_day,
                max_total = excluded.max_total,
                expires_at = excluded.expires_at,
                enabled = 1",
            params![
                grant_id,
                profile_id,
                grantee_discord_id as i64,
                label,
                token_hash,
                can_read_context as i64,
                can_send_messages as i64,
                can_queue_actions as i64,
                projects_json,
                tools_json,
                max_per_hour,
                max_per_day,
                max_total,
                expires_at,
                now
            ],
        )?;
        drop(conn);
        let grant = self
            .get_grant_by_users(profile_id, grantee_discord_id)?
            .context("Grant disappeared after upsert")?;
        Ok((grant, plaintext))
    }

    pub fn revoke_grant(&self, profile_id: &str, grantee_discord_id: u64) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "UPDATE access_grants SET enabled = 0, guest_token_hash = NULL
             WHERE profile_id = ?1 AND grantee_discord_id = ?2",
            params![profile_id, grantee_discord_id as i64],
        )?;
        Ok(rows > 0)
    }

    pub fn get_grant_by_users(
        &self,
        profile_id: &str,
        grantee_discord_id: u64,
    ) -> Result<Option<AccessGrantRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT grant_id, profile_id, grantee_discord_id, label,
                    can_read_context, can_send_messages, can_queue_actions,
                    allowed_projects_json, allowed_tools_json,
                    max_per_hour, max_per_day, max_total, expires_at, enabled, created_at
             FROM access_grants WHERE profile_id = ?1 AND grantee_discord_id = ?2",
            params![profile_id, grantee_discord_id as i64],
            Self::row_to_grant,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn find_grant_by_token_hash(&self, token_hash: &str) -> Result<Option<AccessGrantRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT grant_id, profile_id, grantee_discord_id, label,
                    can_read_context, can_send_messages, can_queue_actions,
                    allowed_projects_json, allowed_tools_json,
                    max_per_hour, max_per_day, max_total, expires_at, enabled, created_at
             FROM access_grants WHERE guest_token_hash = ?1",
            params![token_hash],
            Self::row_to_grant,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn find_active_grants_for_discord_user(
        &self,
        grantee_discord_id: u64,
    ) -> Result<Vec<AccessGrantRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT grant_id, profile_id, grantee_discord_id, label,
                    can_read_context, can_send_messages, can_queue_actions,
                    allowed_projects_json, allowed_tools_json,
                    max_per_hour, max_per_day, max_total, expires_at, enabled, created_at
             FROM access_grants WHERE grantee_discord_id = ?1 AND enabled = 1 ORDER BY created_at",
        )?;
        let rows = stmt
            .query_map(params![grantee_discord_id as i64], Self::row_to_grant)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn list_grants_for_profile(&self, profile_id: &str) -> Result<Vec<AccessGrantRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT grant_id, profile_id, grantee_discord_id, label,
                    can_read_context, can_send_messages, can_queue_actions,
                    allowed_projects_json, allowed_tools_json,
                    max_per_hour, max_per_day, max_total, expires_at, enabled, created_at
             FROM access_grants WHERE profile_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![profile_id], Self::row_to_grant)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_grant_usage(&self, grant_id: &str) -> Result<UsageSummary> {
        let now = Utc::now().timestamp();
        let hour_ago = now - 3600;
        let day_ago = now - 86400;
        let conn = self.conn.lock().unwrap();
        let used_hour: i64 = conn.query_row(
            "SELECT COUNT(*) FROM usage_logs WHERE grant_id = ?1 AND allowed = 1 AND created_at >= ?2",
            params![grant_id, hour_ago],
            |r| r.get(0),
        )?;
        let used_day: i64 = conn.query_row(
            "SELECT COUNT(*) FROM usage_logs WHERE grant_id = ?1 AND allowed = 1 AND created_at >= ?2",
            params![grant_id, day_ago],
            |r| r.get(0),
        )?;
        let used_total: i64 = conn.query_row(
            "SELECT COUNT(*) FROM usage_logs WHERE grant_id = ?1 AND allowed = 1",
            params![grant_id],
            |r| r.get(0),
        )?;
        Ok(UsageSummary {
            used_hour,
            used_day,
            used_total,
        })
    }

    pub fn record_usage(
        &self,
        profile_id: &str,
        actor_discord_id: u64,
        grant_id: Option<&str>,
        action_type: &str,
        allowed: bool,
        reason: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO usage_logs (profile_id, actor_discord_id, grant_id, action_type, allowed, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                profile_id,
                actor_discord_id as i64,
                grant_id,
                action_type,
                allowed as i64,
                reason,
                now
            ],
        )?;
        Ok(())
    }

    pub fn upsert_channel_binding(
        &self,
        channel_id: u64,
        profile_id: &str,
        project_id: &str,
        chat_id: Option<&str>,
        chat_title: Option<&str>,
    ) -> Result<ChannelBinding> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO channel_bindings (channel_id, profile_id, project_id, chat_id, chat_title, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(channel_id) DO UPDATE SET
                profile_id = excluded.profile_id,
                project_id = excluded.project_id,
                chat_id = COALESCE(excluded.chat_id, channel_bindings.chat_id),
                chat_title = COALESCE(excluded.chat_title, channel_bindings.chat_title),
                updated_at = excluded.updated_at",
            params![channel_id as i64, profile_id, project_id, chat_id, chat_title, now],
        )?;
        drop(conn);
        self.get_channel_binding(channel_id)?
            .context("Binding disappeared")
    }

    pub fn set_binding_chat(
        &self,
        channel_id: u64,
        chat_id: Option<&str>,
        chat_title: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE channel_bindings SET chat_id = ?2, chat_title = ?3, updated_at = ?4 WHERE channel_id = ?1",
            params![channel_id as i64, chat_id, chat_title, now],
        )?;
        Ok(())
    }

    pub fn get_channel_binding(&self, channel_id: u64) -> Result<Option<ChannelBinding>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT channel_id, profile_id, project_id, chat_id, chat_title, updated_at
             FROM channel_bindings WHERE channel_id = ?1",
            params![channel_id as i64],
            |r| {
                Ok(ChannelBinding {
                    channel_id: r.get::<_, i64>(0)? as u64,
                    profile_id: r.get(1)?,
                    project_id: r.get(2)?,
                    chat_id: r.get(3)?,
                    chat_title: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_task(
        &self,
        profile_id: &str,
        project_id: &str,
        chat_id: Option<&str>,
        requested_by_discord_id: u64,
        grant_id: Option<&str>,
        channel_id: u64,
        message_id: u64,
        thread_id: Option<u64>,
        prompt: &str,
        conversation_id: Option<&str>,
    ) -> Result<TaskRecord> {
        let task_id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO tasks (
                task_id, profile_id, project_id, chat_id, requested_by_discord_id, grant_id,
                channel_id, message_id, thread_id, prompt, status, conversation_id, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pending', ?11, ?12, ?12)",
            params![
                task_id,
                profile_id,
                project_id,
                chat_id,
                requested_by_discord_id as i64,
                grant_id,
                channel_id as i64,
                message_id as i64,
                thread_id.map(|v| v as i64),
                prompt,
                conversation_id,
                now
            ],
        )?;
        drop(conn);
        self.get_task(&task_id)?.context("Task missing after insert")
    }

    pub fn get_task(&self, task_id: &str) -> Result<Option<TaskRecord>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT task_id, profile_id, project_id, chat_id, requested_by_discord_id, grant_id,
                    channel_id, message_id, thread_id, prompt, status, conversation_id,
                    result_summary, created_at, updated_at
             FROM tasks WHERE task_id = ?1",
            params![task_id],
            Self::row_to_task,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_tasks(&self, profile_id: &str, status_filter: Option<&str>, limit: usize) -> Result<Vec<TaskRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut tasks = Vec::new();
        if let Some(st) = status_filter {
            let mut stmt = conn.prepare(
                "SELECT task_id, profile_id, project_id, chat_id, requested_by_discord_id, grant_id,
                        channel_id, message_id, thread_id, prompt, status, conversation_id,
                        result_summary, created_at, updated_at
                 FROM tasks WHERE profile_id = ?1 AND status = ?2 ORDER BY created_at DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![profile_id, st, limit as i64], Self::row_to_task)?;
            for r in rows {
                tasks.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT task_id, profile_id, project_id, chat_id, requested_by_discord_id, grant_id,
                        channel_id, message_id, thread_id, prompt, status, conversation_id,
                        result_summary, created_at, updated_at
                 FROM tasks WHERE profile_id = ?1 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![profile_id, limit as i64], Self::row_to_task)?;
            for r in rows {
                tasks.push(r?);
            }
        }
        Ok(tasks)
    }

    pub fn update_task_status(
        &self,
        task_id: &str,
        status: &str,
        conversation_id: Option<&str>,
        result_summary: Option<&str>,
    ) -> Result<Option<TaskRecord>> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE tasks SET
                status = ?2,
                conversation_id = COALESCE(?3, conversation_id),
                result_summary = COALESCE(?4, result_summary),
                updated_at = ?5
             WHERE task_id = ?1",
            params![task_id, status, conversation_id, result_summary, now],
        )?;
        drop(conn);
        self.get_task(task_id)
    }

    pub fn update_task_thread(&self, task_id: &str, thread_id: u64) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE tasks SET thread_id = ?2, updated_at = ?3 WHERE task_id = ?1",
            params![task_id, thread_id as i64, now],
        )?;
        Ok(())
    }

    pub fn has_seen_commit(&self, profile_id: &str, repo: &str, sha: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM seen_commits WHERE profile_id = ?1 AND repo = ?2 AND sha = ?3",
                params![profile_id, repo, sha],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    pub fn mark_commit_seen(
        &self,
        profile_id: &str,
        repo: &str,
        sha: &str,
        message: &str,
        author: &str,
        url: &str,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO seen_commits (profile_id, repo, sha, message, author, url, posted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![profile_id, repo, sha, message, author, url, now],
        )?;
        Ok(())
    }

    pub fn list_recent_commits(&self, profile_id: &str, limit: usize) -> Result<Vec<CommitRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT profile_id, repo, sha, message, author, url, posted_at
             FROM seen_commits WHERE profile_id = ?1 ORDER BY posted_at DESC LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![profile_id, limit as i64], |r| {
                Ok(CommitRecord {
                    profile_id: r.get(0)?,
                    repo: r.get(1)?,
                    sha: r.get(2)?,
                    message: r.get(3)?,
                    author: r.get(4)?,
                    url: r.get(5)?,
                    posted_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn row_to_profile(r: &rusqlite::Row) -> rusqlite::Result<ProfileRecord> {
        Ok(ProfileRecord {
            profile_id: r.get(0)?,
            owner_discord_id: r.get::<_, i64>(1)? as u64,
            default_channel_id: r.get::<_, Option<i64>>(2)?.map(|v| v as u64),
            notify_channel_id: r.get::<_, Option<i64>>(3)?.map(|v| v as u64),
            long_work_threshold_secs: r.get::<_, i64>(4)? as u64,
            github_username: r.get(5)?,
            github_channel_id: r.get::<_, Option<i64>>(6)?.map(|v| v as u64),
            github_etag: r.get(7)?,
            updated_at: r.get(8)?,
        })
    }

    fn row_to_grant(r: &rusqlite::Row) -> rusqlite::Result<AccessGrantRecord> {
        let proj_str: String = r.get(7)?;
        let tools_str: String = r.get(8)?;
        let allowed_projects: Vec<String> = serde_json::from_str(&proj_str).unwrap_or_default();
        let allowed_tools: Vec<String> = serde_json::from_str(&tools_str).unwrap_or_default();
        Ok(AccessGrantRecord {
            grant_id: r.get(0)?,
            profile_id: r.get(1)?,
            grantee_discord_id: r.get::<_, i64>(2)? as u64,
            label: r.get(3)?,
            can_read_context: r.get::<_, i64>(4)? != 0,
            can_send_messages: r.get::<_, i64>(5)? != 0,
            can_queue_actions: r.get::<_, i64>(6)? != 0,
            allowed_projects,
            allowed_tools,
            max_per_hour: r.get(9)?,
            max_per_day: r.get(10)?,
            max_total: r.get(11)?,
            expires_at: r.get(12)?,
            enabled: r.get::<_, i64>(13)? != 0,
            created_at: r.get(14)?,
        })
    }

    fn row_to_task(r: &rusqlite::Row) -> rusqlite::Result<TaskRecord> {
        Ok(TaskRecord {
            task_id: r.get(0)?,
            profile_id: r.get(1)?,
            project_id: r.get(2)?,
            chat_id: r.get(3)?,
            requested_by_discord_id: r.get::<_, i64>(4)? as u64,
            grant_id: r.get(5)?,
            channel_id: r.get::<_, i64>(6)? as u64,
            message_id: r.get::<_, i64>(7)? as u64,
            thread_id: r.get::<_, Option<i64>>(8)?.map(|v| v as u64),
            prompt: r.get(9)?,
            status: r.get(10)?,
            conversation_id: r.get(11)?,
            result_summary: r.get(12)?,
            created_at: r.get(13)?,
            updated_at: r.get(14)?,
        })
    }
}
