use a_sock::audit::run_audit;
use a_sock::clean::run_clean;
use a_sock::model::{AuditOptions, CleanScope, CleanSelection};
use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Clone, Copy, ValueEnum)]
enum ScopeArg {
    Repo,
    Gemini,
    Caches,
    All,
}

impl From<ScopeArg> for CleanScope {
    fn from(s: ScopeArg) -> Self {
        match s {
            ScopeArg::Repo => CleanScope::Repo,
            ScopeArg::Gemini => CleanScope::Gemini,
            ScopeArg::Caches => CleanScope::Caches,
            ScopeArg::All => CleanScope::All,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "a-sock",
    version,
    about = "A SOCK (Agentic Speedy cOdebase Cleaner Kit) — parallel, junction-safe surgical cleaner"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Read-only tiered audit of surgical builds, logs, dev caches, and ~/.gemini bloat
    Audit {
        #[arg(long, value_enum, default_value_t = ScopeArg::Repo)]
        scope: ScopeArg,
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[arg(long)]
        library: Option<PathBuf>,
        #[arg(long)]
        gemini_root: Option<PathBuf>,
        #[arg(long)]
        active_conv: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Execute only explicitly approved cleanup categories (never deletes by default)
    Clean {
        #[arg(long, value_enum, default_value_t = ScopeArg::Repo)]
        scope: ScopeArg,
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[arg(long)]
        library: Option<PathBuf>,
        #[arg(long)]
        gemini_root: Option<PathBuf>,
        #[arg(long)]
        active_conv: Option<String>,
        /// Select all Tier 1 defaults (--builds --logs --caches)
        #[arg(long)]
        tier1: bool,
        #[arg(long)]
        builds: bool,
        #[arg(long)]
        logs: bool,
        #[arg(long)]
        caches: bool,
        #[arg(long)]
        gemini_media: bool,
        #[arg(long)]
        gemini_scratch: bool,
        #[arg(long)]
        gemini_backups: bool,
        #[arg(long)]
        cargo_cache: bool,
        #[arg(long)]
        shader_cache: bool,
        #[arg(long, short = 'n')]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

fn default_user_subdir(parts: &[&str]) -> Option<PathBuf> {
    let mut p = PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?);
    for part in parts {
        p.push(part);
    }
    Some(p)
}

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Audit {
            scope,
            repo,
            library,
            gemini_root,
            active_conv,
            json,
        } => {
            let opts = AuditOptions {
                scope: scope.into(),
                repo_dir: repo,
                library_dir: library.or_else(|| default_user_subdir(&["Downloads", "Antigravity"])),
                gemini_root: gemini_root.or_else(|| default_user_subdir(&[".gemini"])),
                active_conv,
            };
            let report = run_audit(&opts)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "A SOCK audit | Tier 1: {} | Tier 2: {} | Preserved EXEs: {}",
                    report.tier1_human,
                    report.tier2_human,
                    report.preserved_exes.len()
                );
                if let Some(ref d) = report.drive_before {
                    println!("Drive {} {:.2} GB free / {:.2} GB total", d.drive, d.free_gb, d.total_gb);
                }
                for item in report.items.iter().take(15) {
                    println!("  [T{}] {:>9}  {}  ({})", item.tier, item.human, item.path, item.note);
                }
                if report.items.len() > 15 {
                    println!("  ... (+{} more items)", report.items.len() - 15);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Clean {
            scope,
            repo,
            library,
            gemini_root,
            active_conv,
            tier1,
            builds,
            logs,
            caches,
            gemini_media,
            gemini_scratch,
            gemini_backups,
            cargo_cache,
            shader_cache,
            dry_run,
            json,
        } => {
            let opts = AuditOptions {
                scope: scope.into(),
                repo_dir: repo,
                library_dir: library.or_else(|| default_user_subdir(&["Downloads", "Antigravity"])),
                gemini_root: gemini_root.or_else(|| default_user_subdir(&[".gemini"])),
                active_conv,
            };
            let sel = CleanSelection {
                builds: tier1 || builds,
                logs: tier1 || logs,
                caches: tier1 || caches,
                gemini_media,
                gemini_scratch,
                gemini_backups,
                cargo_cache,
                shader_cache,
                dry_run,
            };
            let report = run_clean(&opts, &sel)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                let tag = if report.dry_run { "[DRY RUN] " } else { "" };
                println!(
                    "{tag}A SOCK clean | Reclaimed: {} ({} item(s)) | Preserved EXEs verified: {}",
                    report.reclaimed_human, report.removed_count, report.preserved_exes_verified
                );
                if !report.skipped_locked.is_empty() {
                    println!("  Skipped locked: {}", report.skipped_locked.len());
                }
            }
            Ok(if report.ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
    }
}
