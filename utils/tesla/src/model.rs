use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    Quick,
    #[default]
    Standard,
    Full,
}

impl RunMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Standard => "standard",
            Self::Full => "full",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackKind {
    Rust,
    Ant,
    Node,
    Python,
    AgentInstructions,
    Custom,
}

impl StackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Ant => "ant",
            Self::Node => "node",
            Self::Python => "python",
            Self::AgentInstructions => "agent_instructions",
            Self::Custom => "custom",
        }
    }

    /// The stack that `--only <name>` means.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().replace('-', "_").as_str() {
            "rust" => Some(Self::Rust),
            "ant" => Some(Self::Ant),
            "node" => Some(Self::Node),
            "python" => Some(Self::Python),
            "agent_instructions" | "agent" | "agents" | "hooks" => Some(Self::AgentInstructions),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    Hygiene,
    Typecheck,
    Lint,
    Test,
    Format,
    Custom,
}

impl CheckKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hygiene => "hygiene",
            Self::Typecheck => "typecheck",
            Self::Lint => "lint",
            Self::Test => "test",
            Self::Format => "format",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    TimedOut,
    Skipped,
}

impl CheckStatus {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
            Self::TimedOut => "TIMEOUT",
            Self::Skipped => "SKIP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Error,
    Warn,
}

/// Command run before the check itself, with its own time limit (e.g. compiling tests),
/// so a cold build never eats into the time allowed for running them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareStep {
    pub args: Vec<String>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckSpec {
    pub id: String,
    pub name: String,
    pub target_rel: String,
    pub stack: StackKind,
    pub kind: CheckKind,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    pub timeout_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepare: Option<PrepareStep>,
    #[serde(default)]
    pub warn_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetInfo {
    pub rel_path: String,
    pub stack: StackKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub details: String,
    pub checks_planned: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckOutcome {
    pub id: String,
    pub name: String,
    pub target: String,
    pub stack: StackKind,
    pub kind: CheckKind,
    pub status: CheckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output_tail: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HygieneFinding {
    pub rule: String,
    pub severity: FindingSeverity,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunTotals {
    pub passed: usize,
    pub warned: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunReport {
    pub root: String,
    pub mode: RunMode,
    pub duration_ms: u64,
    pub overall_ok: bool,
    /// Why no check ran, when none did. `overall_ok` then only covers hygiene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_checks: Option<String>,
    pub totals: RunTotals,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<CheckOutcome>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hygiene_findings: Vec<HygieneFinding>,
    /// Keeps the text report from calling a scan clean that never ran.
    #[serde(skip)]
    pub hygiene_ran: bool,
}

impl RunReport {
    pub fn recompute(&mut self, strict: bool) {
        let mut totals = RunTotals::default();
        for c in &self.checks {
            match c.status {
                CheckStatus::Pass => totals.passed += 1,
                CheckStatus::Warn => totals.warned += 1,
                CheckStatus::Fail => totals.failed += 1,
                CheckStatus::TimedOut => totals.timed_out += 1,
                CheckStatus::Skipped => totals.skipped += 1,
            }
        }
        let hygiene_errors = self
            .hygiene_findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Error)
            .count();
        let hygiene_warns = self
            .hygiene_findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Warn)
            .count();

        let has_hard_fail = totals.failed > 0 || totals.timed_out > 0 || hygiene_errors > 0;
        let has_strict_warn = strict && (totals.warned > 0 || hygiene_warns > 0);
        // A missing tool skips a check; if that happened to all of them, nothing was tested.
        if !self.checks.is_empty() && totals.skipped == self.checks.len() {
            self.no_checks = Some("every check was skipped".to_string());
        }
        self.totals = totals;
        self.overall_ok = !has_hard_fail && !has_strict_warn;
    }
}
