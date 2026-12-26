//! Adds bots from other files.

use super::*;

impl BotStore {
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

    /// Imports runnable Discord bot entries from the project library's `library.json`.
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
            let runtime_str = entry.get("runtime").and_then(|v| v.as_str()).unwrap_or("");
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
    /// project library copy (`<root>\discord\discord-antigravity-mcp\discord-bot`)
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
        candidates.push(
            default_projects_root()
                .join("discord")
                .join("discord-antigravity-mcp")
                .join("discord-bot"),
        );
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let dl = PathBuf::from(home).join("Downloads");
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
        let entry_id = if norm.contains("\\discord\\discord-antigravity-mcp\\") {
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

pub(super) fn read_git_origin_url(dir: &Path) -> Option<String> {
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
