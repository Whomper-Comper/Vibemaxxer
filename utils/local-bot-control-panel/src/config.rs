use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const DEFAULT_CONFIG_FILE: &str = "bot-panel-config.json";
pub const LIBRARY_MANIFEST_FILE: &str = "library.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BotTarget {
    #[default]
    LocalWindows,
    RemoteOracle,
}

impl BotTarget {
    pub fn label(&self) -> &'static str {
        match self {
            Self::LocalWindows => "Local Windows",
            Self::RemoteOracle => "Oracle VM (SSH)",
        }
    }

    pub fn short_badge(&self) -> &'static str {
        match self {
            Self::LocalWindows => "LOCAL",
            Self::RemoteOracle => "SSH",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LocalRuntime {
    #[default]
    Auto,
    Ant,
    NodeNpm,
    NodePnpm,
    Python,
    RustCargo,
    Custom,
}

impl LocalRuntime {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Auto => "Auto-detect",
            Self::Ant => "ANT (ant)",
            Self::NodeNpm => "Node.js (npm)",
            Self::NodePnpm => "Node.js (pnpm)",
            Self::Python => "Python",
            Self::RustCargo => "Rust (cargo)",
            Self::Custom => "Custom Command",
        }
    }

    pub const ALL: &'static [LocalRuntime] = &[
        Self::Auto,
        Self::Ant,
        Self::NodeNpm,
        Self::NodePnpm,
        Self::Python,
        Self::RustCargo,
        Self::Custom,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: String,
    #[serde(default = "default_user")]
    pub user: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub token: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: default_port(),
            user: default_user(),
            key: String::new(),
            token: String::new(),
        }
    }
}

impl ServerConfig {
    pub fn sanitize_paths(&mut self) {
        self.key = strip_windows_quotes(&self.key);
        self.host = self.host.trim().to_string();
        self.port = if self.port.trim().is_empty() {
            default_port()
        } else {
            self.port.trim().to_string()
        };
        self.user = if self.user.trim().is_empty() {
            default_user()
        } else {
            self.user.trim().to_string()
        };
    }

    pub fn mask_values(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.token.is_empty() {
            out.push(self.token.clone());
            out.push(percent_encode_token(&self.token));
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_remote_for_legacy")]
    pub target: BotTarget,
    #[serde(default = "default_true")]
    pub managed: bool,
    #[serde(default)]
    pub repo: String,
    #[serde(default = "default_branch")]
    pub branch: String,

    // Local Windows fields
    #[serde(default)]
    pub local_dir: String,
    #[serde(default)]
    pub runtime: LocalRuntime,
    #[serde(default)]
    pub start_cmd: String,
    #[serde(default)]
    pub start_args: String,
    #[serde(default)]
    pub env_file: String,
    #[serde(default)]
    pub library_entry_id: String,

    // Remote Oracle VM fields (compatible with OracleDiscordBotControlPanel v2)
    #[serde(default)]
    pub dir: String,
    #[serde(default)]
    pub app: String,
    #[serde(default = "default_build_cmd")]
    pub build_cmd: String,
    #[serde(default)]
    pub cmd_sync_cmd: String,
    #[serde(default)]
    pub local_env: String,
    #[serde(default)]
    pub local_bot: String,
    #[serde(default)]
    pub entry_file: String,
}

impl BotProfile {
    pub fn sanitize_paths(&mut self) {
        self.local_dir = strip_windows_quotes(&self.local_dir);
        self.env_file = strip_windows_quotes(&self.env_file);
        self.local_env = strip_windows_quotes(&self.local_env);
        self.local_bot = strip_windows_quotes(&self.local_bot);
        self.name = self.name.trim().to_string();
        self.repo = self.repo.trim().to_string();
        self.branch = if self.branch.trim().is_empty() {
            default_branch()
        } else {
            self.branch.trim().to_string()
        };
        self.dir = self.dir.trim().to_string();
        self.app = self.app.trim().to_string();
        self.entry_file = self.entry_file.trim().to_string();
    }

    pub fn resolved_local_dir(&self) -> PathBuf {
        expand_windows_env_vars(&self.local_dir)
    }

    pub fn resolved_local_env(&self) -> PathBuf {
        if !self.env_file.trim().is_empty() {
            expand_windows_env_vars(&self.env_file)
        } else if !self.local_env.trim().is_empty() {
            expand_windows_env_vars(&self.local_env)
        } else {
            self.resolved_local_dir().join(".env")
        }
    }

    pub fn subtitle(&self) -> String {
        match self.target {
            BotTarget::LocalWindows => {
                let dir = if self.local_dir.is_empty() {
                    "(set local folder)"
                } else {
                    self.local_dir.as_str()
                };
                format!("LOCAL · {} · {}", self.runtime.label(), dir)
            }
            BotTarget::RemoteOracle => {
                format!("SSH · PM2: {} · {}", self.app, self.dir)
            }
        }
    }

    pub fn confirm_token(&self) -> String {
        match self.target {
            BotTarget::RemoteOracle if !self.app.is_empty() => self.app.clone(),
            _ => self.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotStore {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub active_bot_id: String,
    #[serde(default)]
    pub bots: Vec<BotProfile>,
}

impl Default for BotStore {
    fn default() -> Self {
        Self {
            version: 3,
            server: ServerConfig::default(),
            active_bot_id: String::new(),
            bots: Vec::new(),
        }
    }
}

impl BotStore {
    pub fn load_or_init(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config at {}", path.display()))?;
        let val: Value = serde_json::from_str(raw.trim_start_matches('\u{FEFF}'))
            .with_context(|| format!("Failed to parse JSON in {}", path.display()))?;
        Self::from_json_value(val)
    }

    /// Normalizes v1 (flat), v2 (Oracle panel), and v3 (dual-mode) configs losslessly.
    pub fn from_json_value(val: Value) -> Result<Self> {
        let ver = val.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
        if (ver == 2 || ver == 3) && val.get("bots").and_then(|v| v.as_array()).is_some() {
            let mut store: BotStore = serde_json::from_value(val)
                .context("Failed to deserialize bot panel store")?;
            store.version = 3;
            store.server.sanitize_paths();
            for bot in &mut store.bots {
                bot.sanitize_paths();
            }
            if !store.active_bot_id.is_empty()
                && !store.bots.iter().any(|b| b.id == store.active_bot_id)
            {
                store.active_bot_id = store.bots.first().map(|b| b.id.clone()).unwrap_or_default();
            }
            return Ok(store);
        }

        // Legacy v1 flat format migration
        let s = |k: &str, fallback: &str| -> String {
            val.get(k)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| fallback.to_string())
        };
        let mut server = ServerConfig {
            host: s("host", ""),
            port: s("port", "22"),
            user: s("user", "opc"),
            key: s("key", ""),
            token: s("token", ""),
        };
        server.sanitize_paths();

        let mut legacy = BotProfile {
            id: "legacy".to_string(),
            name: s("name", "My bot"),
            target: BotTarget::RemoteOracle,
            managed: false,
            repo: s("repo", ""),
            branch: s("branch", "main"),
            local_dir: String::new(),
            runtime: LocalRuntime::Auto,
            start_cmd: String::new(),
            start_args: String::new(),
            env_file: String::new(),
            library_entry_id: String::new(),
            dir: s("dir", "/home/opc/bots/my-bot"),
            app: s("app", "my-bot"),
            build_cmd: s("buildCmd", "npm run build --if-present"),
            cmd_sync_cmd: s("cmdSyncCmd", ""),
            local_env: s("localEnv", ""),
            local_bot: s("localBot", ""),
            entry_file: String::new(),
        };
        legacy.sanitize_paths();

        Ok(Self {
            version: 3,
            server,
            active_bot_id: "legacy".to_string(),
            bots: vec![legacy],
        })
    }

    pub fn save_atomic(&mut self, path: &Path) -> Result<()> {
        self.version = 3;
        self.server.sanitize_paths();
        for bot in &mut self.bots {
            bot.sanitize_paths();
        }
        self.validate()?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory {}", parent.display()))?;
        }

        // One-time pre-migration backup if file exists and backup does not
        let bak_path = PathBuf::from(format!("{}.pre-v3.bak", path.display()));
        if path.is_file() && !bak_path.exists() {
            let _ = fs::copy(path, &bak_path);
        }

        let json = serde_json::to_string_pretty(self).context("Failed to serialize config")?;
        let tmp = PathBuf::from(format!("{}.tmp", path.display()));
        fs::write(&tmp, format!("{json}\n"))
            .with_context(|| format!("Failed to write temp config {}", tmp.display()))?;
        fs::rename(&tmp, path).with_context(|| {
            format!(
                "Failed to replace {} with {}",
                path.display(),
                tmp.display()
            )
        })?;
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        let mut remote_apps = HashSet::new();
        let mut remote_dirs: Vec<String> = Vec::new();
        let mut local_dirs: Vec<String> = Vec::new();
        let mut ids = HashSet::new();

        for bot in &self.bots {
            if bot.id.trim().is_empty() || !ids.insert(bot.id.clone()) {
                bail!("Duplicate or empty bot profile ID '{}'", bot.id);
            }
            if bot.name.trim().is_empty() {
                bail!("Every bot profile requires a non-empty display name.");
            }
            match bot.target {
                BotTarget::RemoteOracle => {
                    if !is_valid_pm2_name(&bot.app) {
                        bail!(
                            "Remote bot '{}' needs a non-numeric PM2 app name containing letters, numbers, hyphens, or underscores (not 'all').",
                            bot.name
                        );
                    }
                    let clean_dir = normalize_posix_dir(&bot.dir)?;
                    if !remote_apps.insert(bot.app.clone()) {
                        bail!("Duplicate remote PM2 app name '{}'.", bot.app);
                    }
                    if remote_dirs.iter().any(|d| {
                        d == &clean_dir
                            || d.starts_with(&format!("{clean_dir}/"))
                            || clean_dir.starts_with(&format!("{d}/"))
                    }) {
                        bail!(
                            "Remote bot '{}' install folder '{}' overlaps another saved remote bot.",
                            bot.name,
                            bot.dir
                        );
                    }
                    remote_dirs.push(clean_dir);
                }
                BotTarget::LocalWindows => {
                    if !bot.local_dir.trim().is_empty() {
                        let norm = normalize_windows_dir_key(&bot.local_dir);
                        if local_dirs.iter().any(|d| d == &norm) {
                            bail!(
                                "Two local bots point to the exact same folder '{}'.",
                                bot.local_dir
                            );
                        }
                        local_dirs.push(norm);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn active_bot(&self) -> Option<&BotProfile> {
        self.bots.iter().find(|b| b.id == self.active_bot_id)
    }

    pub fn active_bot_mut(&mut self) -> Option<&mut BotProfile> {
        let id = self.active_bot_id.clone();
        self.bots.iter_mut().find(|b| b.id == id)
    }

    pub fn select(&mut self, id: &str) -> Result<()> {
        if !self.bots.iter().any(|b| b.id == id) {
            bail!("Unknown bot profile '{id}'.");
        }
        self.active_bot_id = id.to_string();
        Ok(())
    }

    pub fn add_local(
        &mut self,
        name: &str,
        local_dir: &str,
        repo: &str,
        runtime: LocalRuntime,
        start_cmd: &str,
        start_args: &str,
        cmd_sync_cmd: &str,
        library_entry_id: &str,
    ) -> Result<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            bail!("Enter a bot name.");
        }
        let id = Uuid::new_v4().to_string();
        let mut bot = BotProfile {
            id: id.clone(),
            name: trimmed.to_string(),
            target: BotTarget::LocalWindows,
            managed: true,
            repo: repo.trim().to_string(),
            branch: default_branch(),
            local_dir: strip_windows_quotes(local_dir),
            runtime,
            start_cmd: start_cmd.trim().to_string(),
            start_args: start_args.trim().to_string(),
            env_file: String::new(),
            library_entry_id: library_entry_id.trim().to_string(),
            dir: String::new(),
            app: String::new(),
            build_cmd: default_build_cmd(),
            cmd_sync_cmd: cmd_sync_cmd.trim().to_string(),
            local_env: String::new(),
            local_bot: String::new(),
            entry_file: String::new(),
        };
        bot.sanitize_paths();
        let mut next = self.clone();
        next.bots.push(bot);
        next.active_bot_id = id.clone();
        next.validate()?;
        *self = next;
        Ok(id)
    }

    pub fn add_remote(&mut self, name: &str, repo: &str, entry_file: &str) -> Result<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            bail!("Enter a bot name.");
        }
        let base_slug = slugify_pm2(trimmed);
        let home = if self.server.user == "root" {
            "/root".to_string()
        } else {
            let u = if self.server.user.is_empty() {
                "opc"
            } else {
                self.server.user.as_str()
            };
            format!("/home/{u}")
        };
        let mut slug = base_slug.clone();
        let mut n = 2usize;
        while self.bots.iter().any(|b| {
            b.target == BotTarget::RemoteOracle
                && (b.app == slug || b.dir == format!("{home}/bots/{slug}"))
        }) {
            slug = format!("{base_slug}-{n}");
            n += 1;
        }
        let id = Uuid::new_v4().to_string();
        let bot = BotProfile {
            id: id.clone(),
            name: trimmed.to_string(),
            target: BotTarget::RemoteOracle,
            managed: true,
            repo: repo.trim().to_string(),
            branch: default_branch(),
            local_dir: String::new(),
            runtime: LocalRuntime::Auto,
            start_cmd: String::new(),
            start_args: String::new(),
            env_file: String::new(),
            library_entry_id: String::new(),
            dir: format!("{home}/bots/{slug}"),
            app: slug,
            build_cmd: default_build_cmd(),
            cmd_sync_cmd: String::new(),
            local_env: String::new(),
            local_bot: String::new(),
            entry_file: entry_file.trim().to_string(),
        };
        let mut next = self.clone();
        next.bots.push(bot);
        next.active_bot_id = id.clone();
        next.validate()?;
        *self = next;
        Ok(id)
    }

    pub fn duplicate(
        &mut self,
        source_id: &str,
        new_name: &str,
        repo_override: Option<&str>,
        entry_override: Option<&str>,
    ) -> Result<String> {
        let source = self
            .bots
            .iter()
            .find(|b| b.id == source_id)
            .cloned()
            .context("Unknown source bot profile")?;
        let repo = repo_override.unwrap_or(&source.repo);
        let entry = entry_override.unwrap_or(&source.entry_file);

        let new_id = match source.target {
            BotTarget::RemoteOracle => self.add_remote(new_name, repo, entry)?,
            BotTarget::LocalWindows => self.add_local(
                new_name,
                "",
                repo,
                source.runtime,
                &source.start_cmd,
                &source.start_args,
                &source.cmd_sync_cmd,
                "",
            )?,
        };
        if let Some(created) = self.bots.iter_mut().find(|b| b.id == new_id) {
            created.branch = source.branch;
            created.build_cmd = source.build_cmd;
            created.cmd_sync_cmd = source.cmd_sync_cmd;
            created.entry_file = entry.trim().to_string();
        }
        self.validate()?;
        Ok(new_id)
    }

    pub fn remove_profile(&mut self, id: &str) -> Result<()> {
        if !self.bots.iter().any(|b| b.id == id) {
            bail!("Unknown bot profile.");
        }
        self.bots.retain(|b| b.id != id);
        if self.active_bot_id == id {
            self.active_bot_id = self.bots.first().map(|b| b.id.clone()).unwrap_or_default();
        }
        self.validate()
    }

    pub fn removal_revision(&self, id: &str) -> Option<String> {
        let bot = self.bots.iter().find(|b| b.id == id)?;
        let payload = serde_json::json!({
            "server": self.server,
            "bot": bot,
        });
        let bytes = serde_json::to_vec(&payload).ok()?;
        let digest = Sha256::digest(&bytes);
        Some(format!("{:x}", digest))
    }

    /// Switches a bot between `LocalWindows` and `RemoteOracle`, auto-populating required PM2/Linux
    /// defaults on first switch to Oracle SSH while preserving all existing fields.
    pub fn switch_bot_target(&mut self, id: &str, new_target: BotTarget) -> Result<()> {
        let home = if self.server.user == "root" {
            "/root".to_string()
        } else {
            let u = if self.server.user.is_empty() {
                "opc"
            } else {
                self.server.user.as_str()
            };
            format!("/home/{u}")
        };

        let existing_apps: HashSet<String> = self
            .bots
            .iter()
            .filter(|b| b.id != id && b.target == BotTarget::RemoteOracle && !b.app.is_empty())
            .map(|b| b.app.clone())
            .collect();
        let existing_dirs: HashSet<String> = self
            .bots
            .iter()
            .filter(|b| b.id != id && b.target == BotTarget::RemoteOracle && !b.dir.is_empty())
            .map(|b| b.dir.clone())
            .collect();

        let bot = self
            .bots
            .iter_mut()
            .find(|b| b.id == id)
            .context("Unknown bot profile")?;

        if bot.target == new_target {
            return Ok(());
        }
        bot.target = new_target;

        if new_target == BotTarget::RemoteOracle {
            if bot.app.trim().is_empty() || !is_valid_pm2_name(&bot.app) {
                let base = slugify_pm2(&bot.name);
                let mut slug = base.clone();
                let mut n = 2usize;
                while existing_apps.contains(&slug)
                    || existing_dirs.contains(&format!("{home}/bots/{slug}"))
                {
                    slug = format!("{base}-{n}");
                    n += 1;
                }
                bot.app = slug.clone();
                if bot.dir.trim().is_empty() {
                    bot.dir = format!("{home}/bots/{slug}");
                }
            } else if bot.dir.trim().is_empty() {
                bot.dir = format!("{home}/bots/{}", bot.app);
            }
        }

        self.validate()
    }

    /// Merges bots and server settings from an existing OracleDiscordBotControlPanel `config.json`.
    pub fn import_from_oracle_config(&mut self, path: &Path) -> Result<usize> {
        let imported = Self::load_or_init(path)?;
        if self.server.host.trim().is_empty() && !imported.server.host.trim().is_empty() {
            self.server.host = imported.server.host.clone();
        }
        if !imported.server.port.trim().is_empty()
            && (self.server.port.trim().is_empty() || self.server.port == "22")
        {
            self.server.port = imported.server.port.clone();
        }
        if !imported.server.user.trim().is_empty()
            && (self.server.user.trim().is_empty() || self.server.user == "opc")
        {
            self.server.user = imported.server.user.clone();
        }
        if self.server.key.trim().is_empty() && !imported.server.key.trim().is_empty() {
            self.server.key = imported.server.key.clone();
        }
        if self.server.token.trim().is_empty() && !imported.server.token.trim().is_empty() {
            self.server.token = imported.server.token.clone();
        }
        self.server.sanitize_paths();

        let mut added = 0usize;
        for mut bot in imported.bots {
            bot.target = BotTarget::RemoteOracle;
            let exists = self.bots.iter().any(|existing| {
                existing.id == bot.id
                    || (existing.target == BotTarget::RemoteOracle
                        && existing.app == bot.app
                        && !bot.app.is_empty())
            });
            if exists {
                continue;
            }
            if self.bots.iter().any(|e| e.id == bot.id) {
                bot.id = Uuid::new_v4().to_string();
            }
            self.bots.push(bot);
            added += 1;
        }
        if self.active_bot_id.is_empty()
            && let Some(first) = self.bots.first()
        {
            self.active_bot_id = first.id.clone();
        }
        self.validate()?;
        Ok(added)
    }

    /// Imports runnable Discord bot entries from Antigravity Library's `library.json`.
    pub fn import_from_library_manifest(
        &mut self,
        manifest_path: &Path,
        root_dir: &Path,
    ) -> Result<usize> {
        let raw = fs::read_to_string(manifest_path)
            .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
        let val: Value = serde_json::from_str(&raw)
            .with_context(|| format!("Failed to parse {}", manifest_path.display()))?;
        let entries = val
            .get("entries")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut added = 0usize;
        for entry in entries {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let group = entry.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let rel = entry
                .get("relative_path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let runtime_str = entry
                .get("runtime")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let archived = entry
                .get("archived")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let missing = entry
                .get("missing")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let tags: Vec<String> = entry
                .get("tags")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| t.as_str().map(|s| s.to_ascii_lowercase()))
                        .collect()
                })
                .unwrap_or_default();

            if archived || missing || id.is_empty() || rel.is_empty() {
                continue;
            }
            // Skip browser extensions, legacy deprecated bots, and the control panel itself
            let rt_lc = runtime_str.to_ascii_lowercase();
            let name_lc = name.to_ascii_lowercase();
            if rt_lc.contains("extension")
                || tags.iter().any(|t| t == "extension" || t == "dashboard")
                || id.ends_with("bot-control-panel")
                || id.contains("legacy")
                || name_lc.contains("legacy")
            {
                continue;
            }

            let is_discord_bot = group == "discord"
                || tags.iter().any(|t| t == "discord" || t == "bot")
                || name.to_ascii_lowercase().contains("discord bot");
            if !is_discord_bot {
                continue;
            }

            let full_dir = root_dir.join(rel);
            let norm_new = normalize_windows_dir_key(&full_dir.to_string_lossy());
            let already = self.bots.iter().any(|b| {
                b.library_entry_id == id
                    || (b.target == BotTarget::LocalWindows
                        && !b.local_dir.is_empty()
                        && normalize_windows_dir_key(&b.local_dir) == norm_new)
            });
            if already {
                continue;
            }

            // Inspect launch profiles for start command & slash command sync script
            let profiles = entry
                .get("profiles")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let default_idx = entry
                .get("default_profile")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;

            let mut start_cmd = String::new();
            let mut start_args = String::new();
            let mut cmd_sync_cmd = String::new();

            if let Some(p) = profiles.get(default_idx).or_else(|| profiles.first()) {
                let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("console");
                if mode != "open_folder" {
                    start_cmd = p
                        .get("command")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    start_args = p
                        .get("args")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str())
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                }
            }

            for p in &profiles {
                let pname = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if pname.contains("command") || pname.contains("deploy") || pname.contains("slash")
                {
                    let c = p.get("command").and_then(|v| v.as_str()).unwrap_or("");
                    let a = p
                        .get("args")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str())
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    if !c.is_empty() {
                        cmd_sync_cmd = if a.is_empty() {
                            c.to_string()
                        } else {
                            format!("{c} {a}")
                        };
                        break;
                    }
                }
            }

            // If a wrapper repo (like Discord-Antigravity-MCP) hosts its Rust crate in `discord-bot/`,
            // point the Bot Panel directly at `discord-bot/` unless an explicit non-default startCmd is set.
            let mut effective_dir = full_dir.clone();
            let mut runtime = if full_dir.join("ant.lock").is_file() || rt_lc.contains("ant") {
                LocalRuntime::Ant
            } else if rt_lc.contains("pnpm") || full_dir.join("pnpm-lock.yaml").is_file() {
                LocalRuntime::NodePnpm
            } else if rt_lc.contains("node") {
                LocalRuntime::NodeNpm
            } else if rt_lc.contains("python") {
                LocalRuntime::Python
            } else if rt_lc.contains("rust") || full_dir.join("Cargo.toml").is_file() {
                LocalRuntime::RustCargo
            } else if full_dir.join("discord-bot").join("Cargo.toml").is_file() {
                effective_dir = full_dir.join("discord-bot");
                start_cmd.clear();
                start_args.clear();
                LocalRuntime::RustCargo
            } else {
                LocalRuntime::Auto
            };

            // Avoid importing a non-runnable wrapper with empty start command when it actually has Start-Discord-Bot.cmd
            if runtime == LocalRuntime::Auto
                && start_cmd.is_empty()
                && full_dir.join("Start-Discord-Bot.cmd").is_file()
            {
                start_cmd = "cmd.exe".to_string();
                start_args = "/c Start-Discord-Bot.cmd".to_string();
                runtime = LocalRuntime::Custom;
            }

            let repo = read_git_origin_url(&effective_dir)
                .or_else(|| read_git_origin_url(&full_dir))
                .unwrap_or_default();
            let added_id = self.add_local(
                name,
                &effective_dir.to_string_lossy(),
                &repo,
                runtime,
                &start_cmd,
                &start_args,
                &cmd_sync_cmd,
                id,
            )?;
            if runtime == LocalRuntime::RustCargo
                && let Some(b) = self.bots.iter_mut().find(|b| b.id == added_id)
            {
                b.build_cmd = "cargo build --release".to_string();
            }
            added += 1;
        }
        Ok(added)
    }

    /// Registers the active Rust `Discord-Antigravity-MCP` bot, preferring the
    /// Antigravity Library mirror (`<root>\discord\discord-antigravity-mcp\discord-bot`)
    /// before falling back to `Vibecode-QOL\Discord-Antigravity-MCP\discord-bot`.
    pub fn ensure_discord_antigravity_mcp(&mut self, library_root: Option<&Path>) -> Result<bool> {
        let mut candidates = Vec::new();
        if let Some(root) = library_root {
            candidates.push(
                root.join("discord")
                    .join("discord-antigravity-mcp")
                    .join("discord-bot"),
            );
            if let Some(parent) = root.parent() {
                candidates.push(
                    parent
                        .join("Vibecode-QOL")
                        .join("Discord-Antigravity-MCP")
                        .join("discord-bot"),
                );
            }
        }
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let dl = PathBuf::from(home).join("Downloads");
            candidates.push(
                dl.join("Antigravity")
                    .join("discord")
                    .join("discord-antigravity-mcp")
                    .join("discord-bot"),
            );
            candidates.push(
                dl.join("Vibecode-QOL")
                    .join("Discord-Antigravity-MCP")
                    .join("discord-bot"),
            );
        }

        let Some(bot_dir) = candidates
            .into_iter()
            .find(|p| p.join("Cargo.toml").is_file())
        else {
            return Ok(false);
        };

        let norm = normalize_windows_dir_key(&bot_dir.to_string_lossy());
        if self.bots.iter().any(|b| {
            (!b.local_dir.is_empty() && normalize_windows_dir_key(&b.local_dir) == norm)
                || b.library_entry_id == "discord/discord-antigravity-mcp"
                || b.library_entry_id == "vibemaxxer/discord-antigravity-mcp"
        }) {
            return Ok(false);
        }

        let repo = read_git_origin_url(&bot_dir)
            .or_else(|| {
                bot_dir
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(read_git_origin_url)
            })
            .unwrap_or_default();
        let entry_id = if norm.contains("\\antigravity\\discord\\discord-antigravity-mcp\\") {
            "discord/discord-antigravity-mcp"
        } else {
            "vibemaxxer/discord-antigravity-mcp"
        };
        let id = self.add_local(
            "Discord-Antigravity-MCP Bot",
            &bot_dir.to_string_lossy(),
            &repo,
            LocalRuntime::RustCargo,
            "",
            "",
            "",
            entry_id,
        )?;
        if let Some(b) = self.bots.iter_mut().find(|b| b.id == id) {
            b.build_cmd = "cargo build --release".to_string();
        }
        Ok(true)
    }
}

pub fn resolve_config_path(cli_config: Option<&Path>, library_root: Option<&Path>) -> PathBuf {
    if let Some(p) = cli_config {
        return p.to_path_buf();
    }
    if let Ok(env_p) = std::env::var("BOT_PANEL_CONFIG")
        && !env_p.trim().is_empty()
    {
        return PathBuf::from(strip_windows_quotes(&env_p));
    }
    if let Some(root) = library_root {
        return root.join(DEFAULT_CONFIG_FILE);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for anc in dir.ancestors().take(4) {
            if anc.join(LIBRARY_MANIFEST_FILE).is_file() {
                return anc.join(DEFAULT_CONFIG_FILE);
            }
        }
        return dir.join(DEFAULT_CONFIG_FILE);
    }
    default_antigravity_root().join(DEFAULT_CONFIG_FILE)
}

pub fn default_antigravity_root() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads").join("Antigravity"))
        .unwrap_or_else(|| PathBuf::from("Antigravity"))
}

pub fn strip_windows_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn expand_windows_env_vars(raw: &str) -> PathBuf {
    let clean = strip_windows_quotes(raw);
    let mut expanded = clean.clone();
    if expanded.contains("%USERPROFILE%")
        && let Ok(up) = std::env::var("USERPROFILE")
    {
        expanded = expanded.replace("%USERPROFILE%", &up);
    }
    if expanded.starts_with("~/") || expanded.starts_with("~\\") || expanded == "~" {
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let rest = expanded.trim_start_matches('~').trim_start_matches(['/', '\\']);
            return if rest.is_empty() {
                PathBuf::from(home)
            } else {
                PathBuf::from(home).join(rest)
            };
        }
    }
    PathBuf::from(expanded)
}

pub fn is_valid_pm2_name(app: &str) -> bool {
    if app.is_empty() || app == "all" || app.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut chars = app.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn normalize_posix_dir(raw: &str) -> Result<String> {
    let t = raw.trim();
    if !t.starts_with('/') || t == "/" || t.split('/').any(|seg| seg == "..") {
        bail!("Remote bot install folder must be an absolute non-root Linux path without '..'.");
    }
    let mut parts = Vec::new();
    for seg in t.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        bail!("Remote bot install folder cannot be '/'.");
    }
    Ok(format!("/{}", parts.join("/")))
}

fn normalize_windows_dir_key(raw: &str) -> String {
    strip_windows_quotes(raw)
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

pub fn slugify_pm2(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').chars().take(48).collect::<String>();
    let slug = if trimmed.is_empty() {
        "bot".to_string()
    } else {
        trimmed
    };
    if slug == "all" || slug.chars().all(|c| c.is_ascii_digit()) {
        format!("bot-{slug}")
    } else {
        slug
    }
}

pub fn percent_encode_token(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    for b in token.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn read_git_origin_url(dir: &Path) -> Option<String> {
    let cfg = fs::read_to_string(dir.join(".git").join("config")).ok()?;
    let mut in_origin = false;
    for line in cfg.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_origin = t == "[remote \"origin\"]";
        } else if in_origin
            && let Some(rest) = t.strip_prefix("url")
            && let Some(eq) = rest.trim_start().strip_prefix('=')
        {
            let url = eq.trim();
            // Never import URLs with embedded credentials
            if !url.contains('@') || url.starts_with("git@") {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn default_version() -> u32 {
    3
}
fn default_port() -> String {
    "22".to_string()
}
fn default_user() -> String {
    "opc".to_string()
}
fn default_branch() -> String {
    "main".to_string()
}
fn default_build_cmd() -> String {
    "npm run build --if-present".to_string()
}
fn default_true() -> bool {
    true
}
fn default_remote_for_legacy() -> BotTarget {
    BotTarget::RemoteOracle
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn migrates_legacy_v1_and_v2_oracle_configs() {
        let v1 = serde_json::json!({
            "host": "1.2.3.4",
            "user": "opc",
            "key": "\"C:\\Keys\\id_ed25519\"",
            "name": "Alpha",
            "dir": "/home/opc/alpha",
            "app": "alpha-bot"
        });
        let store = BotStore::from_json_value(v1).unwrap();
        assert_eq!(store.version, 3);
        assert_eq!(store.server.key, r"C:\Keys\id_ed25519");
        assert_eq!(store.bots.len(), 1);
        assert_eq!(store.bots[0].target, BotTarget::RemoteOracle);
        assert!(!store.bots[0].managed);
        assert_eq!(store.bots[0].app, "alpha-bot");

        let v2 = serde_json::json!({
            "version": 2,
            "server": { "host": "5.6.7.8", "port": "22", "user": "ubuntu", "key": "", "token": "" },
            "activeBotId": "b1",
            "bots": [{
                "id": "b1",
                "name": "Oracle Bot",
                "managed": true,
                "repo": "https://github.com/org/bot.git",
                "branch": "main",
                "dir": "/home/ubuntu/bots/oracle-bot",
                "app": "oracle-bot"
            }]
        });
        let store2 = BotStore::from_json_value(v2).unwrap();
        assert_eq!(store2.version, 3);
        assert_eq!(store2.bots[0].target, BotTarget::RemoteOracle);
        assert_eq!(store2.bots[0].dir, "/home/ubuntu/bots/oracle-bot");
    }

    #[test]
    fn rejects_overlapping_remote_dirs_and_duplicate_pm2_names() {
        let mut store = BotStore::default();
        store.add_remote("Music Bot", "", "").unwrap();
        assert_eq!(store.bots[0].app, "music-bot");
        store.add_remote("Music Bot", "", "").unwrap();
        assert_eq!(store.bots[1].app, "music-bot-2");

        // Manually nest folder to verify validation blocks it
        store.bots[1].dir = format!("{}/nested", store.bots[0].dir);
        assert!(store.validate().is_err());
    }

    #[test]
    fn duplicate_and_remove_preserve_isolation() {
        let mut store = BotStore::default();
        let id1 = store
            .add_local(
                "Wordle Bot",
                r"C:\Bots\wordle",
                "https://github.com/example/wordle.git",
                LocalRuntime::Ant,
                "ant",
                "start",
                "ant deploy",
                "discord/wordle",
            )
            .unwrap();
        let id2 = store
            .duplicate(&id1, "Wordle Staging", None, Some("dist/index.js"))
            .unwrap();
        assert_ne!(id1, id2);
        let b2 = store.bots.iter().find(|b| b.id == id2).unwrap();
        assert_eq!(b2.local_dir, "");
        assert_eq!(b2.cmd_sync_cmd, "ant deploy");
        assert_eq!(b2.entry_file, "dist/index.js");

        let rev = store.removal_revision(&id2).unwrap();
        assert_eq!(rev.len(), 64);
        store.remove_profile(&id2).unwrap();
        assert_eq!(store.bots.len(), 1);
        assert_eq!(store.active_bot_id, id1);
    }

    #[test]
    fn imports_discord_bots_from_library_manifest() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("discord").join("my-bot")).unwrap();
        fs::write(root.join("discord").join("my-bot").join("ant.lock"), "").unwrap();

        let manifest = serde_json::json!({
            "schema_version": 1,
            "entries": [
                {
                    "id": "discord/my-bot",
                    "name": "My Discord Bot",
                    "group": "discord",
                    "relative_path": "discord\\my-bot",
                    "runtime": "Node.js",
                    "tags": ["discord", "bot"],
                    "archived": false,
                    "missing": false,
                    "default_profile": 0,
                    "profiles": [
                        { "name": "Start", "command": "ant", "args": ["start"], "mode": "console" },
                        { "name": "Deploy Commands", "command": "ant", "args": ["deploy"], "mode": "console" }
                    ]
                },
                {
                    "id": "discord/ext",
                    "name": "Discord Archiver",
                    "group": "discord",
                    "relative_path": "discord\\ext",
                    "runtime": "Browser Extension",
                    "tags": ["discord", "extension"],
                    "archived": false,
                    "missing": false,
                    "profiles": []
                }
            ]
        });
        let manifest_path = root.join("library.json");
        fs::write(&manifest_path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();

        let mut store = BotStore::default();
        let count = store.import_from_library_manifest(&manifest_path, root).unwrap();
        assert_eq!(count, 1);
        assert_eq!(store.bots[0].name, "My Discord Bot");
        assert_eq!(store.bots[0].runtime, LocalRuntime::Ant);
        assert_eq!(store.bots[0].cmd_sync_cmd, "ant deploy");

        // Re-importing is idempotent
        assert_eq!(
            store.import_from_library_manifest(&manifest_path, root).unwrap(),
            0
        );
    }

    #[test]
    fn switches_target_between_local_and_oracle_ssh() {
        let mut store = BotStore::default();
        let id = store
            .add_local(
                "Discord Antigravity Bot",
                r"C:\Bots\discord-antigravity",
                "",
                LocalRuntime::RustCargo,
                "",
                "",
                "",
                "",
            )
            .unwrap();
        store.switch_bot_target(&id, BotTarget::RemoteOracle).unwrap();
        let b = store.active_bot().unwrap();
        assert_eq!(b.target, BotTarget::RemoteOracle);
        assert_eq!(b.app, "discord-antigravity-bot");
        assert_eq!(b.dir, "/home/opc/bots/discord-antigravity-bot");

        store.switch_bot_target(&id, BotTarget::LocalWindows).unwrap();
        let b2 = store.active_bot().unwrap();
        assert_eq!(b2.target, BotTarget::LocalWindows);
        assert_eq!(b2.local_dir, r"C:\Bots\discord-antigravity");
        assert_eq!(b2.app, "discord-antigravity-bot");
    }
}
