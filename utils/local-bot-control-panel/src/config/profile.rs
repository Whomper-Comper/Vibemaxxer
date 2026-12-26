//! One bot and the shared server.

use super::*;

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

pub(super) fn default_port() -> String {
    "22".to_string()
}

pub(super) fn default_user() -> String {
    "opc".to_string()
}

pub(super) fn default_branch() -> String {
    "main".to_string()
}

pub(super) fn default_build_cmd() -> String {
    "npm run build --if-present".to_string()
}

pub(super) fn default_true() -> bool {
    true
}

pub(super) fn default_remote_for_legacy() -> BotTarget {
    BotTarget::RemoteOracle
}
