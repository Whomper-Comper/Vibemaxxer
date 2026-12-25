use crate::model::RunMode;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const CONFIG_FILE_NAME: &str = ".tesla.toml";
pub const LEGACY_CONFIG_FILE_NAME: &str = ".vibetest.toml";
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;
/// Limit for steps that mostly compile (clippy, cargo check, building tests).
pub const DEFAULT_BUILD_TIMEOUT_SECS: u64 = 900;
pub const DEFAULT_MAX_DEPTH: usize = 3;
pub const DEFAULT_AGENTS_MD_MAX_BYTES: usize = 24_000;
pub const DEFAULT_AGENTS_MD_WARN_BYTES: usize = 19_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeslaConfig {
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_build_timeout_secs")]
    pub build_timeout_secs: u64,
    #[serde(default = "default_max_depth")]
    pub max_depth: usize,
    #[serde(default)]
    pub exclude_dirs: Vec<String>,
    #[serde(default)]
    pub skip_checks: Vec<String>,
    #[serde(default)]
    pub hygiene: HygieneConfig,
    #[serde(default)]
    pub custom: Vec<CustomCheckConfig>,
}

impl Default for TeslaConfig {
    fn default() -> Self {
        Self {
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            build_timeout_secs: DEFAULT_BUILD_TIMEOUT_SECS,
            max_depth: DEFAULT_MAX_DEPTH,
            exclude_dirs: Vec::new(),
            skip_checks: Vec::new(),
            hygiene: HygieneConfig::default(),
            custom: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HygieneConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub ignore_paths: Vec<String>,
    #[serde(default)]
    pub allowed_user_names: Vec<String>,
    #[serde(default = "default_agents_max")]
    pub max_agents_md_bytes: usize,
    #[serde(default = "default_agents_warn")]
    pub warn_agents_md_bytes: usize,
    #[serde(default = "default_true")]
    pub check_links: bool,
    #[serde(default = "default_true")]
    pub check_docs_presence: bool,
}

impl Default for HygieneConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ignore_paths: Vec::new(),
            allowed_user_names: Vec::new(),
            max_agents_md_bytes: DEFAULT_AGENTS_MD_MAX_BYTES,
            warn_agents_md_bytes: DEFAULT_AGENTS_MD_WARN_BYTES,
            check_links: true,
            check_docs_presence: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomCheckConfig {
    pub name: String,
    #[serde(default)]
    pub cwd: Option<String>,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_custom_modes")]
    pub modes: Vec<RunMode>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// With `--changed`, run only when a file under one of these repo-relative paths changed.
    /// Empty means always run.
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub warn_only: bool,
}

impl TeslaConfig {
    pub fn load_or_default(root: &Path) -> Result<Self> {
        let primary = root.join(CONFIG_FILE_NAME);
        let legacy = root.join(LEGACY_CONFIG_FILE_NAME);
        let cfg_path = if primary.is_file() {
            primary
        } else if legacy.is_file() {
            legacy
        } else {
            return Ok(Self::default());
        };
        let raw = fs::read_to_string(&cfg_path)
            .with_context(|| format!("Failed to read {}", cfg_path.display()))?;
        toml::from_str(&raw).with_context(|| format!("Failed to parse {}", cfg_path.display()))
    }

    pub fn sample_toml() -> &'static str {
        r#"# Optional Tesla configuration (zero-config works without this file)
timeout_secs = 180
build_timeout_secs = 900
max_depth = 3
exclude_dirs = []
skip_checks = []

[hygiene]
enabled = true
ignore_paths = []
allowed_user_names = []
max_agents_md_bytes = 24000
warn_agents_md_bytes = 19000
check_links = true
check_docs_presence = true

# Optional project-specific checks (Rule 3 release EXE builders are blocked automatically)
# [[custom]]
# name = "Smoke test"
# cwd = "."
# program = "ant"
# args = ["scripts/smoke.mjs"]
# modes = ["standard", "full"]
# paths = ["scripts"]   # with --changed, run only when these paths change
# warn_only = false
"#
    }
}

fn default_timeout_secs() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

fn default_build_timeout_secs() -> u64 {
    DEFAULT_BUILD_TIMEOUT_SECS
}

fn default_max_depth() -> usize {
    DEFAULT_MAX_DEPTH
}

fn default_agents_max() -> usize {
    DEFAULT_AGENTS_MD_MAX_BYTES
}

fn default_agents_warn() -> usize {
    DEFAULT_AGENTS_MD_WARN_BYTES
}

fn default_true() -> bool {
    true
}

fn default_custom_modes() -> Vec<RunMode> {
    vec![RunMode::Standard, RunMode::Full]
}
