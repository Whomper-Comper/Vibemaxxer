//! The `magnetar ps` command.

use crate::ps::projects::Projects;
use crate::ps::stop::{StopReport, stop};
use crate::ps::{Running, running};
use anyhow::Result;
use clap::Args;
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;
use toolkit_core::paths::format_bytes;

#[derive(Args)]
pub struct PsArgs {
    /// Library id, name or folder of a project (default: all projects)
    project: Option<String>,
    /// Stop the project's programs; agents, editors, terminals and Windows are never touched
    #[arg(long, requires = "project")]
    stop: bool,
    /// With --stop: only show what would be stopped
    #[arg(long, short = 'n', requires = "stop")]
    dry_run: bool,
    /// Override path to library.json
    #[arg(long)]
    library: Option<PathBuf>,
    /// Emit compact JSON
    #[arg(long)]
    json: bool,
}

pub fn run(args: PsArgs) -> Result<ExitCode> {
    let mut projects = Projects::load(args.library.as_deref());
    let selected = match args.project.as_deref().map(|name| projects.select(name)) {
        Some(Ok(selected)) => Some(selected),
        Some(Err(error)) => return Ok(wrong_usage(&format!("{error:#}"))),
        None => None,
    };
    if !args.stop {
        let programs = running(&projects, selected.as_deref())?;
        if args.json {
            let memory: u64 = programs.iter().map(|p| p.memory_bytes).sum();
            let report = json!({
                "count": programs.len(),
                "memory_bytes": memory,
                "programs": programs,
            });
            println!("{report}");
        } else {
            let one = selected.as_deref().filter(|s| s.len() == 1);
            println!(
                "{}",
                show(&programs, one.map(|s| projects.get(s[0]).id.as_str()))
            );
        }
        return Ok(ExitCode::SUCCESS);
    }

    let selected = selected.unwrap_or_default();
    if let Some(problem) = projects.stop_problem(&selected) {
        return Ok(wrong_usage(&problem));
    }
    let report = stop(|| running(&projects, Some(&selected)), args.dry_run)?;
    if args.json {
        println!("{}", serde_json::to_string(&report)?);
    } else {
        println!("{}", show_stopped(&report, &projects.get(selected[0]).id));
    }
    Ok(if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn wrong_usage(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

/// One line per program, under its project. `only` is the project that was asked for.
fn show(programs: &[Running], only: Option<&str>) -> String {
    if programs.is_empty() {
        return match only {
            Some(project) => format!("No programs are running from {project}"),
            None => "No programs are running from project folders".to_string(),
        };
    }
    let memory = format_bytes(programs.iter().map(|p| p.memory_bytes).sum());
    let count = count(programs.len());
    if let Some(project) = only {
        return format!("{project}: {count}, {memory}{}", lines(programs));
    }
    let mut text = format!("{count}, {memory}");
    for group in programs.chunk_by(|a, b| a.project == b.project) {
        text += &format!("\n{}{}", group[0].project, lines(group));
    }
    text
}

fn show_stopped(report: &StopReport, project: &str) -> String {
    let (count, memory) = (
        count(report.stopped.len()),
        format_bytes(report.freed_bytes),
    );
    let mut text = match (report.stopped.is_empty(), report.dry_run) {
        (true, _) if report.failed.is_empty() => format!("Nothing to stop in {project}"),
        (true, _) => format!("Nothing was stopped in {project}"),
        (false, true) => format!("Would stop {count} of {project} and free {memory}:"),
        (false, false) => format!("Stopped {count} of {project}, {memory} freed:"),
    };
    text += &lines(&report.stopped);
    for failure in &report.failed {
        text += &format!(
            "\nNot stopped: PID {}  {}: {}",
            failure.pid, failure.name, failure.reason
        );
    }
    if !report.left_alone.is_empty() {
        text += "\nLeft alone:";
        text += &lines(&report.left_alone);
    }
    text
}

fn count(programs: usize) -> String {
    match programs {
        1 => "1 program".to_string(),
        n => format!("{n} programs"),
    }
}

fn lines(programs: &[Running]) -> String {
    programs
        .iter()
        .map(|p| format!("\n  {}", line(p)))
        .collect()
}

fn line(program: &Running) -> String {
    let mut parts = vec![
        format!("PID {}", program.pid),
        format_bytes(program.memory_bytes),
    ];
    parts.extend(program.age_seconds.map(show_age));
    if !program.ports.is_empty() {
        let ports: Vec<String> = program
            .ports
            .iter()
            .map(|port| format!(":{port}"))
            .collect();
        parts.push(ports.join(" "));
    }
    parts.push(program.program.clone());
    if program.agent_tool {
        parts.push("(an agent's own tool)".to_string());
    }
    parts.join("  ")
}

fn show_age(seconds: u64) -> String {
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86400);
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{seconds}s"),
        (0, 0, _) => format!("{minutes}m"),
        (0, _, _) => format!("{hours}h{}m", minutes % 60),
        _ => format!("{days}d{}h", hours % 24),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn program(project: &str, pid: u32, megabytes: u64) -> Running {
        Running {
            project: project.into(),
            program: "ant dev.ts".into(),
            pid,
            memory_bytes: megabytes << 20,
            age_seconds: Some(7500),
            ports: BTreeSet::new(),
            children: 0,
            agent_tool: false,
            exe_path: None,
            members: Vec::new(),
        }
    }

    #[test]
    fn programs_are_listed_under_their_project_with_a_total() {
        let mut server = program("web/shop", 20, 300);
        server.ports = BTreeSet::from([3000, 24678]);
        let mut tool = program("ai/helper", 30, 40);
        tool.agent_tool = true;
        assert_eq!(
            show(&[server.clone(), program("web/shop", 24, 20), tool], None),
            "3 programs, 360 MB\n\
             web/shop\n  \
             PID 20  300 MB  2h5m  :3000 :24678  ant dev.ts\n  \
             PID 24  20.0 MB  2h5m  ant dev.ts\n\
             ai/helper\n  \
             PID 30  40.0 MB  2h5m  ant dev.ts  (an agent's own tool)"
        );
        assert_eq!(
            show(&[server], Some("web/shop")),
            "web/shop: 1 program, 300 MB\n  PID 20  300 MB  2h5m  :3000 :24678  ant dev.ts"
        );
    }

    #[test]
    fn it_says_plainly_that_nothing_runs() {
        assert_eq!(
            show(&[], None),
            "No programs are running from project folders"
        );
        assert_eq!(
            show(&[], Some("web/shop")),
            "No programs are running from web/shop"
        );
        let nothing = StopReport::default();
        assert_eq!(
            show_stopped(&nothing, "web/shop"),
            "Nothing to stop in web/shop"
        );
    }

    #[test]
    fn ages_are_short() {
        for (seconds, want) in [
            (5, "5s"),
            (60, "1m"),
            (3600, "1h0m"),
            (7500, "2h5m"),
            (90_000, "1d1h"),
        ] {
            assert_eq!(show_age(seconds), want);
        }
    }
}
