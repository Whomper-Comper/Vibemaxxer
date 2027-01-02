use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use magnetar::disk::audit::run_audit;
use magnetar::disk::clean::run_clean;
use magnetar::disk::model::{AuditOptions, CleanScope, CleanSelection};
use magnetar::ports::cli::PortsAction;
use magnetar::ps::cli::PsArgs;
use magnetar::wait::cli::WaitArgs;
use std::path::PathBuf;
use std::process::ExitCode;
use toolkit_core::locks::{LockReport, find_locks};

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
    name = "magnetar",
    version,
    about = "Magnetar: waits until something is ready, shows programs and ports, frees disk space"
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
    /// List the programs that hold a file or folder open (exit 0 = none, exit 1 = held)
    Locks {
        /// File or folder; a folder includes everything inside it
        path: PathBuf,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Inspect listening TCP ports, check port availability, or safely kill process trees
    Ports {
        #[command(subcommand)]
        action: PortsAction,
    },
    /// List the programs running from project folders, or stop those of one project
    Ps(PsArgs),
    /// Wait until something is ready (exit 0 = ready, 1 = failed, 3 = timed out)
    Wait(WaitArgs),
}

fn default_user_subdir(parts: &[&str]) -> Option<PathBuf> {
    let mut p =
        PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?);
    for part in parts {
        p.push(part);
    }
    Some(p)
}

fn print_locks(report: &LockReport) {
    let path = report.path.display();
    if report.holders.is_empty() {
        println!("Nothing holds {path} open ({} checked)", report.checked);
    } else {
        println!("Holding {path} open:");
    }
    for h in &report.holders {
        println!("  {} (PID {})", h.name, h.pid);
        for p in &h.paths {
            println!("    {}", p.display());
        }
        if h.total > h.paths.len() {
            println!("    ... and {} more", h.total - h.paths.len());
        }
    }
    if report.unreadable > 0 {
        println!(
            "{} item(s) could not be checked; run as administrator to include them",
            report.unreadable
        );
    }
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
                library_dir: library.or_else(|| Some(toolkit_core::projects::projects_dir())),
                gemini_root: gemini_root.or_else(|| default_user_subdir(&[".gemini"])),
                active_conv,
            };
            let report = run_audit(&opts)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Magnetar audit | Tier 1: {} | Tier 2: {} | Preserved EXEs: {}",
                    report.tier1_human,
                    report.tier2_human,
                    report.preserved_exes.len()
                );
                if let Some(ref d) = report.drive_before {
                    println!(
                        "Drive {} {:.2} GB free / {:.2} GB total",
                        d.drive, d.free_gb, d.total_gb
                    );
                }
                for item in report.items.iter().take(15) {
                    println!(
                        "  [T{}] {:>9}  {}  ({})",
                        item.tier, item.human, item.path, item.note
                    );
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
                library_dir: library.or_else(|| Some(toolkit_core::projects::projects_dir())),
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
                    "{tag}Magnetar clean | Reclaimed: {} ({} item(s)) | Preserved EXEs verified: {}",
                    report.reclaimed_human, report.removed_count, report.preserved_exes_verified
                );
                if !report.skipped_locked.is_empty() {
                    println!("  Skipped locked: {}", report.skipped_locked.len());
                }
            }
            Ok(if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::Locks { path, json } => {
            let report =
                find_locks(&path).with_context(|| format!("Cannot check {}", path.display()))?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                print_locks(&report);
            }
            Ok(if report.holders.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::Ports { action } => magnetar::ports::cli::run(action),
        Commands::Ps(args) => magnetar::ps::cli::run(args),
        Commands::Wait(args) => magnetar::wait::cli::run(args),
    }
}
