use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchOptions {
    pub roots: Vec<PathBuf>,
    pub library_json: Option<PathBuf>,
    pub use_default_roots: bool,
    pub with_sizes: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoStatus {
    pub name: String,
    pub path: String,
    pub branch: String,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub dirty_count: usize,
    pub untracked_count: usize,
    pub stash_count: usize,
    pub secondary_worktrees: usize,
    pub email_noreply_ok: bool,
    pub target_bytes: Option<u64>,
    pub target_human: Option<String>,
    pub alerts: Vec<String>,
    pub attention: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchReport {
    pub total_repos: usize,
    pub attention_count: usize,
    pub total_unpushed_commits: usize,
    pub total_dirty_files: usize,
    pub repos: Vec<RepoStatus>,
}
