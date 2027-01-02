//! The `magnetar ports` commands.

use crate::library::{default_library_json, load_library_hints};
use crate::ports::list::{ListOptions, list_ports, render_list};
use crate::ports::model::{CheckReport, KillReport};
use crate::ports::procs::kill_pids;
use crate::ports::tcp::{check_ports, pids_on_port};
use anyhow::{Result, bail};
use clap::Subcommand;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Subcommand)]
pub enum PortsAction {
    /// List the programs that listen on TCP ports; those of Windows itself are only counted
    List {
        /// Only this port, even if it belongs to Windows
        #[arg(long)]
        port: Option<u16>,
        /// Only projects whose name contains this text
        #[arg(long)]
        project: Option<String>,
        /// Also list the ports of Windows itself
        #[arg(long)]
        all: bool,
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
        /// Accepted for older scripts; it never changed anything
        #[arg(long, hide = true)]
        library: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

pub fn run(action: PortsAction) -> Result<ExitCode> {
    match action {
        PortsAction::List {
            port,
            project,
            all,
            library,
            json,
        } => {
            let hints = load_library_hints(library.or_else(default_library_json).as_deref());
            let options = ListOptions {
                port,
                project: project.as_deref(),
                all,
            };
            let report = list_ports(&hints, &options)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!("{}", render_list(&report));
            }
            Ok(ExitCode::SUCCESS)
        }
        PortsAction::Check {
            ports,
            library,
            json,
        } => {
            let hints = load_library_hints(library.or_else(default_library_json).as_deref());
            let report = check_ports(&ports, &hints)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                print_check(&report);
            }
            Ok(exit_code(report.all_free))
        }
        PortsAction::Kill {
            port,
            pid,
            no_tree,
            dry_run,
            library: _,
            json,
        } => {
            let root_pids: Vec<u32> = match (port, pid) {
                (Some(port), None) => pids_on_port(port)?.into_iter().collect(),
                (None, Some(pid)) => vec![pid],
                _ => bail!("Provide either --port <PORT> or --pid <PID>"),
            };
            if let (Some(port), true) = (port, root_pids.is_empty()) {
                bail!("No process found listening on port {port}");
            }
            let report = kill_pids(&root_pids, !no_tree, dry_run)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                print_kill(&report);
            }
            Ok(exit_code(report.ok))
        }
    }
}

fn exit_code(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn print_check(report: &CheckReport) {
    for r in &report.results {
        if r.free {
            println!("  [FREE] port {}", r.port);
            continue;
        }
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

fn print_kill(report: &KillReport) {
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
