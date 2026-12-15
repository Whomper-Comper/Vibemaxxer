use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanScope {
    Repo,
    Gemini,
    Caches,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanCategory {
    Builds,
    Logs,
    Caches,
    GeminiMedia,
    GeminiScratch,
    GeminiBackups,
    CargoCache,
    ShaderCache,
}

impl CleanCategory {
    pub fn tier(self) -> u8 {
        match self {
            Self::Builds | Self::Logs | Self::Caches => 1,
            Self::GeminiMedia
            | Self::GeminiScratch
            | Self::GeminiBackups
            | Self::CargoCache
            | Self::ShaderCache => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditOptions {
    pub scope: CleanScope,
    pub repo_dir: PathBuf,
    pub library_dir: Option<PathBuf>,
    pub gemini_root: Option<PathBuf>,
    pub active_conv: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CleanSelection {
    pub builds: bool,
    pub logs: bool,
    pub caches: bool,
    pub gemini_media: bool,
    pub gemini_scratch: bool,
    pub gemini_backups: bool,
    pub cargo_cache: bool,
    pub shader_cache: bool,
    pub dry_run: bool,
}

impl CleanSelection {
    pub fn any_selected(&self) -> bool {
        self.builds
            || self.logs
            || self.caches
            || self.gemini_media
            || self.gemini_scratch
            || self.gemini_backups
            || self.cargo_cache
            || self.shader_cache
    }

    pub fn includes(&self, cat: CleanCategory) -> bool {
        match cat {
            CleanCategory::Builds => self.builds,
            CleanCategory::Logs => self.logs,
            CleanCategory::Caches => self.caches,
            CleanCategory::GeminiMedia => self.gemini_media,
            CleanCategory::GeminiScratch => self.gemini_scratch,
            CleanCategory::GeminiBackups => self.gemini_backups,
            CleanCategory::CargoCache => self.cargo_cache,
            CleanCategory::ShaderCache => self.shader_cache,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveSpace {
    pub drive: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub free_gb: f64,
    pub total_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupItem {
    pub path: String,
    pub category: CleanCategory,
    pub tier: u8,
    pub is_dir: bool,
    pub bytes: u64,
    pub human: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreservedBinary {
    pub path: String,
    pub bytes: u64,
    pub human: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub scope: CleanScope,
    pub drive_before: Option<DriveSpace>,
    pub tier1_bytes: u64,
    pub tier1_human: String,
    pub tier2_bytes: u64,
    pub tier2_human: String,
    pub items: Vec<CleanupItem>,
    pub preserved_exes: Vec<PreservedBinary>,
    pub protected_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedEntry {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanReport {
    pub ok: bool,
    pub dry_run: bool,
    pub reclaimed_bytes: u64,
    pub reclaimed_human: String,
    pub removed_count: usize,
    pub removed_paths: Vec<String>,
    pub skipped_locked: Vec<SkippedEntry>,
    pub skipped_protected: Vec<SkippedEntry>,
    pub preserved_exes_verified: bool,
    pub preserved_exes: Vec<String>,
    pub drive_before: Option<DriveSpace>,
    pub drive_after: Option<DriveSpace>,
}
