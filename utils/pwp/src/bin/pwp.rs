use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use pwp::library::{default_library_json, load_library_hints};
use pwp::model::ListReport;
use pwp::ports::{check_ports, list_listening_ports};
use pwp::procs::kill_pids;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "pwp",
    version,
    about = "PwP (Ports & Processes Watcher) — native Win32 listening-port watcher & safe process-tree killer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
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

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::List {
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
                println!("PwP list: {} listening port(s)", report.count);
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
        Commands::Check {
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
        Commands::Kill {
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
            Ok(if report.ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
    }
}
