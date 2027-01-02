//! The programs that run from project folders, and how to stop those of one project.

pub mod cli;
pub mod details;
pub mod kind;
pub mod label;
mod names;
pub mod projects;
pub mod stop;
pub mod tree;

use crate::ports::model::ProcessInfo;
use crate::ports::procs::{belongs_to_windows, snapshot_processes};
use crate::ports::tcp::ports_by_pid;
use crate::ps::projects::Projects;
use crate::ps::tree::{Group, Tree};
use anyhow::Result;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

/// A program with everything it started.
#[derive(Debug, Clone, Serialize)]
pub struct Running {
    /// The id of its project.
    pub project: String,
    pub program: String,
    pub pid: u32,
    pub memory_bytes: u64,
    pub age_seconds: Option<u64>,
    pub ports: BTreeSet<u16>,
    /// How many programs it started.
    pub children: usize,
    /// An agent runs it for itself; `--stop` leaves it alone.
    pub agent_tool: bool,
    pub exe_path: Option<String>,
    /// The program and what it started, each with its memory. Parents come before children.
    #[serde(skip)]
    pub members: Vec<(ProcessInfo, u64)>,
}

/// Lists what runs from these projects, or from all: the project that uses most memory first, and
/// in it the program that uses most.
pub fn running(projects: &Projects, selected: Option<&[usize]>) -> Result<Vec<Running>> {
    let programs = snapshot_processes()?;
    let ports = ports_by_pid()?;
    let details = programs
        .values()
        .filter(|p| !belongs_to_windows(p.pid, &p.name, p.exe_path.as_deref()))
        .filter_map(|p| Some((p.pid, details::read(p)?)))
        .collect();
    let tree = Tree::new(&programs, &details, &ports, projects, std::process::id());

    let now = windows_now();
    let describe = |group: Group| {
        let top = &programs[&group.pids[0]];
        let members: Vec<(ProcessInfo, u64)> = group
            .pids
            .iter()
            .map(|pid| {
                (
                    programs[pid].clone(),
                    details.get(pid).map_or(0, |d| d.memory),
                )
            })
            .collect();
        let project = projects.get(group.project);
        let args = details.get(&top.pid).map_or(&[][..], |d| d.args.as_slice());
        Running {
            project: project.id.clone(),
            program: label::label(&top.name, args, project.folder()),
            pid: top.pid,
            memory_bytes: members.iter().map(|m| m.1).sum(),
            age_seconds: top
                .started
                .map(|at| now.saturating_sub(at) / UNITS_PER_SECOND),
            ports: group
                .pids
                .iter()
                .filter_map(|pid| ports.get(pid))
                .flatten()
                .copied()
                .collect(),
            children: members.len() - 1,
            agent_tool: group.agent_tool,
            exe_path: top.exe_path.clone(),
            members,
        }
    };
    let mut found: Vec<Running> = tree
        .groups()
        .into_iter()
        .filter(|group| selected.is_none_or(|wanted| wanted.contains(&group.project)))
        .map(describe)
        .collect();
    sort_by_size(&mut found);
    Ok(found)
}

fn sort_by_size(found: &mut [Running]) {
    let mut totals: HashMap<String, u64> = HashMap::new();
    for program in found.iter() {
        *totals.entry(program.project.clone()).or_default() += program.memory_bytes;
    }
    found.sort_by(|a, b| {
        totals[&b.project]
            .cmp(&totals[&a.project])
            .then_with(|| a.project.cmp(&b.project))
            .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
            .then_with(|| a.pid.cmp(&b.pid))
    });
}

const UNITS_PER_SECOND: u64 = 10_000_000;

/// The time in the unit Windows uses for the start of a program: 100 ns since 1601.
fn windows_now() -> u64 {
    const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    SECONDS_FROM_1601_TO_1970 * UNITS_PER_SECOND + (now.as_nanos() / 100) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_project_and_its_largest_program_come_first() {
        let program = |project: &str, pid: u32, memory: u64| Running {
            project: project.into(),
            program: "x".into(),
            pid,
            memory_bytes: memory,
            age_seconds: None,
            ports: BTreeSet::new(),
            children: 0,
            agent_tool: false,
            exe_path: None,
            members: Vec::new(),
        };
        let mut found = vec![
            program("small", 1, 50),
            program("big", 2, 30),
            program("big", 3, 40),
        ];
        sort_by_size(&mut found);
        assert_eq!(found.iter().map(|p| p.pid).collect::<Vec<_>>(), [3, 2, 1]);
    }

    #[cfg(windows)]
    #[test]
    fn the_clock_matches_the_start_times_of_windows() {
        let me = snapshot_processes().unwrap().remove(&std::process::id());
        let started = me.unwrap().started.unwrap();
        let age = windows_now().checked_sub(started).unwrap() / UNITS_PER_SECOND;
        assert!(age < 3600, "this test has been running for {age} s");
    }
}
