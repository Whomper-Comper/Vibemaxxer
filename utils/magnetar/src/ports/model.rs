use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    /// In the unit of Windows; unknown for programs this user may not look at.
    pub started: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningPort {
    pub protocol: String,
    pub local_addr: String,
    pub port: u16,
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListReport {
    pub count: usize,
    /// Ports of Windows itself that are not in the list.
    pub windows_hidden: usize,
    pub listeners: Vec<ListeningPort>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortCheckEntry {
    pub port: u16,
    pub free: bool,
    pub owners: Vec<ListeningPort>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckReport {
    pub all_free: bool,
    pub results: Vec<PortCheckEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillTargetResult {
    pub pid: u32,
    pub name: String,
    pub terminated: bool,
    pub skipped_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillReport {
    pub ok: bool,
    pub dry_run: bool,
    pub root_pids: Vec<u32>,
    pub targets: Vec<KillTargetResult>,
}
