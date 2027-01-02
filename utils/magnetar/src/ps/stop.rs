//! Stops the programs of one project.

use crate::ports::model::ProcessInfo;
use crate::ports::procs::{end_programs, parent_of, snapshot_processes};
use crate::ps::Running;
use anyhow::Result;
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;

/// Something may start a program again when it ends, so look again this many times.
const ROUNDS: usize = 3;
/// How long that usually takes.
const RESTART: Duration = Duration::from_millis(300);

#[derive(Debug, Default, Serialize)]
pub struct StopReport {
    pub ok: bool,
    pub dry_run: bool,
    /// What was stopped or, with `dry_run`, would be.
    pub stopped: Vec<Running>,
    /// Run by an agent for itself.
    pub left_alone: Vec<Running>,
    pub failed: Vec<Failure>,
    pub freed_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct Failure {
    pub pid: u32,
    pub name: String,
    pub reason: String,
}

/// `running` lists the programs of the project as they are now. It is asked again after stopping,
/// because others may have been started meanwhile.
pub fn stop(
    mut running: impl FnMut() -> Result<Vec<Running>>,
    dry_run: bool,
) -> Result<StopReport> {
    let mut report = StopReport {
        dry_run,
        ..StopReport::default()
    };
    let mut tried = HashSet::new();
    for round in 0..=ROUNDS {
        let (tools, mut programs): (Vec<_>, Vec<_>) =
            running()?.into_iter().partition(|p| p.agent_tool);
        report.left_alone = tools;
        // What could not be ended will not end the second time either.
        programs.retain(|p| !tried.contains(&(p.pid, p.members[0].0.started)));
        if programs.is_empty() {
            break;
        }
        if round == ROUNDS {
            for program in programs {
                report.failed.push(Failure {
                    pid: program.pid,
                    reason: format!("{} keeps starting it again", starter(&program)?),
                    name: program.program,
                });
            }
            break;
        }
        for program in programs {
            // The program first, then what it started, so that it cannot start it again.
            let members: Vec<ProcessInfo> = program.members.iter().map(|m| m.0.clone()).collect();
            tried.extend(members.iter().map(|m| (m.pid, m.started)));
            let results = end_programs(&members, dry_run);
            let mut stopped = true;
            for (result, (_, memory)) in results.into_iter().zip(&program.members) {
                if result.terminated || dry_run {
                    report.freed_bytes += memory;
                    continue;
                }
                stopped &= result.pid != program.pid;
                report.failed.push(Failure {
                    pid: result.pid,
                    name: result.name,
                    reason: result.skipped_reason.unwrap_or_default(),
                });
            }
            if stopped {
                report.stopped.push(program);
            }
        }
        if dry_run {
            break;
        }
        std::thread::sleep(RESTART);
    }
    report.ok = report.failed.is_empty();
    Ok(report)
}

fn starter(program: &Running) -> Result<String> {
    let all = snapshot_processes()?;
    let parent = program.members.first().and_then(|m| parent_of(&m.0, &all));
    Ok(match parent {
        Some(parent) => format!("{} (PID {})", crate::short_name(&parent.name), parent.pid),
        None => "something".to_string(),
    })
}
