use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const DEFAULT_BROWSER_EXE: &str = r"C:\Program Files\Mozilla Firefox\firefox.exe";
pub const MANIFEST_FILE_NAME: &str = "library.json";

pub fn default_root_dir_path() -> PathBuf {
    toolkit_core::projects::projects_dir()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum LaunchMode {
    #[default]
    Console,
    GuiWindow,
    OpenFolder,
}

impl LaunchMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Console => "Console",
            Self::GuiWindow => "GUI Window",
            Self::OpenFolder => "Open Folder",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LaunchProfile {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd_subpath: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub mode: LaunchMode,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl Default for LaunchProfile {
    fn default() -> Self {
        Self {
            name: "Open Folder".to_string(),
            command: String::new(),
            args: Vec::new(),
            cwd_subpath: None,
            url: None,
            mode: LaunchMode::OpenFolder,
            env: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct RunStats {
    #[serde(default)]
    pub run_count: u64,
    #[serde(default)]
    pub last_run_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub group: String,
    pub relative_path: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub runtime: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub missing: bool,
    #[serde(default = "default_true")]
    pub managed_by_sync: bool,
    #[serde(default)]
    pub default_profile: usize,
    #[serde(default)]
    pub profiles: Vec<LaunchProfile>,
    #[serde(default)]
    pub stats: RunStats,
}

impl AppEntry {
    pub fn active_profile(&self) -> Option<&LaunchProfile> {
        self.profiles
            .get(self.default_profile)
            .or_else(|| self.profiles.first())
    }

    pub fn resolve_dir(&self, root_dir: &Path) -> PathBuf {
        root_dir.join(&self.relative_path)
    }

    pub fn resolve_cwd(&self, root_dir: &Path, profile: &LaunchProfile) -> PathBuf {
        let base = self.resolve_dir(root_dir);
        match profile.cwd_subpath.as_deref() {
            Some(sub) if !sub.trim().is_empty() => base.join(sub),
            _ => base,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroupDef {
    pub id: String,
    pub label: String,
    pub order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibrarySettings {
    #[serde(default = "default_root_dir")]
    pub root_dir: String,
    #[serde(default = "default_browser_exe")]
    pub browser_exe: String,
    #[serde(default = "default_true")]
    pub stop_on_exit: bool,
    #[serde(default)]
    pub show_archived: bool,
    #[serde(default = "default_true")]
    pub auto_reload_manifest: bool,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            root_dir: default_root_dir(),
            browser_exe: DEFAULT_BROWSER_EXE.to_string(),
            stop_on_exit: true,
            show_archived: false,
            auto_reload_manifest: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "now_iso")]
    pub updated_at: String,
    #[serde(default)]
    pub settings: LibrarySettings,
    #[serde(default = "default_groups")]
    pub groups: Vec<GroupDef>,
    #[serde(default)]
    pub entries: Vec<AppEntry>,
}

impl Default for LibraryManifest {
    fn default() -> Self {
        Self {
            schema_version: 1,
            updated_at: now_iso(),
            settings: LibrarySettings::default(),
            groups: default_groups(),
            entries: Vec::new(),
        }
    }
}

impl LibraryManifest {
    pub fn load(manifest_path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(manifest_path)
            .with_context(|| format!("Failed to read manifest at {}", manifest_path.display()))?;
        let mut parsed: Self = serde_json::from_str(&raw)
            .with_context(|| format!("Failed to parse JSON in {}", manifest_path.display()))?;
        if parsed.groups.is_empty() {
            parsed.groups = default_groups();
        }
        Ok(parsed)
    }

    pub fn load_or_init(root_dir: &Path) -> Result<Self> {
        let manifest_path = root_dir.join(MANIFEST_FILE_NAME);
        if manifest_path.is_file() {
            Self::load(&manifest_path)
        } else {
            let mut m = Self::default();
            m.settings.root_dir = root_dir.to_string_lossy().to_string();
            Ok(m)
        }
    }

    pub fn save_atomic(&mut self, manifest_path: &Path) -> Result<()> {
        self.updated_at = now_iso();
        if let Some(parent) = manifest_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self).context("Failed to serialize manifest")?;
        let tmp_path = manifest_path.with_extension("json.tmp");
        fs::write(&tmp_path, format!("{json}\n"))
            .with_context(|| format!("Failed to write temp manifest {}", tmp_path.display()))?;
        fs::rename(&tmp_path, manifest_path).with_context(|| {
            format!(
                "Failed to atomically replace {} with {}",
                manifest_path.display(),
                tmp_path.display()
            )
        })?;
        Ok(())
    }

    pub fn touch_updated_at(&mut self) {
        self.updated_at = now_iso();
    }

    pub fn group_label(&self, group_id: &str) -> String {
        self.groups
            .iter()
            .find(|g| g.id == group_id)
            .map(|g| g.label.clone())
            .unwrap_or_else(|| title_case(group_id))
    }

    pub fn ensure_group(&mut self, group_id: &str) {
        if !self.groups.iter().any(|g| g.id == group_id) {
            let max_order = self
                .groups
                .iter()
                .filter(|g| g.id != "archive")
                .map(|g| g.order)
                .max()
                .unwrap_or(60);
            self.groups.push(GroupDef {
                id: group_id.to_string(),
                label: title_case(group_id),
                order: max_order + 10,
            });
            self.groups.sort_by_key(|g| (g.order, g.id.clone()));
        }
    }

    /// Projects whose instructions only some agents load. Not an error.
    pub fn notes(&self, root_dir: &Path) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.group != "archive")
            .filter(|e| {
                let dir = e.resolve_dir(root_dir);
                dir.join("AGENTS.md").is_file() && !dir.join("CLAUDE.md").is_file()
            })
            .map(|e| {
                format!(
                    "'{}' has AGENTS.md but no CLAUDE.md, which Claude Code needs. \
                     Run: dyson setup \"{}\"",
                    e.id,
                    e.resolve_dir(root_dir).display()
                )
            })
            .collect()
    }

    pub fn validate(&self, root_dir: &Path) -> Vec<String> {
        let mut errors = Vec::new();
        let mut ids = HashSet::new();
        let group_ids: HashSet<&str> = self.groups.iter().map(|g| g.id.as_str()).collect();

        if self.schema_version == 0 {
            errors.push("schema_version must be >= 1".to_string());
        }

        for entry in &self.entries {
            if entry.id.trim().is_empty() {
                errors.push("Found entry with empty id".to_string());
            } else if !ids.insert(entry.id.clone()) {
                errors.push(format!("Duplicate entry id: {}", entry.id));
            }
            if entry.name.trim().is_empty() {
                errors.push(format!("Entry '{}' has empty name", entry.id));
            }
            if !group_ids.contains(entry.group.as_str()) {
                errors.push(format!(
                    "Entry '{}' references unknown group '{}'",
                    entry.id, entry.group
                ));
            }
            if !is_safe_relative_path(&entry.relative_path) {
                errors.push(format!(
                    "Entry '{}' has unsafe relative_path '{}'",
                    entry.id, entry.relative_path
                ));
            } else if !entry.missing && !entry.resolve_dir(root_dir).exists() {
                errors.push(format!(
                    "Entry '{}' directory does not exist (missing=false): {}",
                    entry.id,
                    entry.resolve_dir(root_dir).display()
                ));
            }
            if entry.profiles.is_empty() {
                errors.push(format!("Entry '{}' must have at least 1 profile", entry.id));
            } else {
                if entry.default_profile >= entry.profiles.len() {
                    errors.push(format!(
                        "Entry '{}' default_profile ({}) out of bounds ({})",
                        entry.id,
                        entry.default_profile,
                        entry.profiles.len()
                    ));
                }
                for (i, p) in entry.profiles.iter().enumerate() {
                    if p.name.trim().is_empty() {
                        errors.push(format!(
                            "Entry '{}' profile #{} has empty name",
                            entry.id, i
                        ));
                    }
                    if p.mode != LaunchMode::OpenFolder && p.command.trim().is_empty() {
                        errors.push(format!(
                            "Entry '{}' profile '{}' requires a non-empty command",
                            entry.id, p.name
                        ));
                    }
                    if let Some(sub) = &p.cwd_subpath
                        && !sub.trim().is_empty()
                        && !is_safe_relative_path(sub)
                    {
                        errors.push(format!(
                            "Entry '{}' profile '{}' has unsafe cwd_subpath '{}'",
                            entry.id, p.name, sub
                        ));
                    }
                }
            }
        }
        errors
    }
}

pub fn default_groups() -> Vec<GroupDef> {
    vec![
        GroupDef {
            id: "ai".to_string(),
            label: "AI & Agents".to_string(),
            order: 10,
        },
        GroupDef {
            id: "discord".to_string(),
            label: "Discord Bots & Tools".to_string(),
            order: 20,
        },
        GroupDef {
            id: "web-apps".to_string(),
            label: "Web Apps".to_string(),
            order: 30,
        },
        GroupDef {
            id: "tools".to_string(),
            label: "Utilities & Tools".to_string(),
            order: 40,
        },
        GroupDef {
            id: "games".to_string(),
            label: "Games & Mods".to_string(),
            order: 50,
        },
        GroupDef {
            id: "archive".to_string(),
            label: "Archive".to_string(),
            order: 99,
        },
    ]
}

pub fn resolve_root_and_manifest(cli_root: Option<&Path>) -> (PathBuf, PathBuf) {
    if let Some(root) = cli_root {
        let r = root.to_path_buf();
        return (r.clone(), r.join(MANIFEST_FILE_NAME));
    }

    if let Some(r) = toolkit_core::projects::from_env() {
        return (r.clone(), r.join(MANIFEST_FILE_NAME));
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for anc in dir.ancestors().take(4) {
            if anc.join(MANIFEST_FILE_NAME).is_file() {
                return preferred_root(anc);
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for anc in cwd.ancestors().take(4) {
            if anc.join(MANIFEST_FILE_NAME).is_file() {
                return preferred_root(anc);
            }
        }
    }

    let r = default_root_dir_path();
    (r.clone(), r.join(MANIFEST_FILE_NAME))
}

/// When `found` is the default folder reached through its old, linked path, use the real path,
/// so library.json never records the link.
fn preferred_root(found: &Path) -> (PathBuf, PathBuf) {
    let default = default_root_dir_path();
    let same = matches!(
        (fs::canonicalize(found), fs::canonicalize(&default)),
        (Ok(a), Ok(b)) if a == b
    );
    let root = if same { default } else { found.to_path_buf() };
    let manifest = root.join(MANIFEST_FILE_NAME);
    (root, manifest)
}

pub fn now_iso() -> String {
    Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

pub fn title_case(slug: &str) -> String {
    slug.split(['-', '_', ' '])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_safe_relative_path(raw: &str) -> bool {
    let p = Path::new(raw);
    if p.is_absolute() || raw.trim().is_empty() {
        return false;
    }
    p.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u32 {
    1
}

fn default_root_dir() -> String {
    default_root_dir_path().to_string_lossy().to_string()
}

fn default_browser_exe() -> String {
    DEFAULT_BROWSER_EXE.to_string()
}
