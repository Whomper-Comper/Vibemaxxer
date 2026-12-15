use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use et::doctor::run_doctor;
use et::env_check::audit_env_files;
use et::sync_check::{
    check_sync_status, default_agent_instructions_source, default_gemini_root,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "et",
    version,
    about = "ET (Env Tools) — secret-safe .env key diff, ~/.gemini sync-drift checker, and toolchain doctor"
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
}

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Env { dir, json } => {
            let report = audit_env_files(&dir)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!("ET env [{}] root={}", if report.ok { "OK" } else { "ISSUES" }, report.root);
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
            Ok(if report.ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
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
                    "ET sync-status [{}] checked={} agents_md={} bytes",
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
                println!("ET doctor [{}] root={}", if report.ok { "OK" } else { "ERRORS" }, report.root);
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
            Ok(if report.ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
    }
}
