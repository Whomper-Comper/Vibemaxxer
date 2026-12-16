use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use pharos::common::default_gemini_root;
use pharos::doctor::run_doctor;
use pharos::env_check::audit_env_files;
use pharos::sync_check::{check_sync_status, default_agent_instructions_source};
use pharos::tokens::run_token_audit;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "pharos",
    version,
    about = "Pharos — read-only .env diff, ~/.gemini sync-drift check, toolchain doctor & Antigravity token auditor"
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
    /// BLAKE3 hash comparison between Agent-Instructions/ + actions/ and ~/.gemini/
    SyncStatus {
        /// Path to Agent-Instructions source directory
        #[arg(long)]
        source: Option<PathBuf>,
        /// Path to ~/.gemini target directory
        #[arg(long)]
        target: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Check toolchains, git noreply email, MCP config paths, and .venv health
    Doctor {
        /// Target repository directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Also scan project .venv folders listed in Downloads/Antigravity/library.json
        #[arg(long)]
        scan_library: bool,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Audit per-turn prompt overhead, skill headers, MCP schemas, and ~/.gemini brain storage
    Tokens {
        /// Target workspace directory
        #[arg(default_value = ".")]
        workspace: PathBuf,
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
                        "  {} | env={} | example={} | missing={} | extra={} | empty={} | gitignored={:?}",
                        p.dir,
                        p.env_file.as_deref().unwrap_or("none"),
                        p.example_file.as_deref().unwrap_or("none"),
                        p.missing_in_env.len(),
                        p.extra_in_env.len(),
                        p.empty_keys.len(),
                        p.gitignored
                    );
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
            target,
            json,
        } => {
            let src = match source.or_else(default_agent_instructions_source) {
                Some(p) => p,
                None => bail!("Could not locate Agent-Instructions source; pass --source <dir>."),
            };
            let tgt = match target.or_else(default_gemini_root) {
                Some(p) => p,
                None => bail!("Could not locate ~/.gemini target; pass --target <dir>."),
            };
            let report = check_sync_status(&src, &tgt)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Pharos sync-status [{}] checked={} agents_md={} bytes",
                    if report.in_sync { "IN SYNC" } else { "DRIFT" },
                    report.checked_files,
                    report.agents_md_bytes
                );
                for m in &report.modified {
                    println!("  [modified] {m}");
                }
                for m in &report.missing_in_target {
                    println!("  [missing ] {m}");
                }
                for e in &report.extra_in_managed {
                    println!("  [extra   ] {e}");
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
            json,
        } => {
            let report = run_doctor(&dir, scan_library, None)?;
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
            gemini_root,
            top,
            json,
        } => {
            let gem = match gemini_root.or_else(default_gemini_root) {
                Some(p) => p,
                None => bail!("Could not resolve ~/.gemini directory; pass --gemini-root <dir>."),
            };
            let report = run_token_audit(&workspace, &gem, top);
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Pharos tokens | Per-turn fixed: ~{} tok ({} B) | On-demand docs: ~{} tok | Cached MCP schemas: ~{} tok",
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
            Ok(ExitCode::SUCCESS)
        }
    }
}
