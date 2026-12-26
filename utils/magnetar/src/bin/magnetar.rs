use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use magnetar::disk::audit::run_audit;
use magnetar::disk::clean::run_clean;
use magnetar::disk::model::{AuditOptions, CleanScope, CleanSelection};
use magnetar::library::{default_library_json, load_library_hints};
use magnetar::ports::model::ListReport;
use magnetar::ports::procs::kill_pids;
use magnetar::ports::tcp::{check_ports, list_listening_ports};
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
    about = "Magnetar — Windows surgical disk/build/cache/~/.gemini cleaner & Win32 ports/process-tree ops CLI"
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
}

#[derive(Subcommand)]
enum PortsAction {
    /// List active listening TCP ports with PID, process name, exe path, and matched library.json project
    List {
        /// Filter to a specific TCP port
        #[arg(long)]
        port: Option<u16>,
        /// Filter by matched project name substring
        #[arg(long)]
        project: Option<String>,
        /// Override path to library.json
        #[arg(long)]
        library: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Check whether one or more TCP ports are free (exit 0 = all free, exit 1 = conflict)
    Check {
        /// Port number(s) to check
        #[arg(required = true)]
        ports: Vec<u16>,
        /// Override path to library.json
        #[arg(long)]
        library: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Terminate a process (and its child tree by default) by port or PID with system-process protection
    Kill {
        /// Terminate owning process(es) listening on this port
        #[arg(long, conflicts_with = "pid")]
        port: Option<u16>,
        /// Terminate this specific PID
        #[arg(long, conflicts_with = "port")]
        pid: Option<u32>,
        /// Terminate only the target PID instead of its descendant tree
        #[arg(long)]
        no_tree: bool,
        /// Preview the process tree without terminating anything
        #[arg(long, short = 'n')]
        dry_run: bool,
        /// Override path to library.json
        #[arg(long)]
        library: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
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
        Commands::Ports { action } => match action {
            PortsAction::List {
                port,
                project,
                library,
                json,
            } => {
                let lib_path = library.or_else(default_library_json);
                let hints = load_library_hints(lib_path.as_deref());
                let mut listeners = list_listening_ports(&hints)?;
                if let Some(p) = port {
                    listeners.retain(|l| l.port == p);
                }
                if let Some(ref proj) = project {
                    let needle = proj.to_ascii_lowercase();
                    listeners.retain(|l| {
                        l.project
                            .as_deref()
                            .map(|n| n.to_ascii_lowercase().contains(&needle))
                            .unwrap_or(false)
                    });
                }
                let report = ListReport {
                    count: listeners.len(),
                    listeners,
                };
                if json {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    println!("Magnetar ports: {} listening port(s)", report.count);
                    for l in &report.listeners {
                        let proj = l.project.as_deref().unwrap_or("-");
                        println!(
                            "  {:<4} {:>5}  {:<16}  PID {:<6}  {:<24}  [{}]",
                            l.protocol, l.port, l.local_addr, l.pid, l.process_name, proj
                        );
                    }
                }
                Ok(ExitCode::SUCCESS)
            }
            PortsAction::Check {
                ports,
                library,
                json,
            } => {
                let lib_path = library.or_else(default_library_json);
                let hints = load_library_hints(lib_path.as_deref());
                let report = check_ports(&ports, &hints)?;
                if json {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    for r in &report.results {
                        if r.free {
                            println!("  [FREE] port {}", r.port);
                        } else {
                            let owners: Vec<String> = r
                                .owners
                                .iter()
                                .map(|o| {
                                    let proj = o
                                        .project
                                        .as_deref()
                                        .map(|p| format!(" ({p})"))
                                        .unwrap_or_default();
                                    format!("PID {} {}{}", o.pid, o.process_name, proj)
                                })
                                .collect();
                            println!("  [BUSY] port {} -> {}", r.port, owners.join(", "));
                        }
                    }
                }
                Ok(if report.all_free {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                })
            }
            PortsAction::Kill {
                port,
                pid,
                no_tree,
                dry_run,
                library,
                json,
            } => {
                let root_pids: Vec<u32> = match (port, pid) {
                    (Some(p), None) => {
                        let lib_path = library.or_else(default_library_json);
                        let hints = load_library_hints(lib_path.as_deref());
                        let listeners = list_listening_ports(&hints)?;
                        let mut pids: Vec<u32> = listeners
                            .into_iter()
                            .filter(|l| l.port == p)
                            .map(|l| l.pid)
                            .collect();
                        pids.sort_unstable();
                        pids.dedup();
                        if pids.is_empty() {
                            bail!("No process found listening on port {p}");
                        }
                        pids
                    }
                    (None, Some(id)) => vec![id],
                    _ => bail!("Provide either --port <PORT> or --pid <PID>"),
                };

                let report = kill_pids(&root_pids, !no_tree, dry_run)?;
                if json {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    let tag = if report.dry_run { "[DRY RUN] " } else { "" };
                    for t in &report.targets {
                        if t.terminated {
                            println!("{tag}Killed PID {} ({})", t.pid, t.name);
                        } else {
                            println!(
                                "{tag}Skipped PID {} ({}): {}",
                                t.pid,
                                t.name,
                                t.skipped_reason.as_deref().unwrap_or("")
                            );
                        }
                    }
                }
                Ok(if report.ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                })
            }
        },
    }
}
