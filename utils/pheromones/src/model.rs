use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoMarker {
    pub path: String,
    pub line: usize,
    pub tag: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivePort {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriageEntry {
    pub path: String,
    pub abs_path: String,
    pub bytes: u64,
    pub human: String,
    pub modified_epoch_secs: u64,
    pub what_it_is: String,
    pub why_obsolete: String,
    pub risk_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UntrackedTriage {
    pub safe_temp: Vec<TriageEntry>,
    pub delete_request: Vec<TriageEntry>,
    pub regular_untracked: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrailReport {
    pub root: String,
    pub is_git_repo: bool,
    pub branch: String,
    pub remote: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub recent_commits: Vec<String>,
    pub diff_stat: Vec<String>,
    pub markers: Vec<TodoMarker>,
    pub active_ports: Vec<ActivePort>,
    pub triage: UntrackedTriage,
    pub recommended_next_steps: Vec<String>,
}
