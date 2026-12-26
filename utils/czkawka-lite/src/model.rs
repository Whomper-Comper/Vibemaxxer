use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanMode {
    Duplicates,
    EmptyFolders,
    EmptyFiles,
    TempFiles,
}

impl ScanMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Duplicates => "DUPLICATES",
            Self::EmptyFolders => "EMPTY FOLDERS",
            Self::EmptyFiles => "EMPTY FILES",
            Self::TempFiles => "TEMP / .BAK",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanConfig {
    pub dirs: Vec<PathBuf>,
    pub exclude_patterns: Vec<String>,
    pub min_size_bytes: u64,
    pub use_default_excludes: bool,
    pub use_safe_guard: bool,
    pub skip_hardlinks: bool,
    pub skip_reparse_points: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            dirs: Vec::new(),
            exclude_patterns: Vec::new(),
            min_size_bytes: 8 * 1024,
            use_default_excludes: true,
            use_safe_guard: true,
            skip_hardlinks: true,
            skip_reparse_points: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileRecord {
    pub path: PathBuf,
    pub size: u64,
    pub modified_unix: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    pub wasted_bytes: u64,
    pub files: Vec<FileRecord>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub files_visited: usize,
    pub dirs_visited: usize,
    pub skipped_hardlinks: usize,
    pub skipped_excluded: usize,
    pub skipped_protected: usize,
    pub errors: Vec<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutput {
    pub mode: ScanMode,
    pub groups: Vec<DuplicateGroup>,
    pub empty_folders: Vec<PathBuf>,
    pub empty_files: Vec<FileRecord>,
    pub temp_files: Vec<FileRecord>,
    pub stats: ScanStats,
}

impl ScanOutput {
    pub fn empty(mode: ScanMode) -> Self {
        Self {
            mode,
            groups: Vec::new(),
            empty_folders: Vec::new(),
            empty_files: Vec::new(),
            temp_files: Vec::new(),
            stats: ScanStats::default(),
        }
    }

    pub fn total_wasted_bytes(&self) -> u64 {
        self.groups.iter().map(|g| g.wasted_bytes).sum()
    }

    pub fn total_duplicate_extra_files(&self) -> usize {
        self.groups
            .iter()
            .map(|g| g.files.len().saturating_sub(1))
            .sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStage {
    Walking,
    FilteringHardlinks,
    Prehashing,
    Hashing,
    ScanningTidiness,
    Done,
    Cancelled,
}

impl ScanStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Walking => "Walking directories",
            Self::FilteringHardlinks => "Checking hardlinks",
            Self::Prehashing => "Prehashing (4 KiB head+tail)",
            Self::Hashing => "Full BLAKE3 hashing",
            Self::ScanningTidiness => "Scanning tidiness items",
            Self::Done => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub stage: ScanStage,
    pub items_done: usize,
    pub items_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub message: String,
}

impl ScanProgress {
    pub fn fraction(&self) -> f32 {
        if self.bytes_total > 0 {
            (self.bytes_done as f32 / self.bytes_total as f32).clamp(0.0, 1.0)
        } else if self.items_total > 0 {
            (self.items_done as f32 / self.items_total as f32).clamp(0.0, 1.0)
        } else if matches!(self.stage, ScanStage::Done) {
            1.0
        } else {
            0.0
        }
    }
}

pub fn system_time_to_unix(st: SystemTime) -> u64 {
    st.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_timestamp(unix_secs: u64) -> String {
    let Some(dt) = DateTime::from_timestamp(unix_secs as i64, 0) else {
        return "-".to_string();
    };
    let local: DateTime<Local> = dt.into();
    local.format("%Y-%m-%d %H:%M").to_string()
}
