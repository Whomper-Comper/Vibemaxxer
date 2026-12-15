use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollOptions {
    pub budget: usize,
    pub context: usize,
    pub keep_external: bool,
}

impl Default for RollOptions {
    fn default() -> Self {
        Self {
            budget: 80,
            context: 2,
            keep_external: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollReport {
    pub source: String,
    pub input_lines: usize,
    pub output_lines: usize,
    pub deduped_lines: usize,
    pub folded_frames: usize,
    pub error_count: usize,
    pub warn_count: usize,
    pub project_refs: Vec<String>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureCount {
    pub sample: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStatsReport {
    pub source: String,
    pub input_lines: usize,
    pub error_count: usize,
    pub warn_count: usize,
    pub top_repeated: Vec<SignatureCount>,
}
