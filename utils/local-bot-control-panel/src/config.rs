use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

mod import;
mod names;
mod profile;

use names::normalize_windows_dir_key;
pub use names::{
    expand_windows_env_vars, is_valid_pm2_name, normalize_posix_dir, percent_encode_token,
    slugify_pm2, strip_windows_quotes,
};
pub use profile::{BotProfile, BotTarget, LocalRuntime, ServerConfig};
use profile::{default_branch, default_build_cmd};

pub const DEFAULT_CONFIG_FILE: &str = "bot-panel-config.json";
pub const LIBRARY_MANIFEST_FILE: &str = "library.json";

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
            let mut store: BotStore =
                serde_json::from_value(val).context("Failed to deserialize bot panel store")?;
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

    #[allow(clippy::too_many_arguments)] // One argument per field of the form.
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
    default_projects_root().join(DEFAULT_CONFIG_FILE)
}

pub fn default_projects_root() -> PathBuf {
    toolkit_core::projects::projects_dir()
}

fn default_version() -> u32 {
    3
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
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let mut store = BotStore::default();
        let count = store
            .import_from_library_manifest(&manifest_path, root)
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(store.bots[0].name, "My Discord Bot");
        assert_eq!(store.bots[0].runtime, LocalRuntime::Ant);
        assert_eq!(store.bots[0].cmd_sync_cmd, "ant deploy");

        // Re-importing is idempotent
        assert_eq!(
            store
                .import_from_library_manifest(&manifest_path, root)
                .unwrap(),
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
        store
            .switch_bot_target(&id, BotTarget::RemoteOracle)
            .unwrap();
        let b = store.active_bot().unwrap();
        assert_eq!(b.target, BotTarget::RemoteOracle);
        assert_eq!(b.app, "discord-antigravity-bot");
        assert_eq!(b.dir, "/home/opc/bots/discord-antigravity-bot");

        store
            .switch_bot_target(&id, BotTarget::LocalWindows)
            .unwrap();
        let b2 = store.active_bot().unwrap();
        assert_eq!(b2.target, BotTarget::LocalWindows);
        assert_eq!(b2.local_dir, r"C:\Bots\discord-antigravity");
        assert_eq!(b2.app, "discord-antigravity-bot");
    }
}
