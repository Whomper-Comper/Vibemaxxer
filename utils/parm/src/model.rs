use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapOptions {
    pub budget: usize,
    pub max_depth: usize,
    pub include_symbols: bool,
    pub include_git: bool,
}

impl Default for MapOptions {
    fn default() -> Self {
        Self {
            budget: 120,
            max_depth: 4,
            include_symbols: true,
            include_git: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolEntry {
    pub line: usize,
    pub kind: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSymbols {
    pub path: String,
    pub symbols: Vec<SymbolEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitSummary {
    pub branch: String,
    pub remote: Option<String>,
    pub changed_count: usize,
    pub untracked_count: usize,
    pub dirty_files: Vec<String>,
    pub recent_commits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoMap {
    pub root: String,
    pub total_files: usize,
    pub stacks: Vec<String>,
    pub key_docs: Vec<String>,
    pub entrypoints: Vec<String>,
    pub tree_lines: Vec<String>,
    pub symbols: Vec<FileSymbols>,
    pub git: Option<GitSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffReport {
    pub root: String,
    pub is_git_repo: bool,
    pub branch: String,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub unpushed_commits: Vec<String>,
    pub diff_stat: Vec<String>,
}
