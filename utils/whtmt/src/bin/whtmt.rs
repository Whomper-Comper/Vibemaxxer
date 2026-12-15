use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use whtmt::audit::{default_gemini_root, run_whtmt_audit};

#[derive(Parser)]
#[command(
    name = "whtmt",
    version,
    about = "WHTMT? (What Happened To My Tokens?) — Antigravity per-turn context, skill, MCP & brain auditor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Measure per-turn fixed prompt overhead, workspace docs, MCP schemas, and ~/.gemini brain storage
    Audit {
        /// Target workspace directory
        #[arg(default_value = ".")]
        workspace: PathBuf,
        /// Override ~/.gemini directory
        #[arg(long)]
        gemini_root: Option<PathBuf>,
        /// Number of top token hogs to highlight
        #[arg(long, default_value_t = 10)]
        top: usize,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Audit {
            workspace,
            gemini_root,
            top,
            json,
        } => {
            let gem = match gemini_root.or_else(default_gemini_root) {
                Some(p) => p,
                None => bail!("Could not resolve ~/.gemini directory; pass --gemini-root <dir>."),
            };
            let report = run_whtmt_audit(&workspace, &gem, top);
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "WHTMT? audit | Per-turn fixed: ~{} tokens ({} B) | On-demand docs: ~{} tokens",
                    report.per_turn_fixed_tokens,
                    report.per_turn_fixed_bytes,
                    report.on_demand_workspace_tokens
                );
                println!(
                    "  Global AGENTS.md : {} / 24,000 B{} | Skills: {} | MCP caches: {} | Brain chats: {}",
                    report.global_agents_md_bytes,
                    if report.global_agents_md_over_cap {
                        " [OVER CAP]"
                    } else if report.global_agents_md_warn {
                        " [WARN]"
                    } else {
                        ""
                    },
                    report.skills.len(),
                    report.mcp_servers.len(),
                    report.brain_disk.conversations
                );
                println!("Top token hogs:");
                for h in &report.top_hogs {
                    println!("  ~{:>6} tok ({:>6} B)  {}", h.est_tokens, h.bytes, h.label);
                }
                println!("Recommendations:");
                for r in &report.recommendations {
                    println!("  - {r}");
                }
            }
        }
    }
    Ok(())
}
