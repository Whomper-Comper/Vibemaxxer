//! Which coding agents to look at, and where their files live.

use clap::ValueEnum;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AgentArg {
    Antigravity,
    Claude,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Antigravity,
    Claude,
}

#[derive(Debug, Clone)]
pub struct AgentHomes {
    /// Files used by every agent (`~/.vibemaxxer`).
    pub shared: PathBuf,
    pub gemini: PathBuf,
    /// Antigravity inside T3 Code, with a folder for each profile.
    pub t3_antigravity: PathBuf,
    pub claude: PathBuf,
    /// Claude Code's user-level MCP configuration.
    pub claude_json: PathBuf,
}

impl AgentHomes {
    pub fn under(home: &Path) -> Self {
        Self {
            shared: home.join(".vibemaxxer"),
            gemini: home.join(".gemini"),
            t3_antigravity: home.join(".t3/userdata/providers/antigravity"),
            claude: home.join(".claude"),
            claude_json: home.join(".claude.json"),
        }
    }

    pub fn current() -> Option<Self> {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(|h| Self::under(Path::new(&h)))
    }

    /// The requested agents; without a request, those installed on this computer.
    pub fn select(&self, requested: Option<AgentArg>) -> Vec<Agent> {
        match requested {
            Some(AgentArg::Antigravity) => vec![Agent::Antigravity],
            Some(AgentArg::Claude) => vec![Agent::Claude],
            Some(AgentArg::All) => vec![Agent::Antigravity, Agent::Claude],
            None => [
                (Agent::Antigravity, &self.gemini),
                (Agent::Claude, &self.claude),
            ]
            .into_iter()
            .filter(|(_, dir)| dir.is_dir())
            .map(|(agent, _)| agent)
            .collect(),
        }
    }
}

impl Agent {
    pub fn id(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
        }
    }
}
