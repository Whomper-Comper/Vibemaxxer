use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use pharos::agents::{Agent, AgentArg, AgentHomes};
use pharos::doctor::run_doctor;
use pharos::env_check::audit_env_files;
use pharos::sync_check::{check_sync_status, default_agent_instructions_source};
use pharos::tokens::{run_claude_token_audit, run_token_audit};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "pharos",
    version,
    about = "Pharos — read-only .env diff, agent sync check, toolchain doctor & token auditor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Diff .env against .env.example keys without ever printing secret values
    Env {
        /// Target repository or directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Compare this repository with what is installed for each coding agent
    SyncStatus {
        /// Path to Agent-Instructions source directory
        #[arg(long)]
        source: Option<PathBuf>,
        /// Agent to check (default: every agent found on this computer)
        #[arg(long, value_enum)]
        agent: Option<AgentArg>,
        /// Check another home folder instead of the current user's
        #[arg(long)]
        home: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Check toolchains, git noreply email, MCP config paths, and .venv health
    Doctor {
        /// Target repository directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Also scan project .venv folders listed in the project library
        #[arg(long)]
        scan_library: bool,
        /// Agent to check (default: every agent found on this computer)
        #[arg(long, value_enum)]
        agent: Option<AgentArg>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Show what each agent loads into every conversation, and how much it costs
    Tokens {
        /// Target workspace directory
        #[arg(default_value = ".")]
        workspace: PathBuf,
        /// Agent to check (default: every agent found on this computer)
        #[arg(long, value_enum)]
        agent: Option<AgentArg>,
        /// Override ~/.gemini directory
        #[arg(long)]
        gemini_root: Option<PathBuf>,
        /// Number of top per-turn token hogs to highlight
        #[arg(long, default_value_t = 10)]
        top: usize,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

fn agent_homes() -> Result<AgentHomes> {
    match AgentHomes::current() {
        Some(homes) => Ok(homes),
        None => bail!("Could not find your user folder (USERPROFILE is not set)."),
    }
}

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Env { dir, json } => {
            let report = audit_env_files(&dir)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Pharos env [{}] root={}",
                    if report.ok { "OK" } else { "ISSUES" },
                    report.root
                );
                if report.pairs.is_empty() {
                    println!("  No .env or .env.example files found.");
                }
                for p in &report.pairs {
                    println!(
                        "  {} | env={} | example={} | gitignored={}",
                        p.dir,
                        p.env_file.as_deref().unwrap_or("none"),
                        p.example_file.as_deref().unwrap_or("none"),
                        match p.gitignored {
                            Some(true) => "yes",
                            Some(false) => "NO",
                            None => "unknown",
                        }
                    );
                    for (label, keys) in [
                        ("missing  ", &p.missing_in_env),
                        ("extra    ", &p.extra_in_env),
                        ("empty    ", &p.empty_keys),
                        ("duplicate", &p.duplicate_keys),
                    ] {
                        if p.env_file.is_none() && !keys.is_empty() {
                            println!("    [{label}] all {} keys", keys.len());
                        } else if !keys.is_empty() {
                            println!("    [{label}] {}", keys.join(", "));
                        }
                    }
                }
            }
            Ok(if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::SyncStatus {
            source,
            agent,
            home,
            json,
        } => {
            let src = match source.or_else(default_agent_instructions_source) {
                Some(p) => p,
                None => bail!("Could not locate Agent-Instructions source; pass --source <dir>."),
            };
            let homes = match home {
                Some(h) => AgentHomes::under(&h),
                None => agent_homes()?,
            };
            let report = check_sync_status(&src, &homes, &homes.select(agent))?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Pharos sync-status agents_md={} bytes",
                    report.agents_md_bytes
                );
                for scope in &report.scopes {
                    println!(
                        "{} [{}] checked={} ({})",
                        scope.name,
                        if scope.in_sync { "IN SYNC" } else { "DRIFT" },
                        scope.checked_files,
                        scope.target
                    );
                    for (label, files) in [
                        ("modified", &scope.modified),
                        ("missing ", &scope.missing_in_target),
                        ("extra   ", &scope.extra_in_managed),
                    ] {
                        for f in files {
                            println!("  [{label}] {f}");
                        }
                    }
                }
                if !report.in_sync {
                    println!("Run: vibemaxxer sync");
                }
            }
            Ok(if report.in_sync && !report.agents_md_over_cap {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::Doctor {
            dir,
            scan_library,
            agent,
            json,
        } => {
            let homes = agent_homes()?;
            let report = run_doctor(&dir, scan_library, &homes, &homes.select(agent))?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Pharos doctor [{}] root={}",
                    if report.ok { "OK" } else { "ERRORS" },
                    report.root
                );
                for t in &report.tools {
                    println!(
                        "  [{}] {:<10} {}",
                        if t.available { "OK  " } else { "MISS" },
                        t.name,
                        t.version.as_deref().or(t.path.as_deref()).unwrap_or("")
                    );
                }
                println!("  git user.email: {}", report.git_email_status);
                for w in &report.warnings {
                    println!("  [WARN] {w}");
                }
                for e in &report.errors {
                    println!("  [ERR ] {e}");
                }
            }
            Ok(if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::Tokens {
            workspace,
            agent,
            gemini_root,
            top,
            json,
        } => {
            let mut homes = agent_homes()?;
            // --gemini-root on its own means "audit that Antigravity folder".
            let agent = agent.or(gemini_root.as_ref().map(|_| AgentArg::Antigravity));
            if let Some(root) = gemini_root {
                homes.gemini = root;
            }
            let agents = homes.select(agent);
            let antigravity = agents
                .contains(&Agent::Antigravity)
                .then(|| run_token_audit(&workspace, &homes.gemini, top));
            let claude = agents
                .contains(&Agent::Claude)
                .then(|| run_claude_token_audit(&workspace, &homes.claude, top));
            if json {
                println!(
                    "{}",
                    serde_json::json!({ "antigravity": antigravity, "claude": claude })
                );
                return Ok(ExitCode::SUCCESS);
            }
            if let Some(report) = antigravity {
                println!(
                    "Antigravity | Per-turn fixed: ~{} tok ({} B) | On-demand docs: ~{} tok | Cached MCP schemas: ~{} tok",
                    report.per_turn_fixed_tokens,
                    report.per_turn_fixed_bytes,
                    report.on_demand_workspace_tokens,
                    report.cached_mcp_schema_tokens
                );
                println!(
                    "  Global AGENTS.md: {} / 24,000 B{} | Workspace AGENTS.md: {} B | Skills: {} | MCPs: {} | Brain chats: {}",
                    report.global_agents_md_bytes,
                    if report.global_agents_md_over_cap {
                        " [OVER CAP]"
                    } else if report.global_agents_md_warn {
                        " [WARN]"
                    } else {
                        ""
                    },
                    report.workspace_agents_md_bytes,
                    report.skills.len(),
                    report.mcp_servers.len(),
                    report.brain_disk.conversations
                );
                println!("Top per-turn token hogs:");
                for h in &report.top_hogs {
                    println!("  ~{:>6} tok ({:>6} B)  {}", h.est_tokens, h.bytes, h.label);
                }
                println!("Recommendations:");
                for r in &report.recommendations {
                    println!("  - {r}");
                }
            }
            if let Some(report) = claude {
                println!(
                    "Claude Code | Loaded every conversation: ~{} tok ({} B) | Skills: {} | Commands: {}",
                    report.per_turn_fixed_tokens,
                    report.per_turn_fixed_bytes,
                    report.skills,
                    report.commands
                );
                println!("  (built-in prompt, plugins and MCP tools are not included)");
                for h in &report.top_hogs {
                    println!("  ~{:>6} tok ({:>6} B)  {}", h.est_tokens, h.bytes, h.label);
                }
                for r in &report.recommendations {
                    println!("  - {r}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
