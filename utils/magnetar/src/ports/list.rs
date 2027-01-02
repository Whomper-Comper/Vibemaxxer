//! The short list behind `magnetar ports list`.

use crate::library::LibraryProjectHint;
use crate::ports::model::{ListReport, ListeningPort};
use crate::ports::procs::belongs_to_windows;
use crate::ports::tcp::list_listening_ports;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

pub struct ListOptions<'a> {
    pub port: Option<u16>,
    /// Part of a project's name.
    pub project: Option<&'a str>,
    /// Also list the ports of Windows itself.
    pub all: bool,
}

pub fn list_ports(hints: &[LibraryProjectHint], options: &ListOptions) -> Result<ListReport> {
    Ok(select(list_listening_ports(hints)?, options))
}

fn select(mut listeners: Vec<ListeningPort>, options: &ListOptions) -> ListReport {
    let wanted = options.project.map(str::to_lowercase);
    listeners.retain(|l| {
        options.port.is_none_or(|port| l.port == port)
            && wanted.as_ref().is_none_or(|name| {
                l.project
                    .as_ref()
                    .is_some_and(|p| p.to_lowercase().contains(name))
            })
    });
    let mut hidden = BTreeSet::new();
    // Whoever asks for one port wants to know who has it, even if it is Windows.
    if !options.all && options.port.is_none() {
        listeners.retain(|l| {
            let windows = belongs_to_windows(l.pid, &l.process_name, l.exe_path.as_deref());
            if windows {
                hidden.insert((l.pid, l.port));
            }
            !windows
        });
    }
    ListReport {
        count: listeners.len(),
        windows_hidden: hidden.len(),
        listeners,
    }
}

/// One line per program. Ports that only this computer can reach stand alone; the others show
/// their address.
pub fn render_list(report: &ListReport) -> String {
    struct Program<'a> {
        ports: BTreeMap<u16, BTreeSet<&'a str>>,
        name: &'a str,
        project: Option<&'a str>,
    }
    let mut programs: BTreeMap<u32, Program> = BTreeMap::new();
    for l in &report.listeners {
        let program = programs.entry(l.pid).or_insert_with(|| Program {
            ports: BTreeMap::new(),
            name: &l.process_name,
            project: None,
        });
        program
            .ports
            .entry(l.port)
            .or_default()
            .insert(&l.local_addr);
        program.project = program.project.or(l.project.as_deref());
    }

    let ports: usize = programs.values().map(|p| p.ports.len()).sum();
    let mut text = match ports {
        0 => "No listening ports".to_string(),
        1 => "1 listening port".to_string(),
        n => format!("{n} listening ports"),
    };
    if report.windows_hidden > 0 {
        text += &format!(
            "; {} more belong to Windows itself (--all shows them)",
            report.windows_hidden
        );
    }

    let mut lines: Vec<(u32, Program)> = programs.into_iter().collect();
    lines.sort_by_key(|(pid, p)| (p.ports.keys().next().copied(), *pid));
    for (pid, program) in lines {
        let ports: Vec<String> = program
            .ports
            .iter()
            .flat_map(|(port, addresses)| show_port(*port, addresses))
            .collect();
        let name = crate::short_name(program.name);
        text += &format!("\n  {}  {name}  PID {pid}", ports.join(" "));
        if let Some(project) = program.project {
            text += &format!("  [{project}]");
        }
    }
    text
}

fn show_port(port: u16, addresses: &BTreeSet<&str>) -> Vec<String> {
    let outside: Vec<&&str> = addresses
        .iter()
        .filter(|a| !a.starts_with("127.") && **a != "::1")
        .collect();
    if outside.is_empty() {
        return vec![port.to_string()];
    }
    // `::` beside `0.0.0.0` is the same server over IPv6.
    let both = addresses.contains("0.0.0.0");
    outside
        .into_iter()
        .filter(|a| !both || **a != "::")
        .map(|a| match a.contains(':') {
            true => format!("[{a}]:{port}"),
            false => format!("{a}:{port}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener(addr: &str, port: u16, pid: u32, name: &str) -> ListeningPort {
        ListeningPort {
            protocol: if addr.contains(':') { "tcp6" } else { "tcp4" }.to_string(),
            local_addr: addr.to_string(),
            port,
            pid,
            parent_pid: None,
            process_name: name.to_string(),
            exe_path: None,
            project: (name == "node.exe").then(|| "Shop".to_string()),
        }
    }

    fn sample() -> Vec<ListeningPort> {
        vec![
            listener("0.0.0.0", 135, 1600, "svchost.exe"),
            listener("::", 135, 1600, "svchost.exe"),
            listener("0.0.0.0", 445, 4, "System"),
            listener("127.0.0.1", 24678, 20, "node.exe"),
            listener("0.0.0.0", 3000, 20, "node.exe"),
            listener("::", 3000, 20, "node.exe"),
            listener("::1", 5173, 30, "ant.exe"),
            listener("::", 8000, 40, "python.exe"),
        ]
    }

    const PLAIN: ListOptions = ListOptions {
        port: None,
        project: None,
        all: false,
    };

    #[test]
    fn windows_is_only_counted_and_each_program_gets_one_line() {
        let report = select(sample(), &PLAIN);
        assert_eq!((report.count, report.windows_hidden), (5, 2));
        assert_eq!(
            render_list(&report),
            "4 listening ports; 2 more belong to Windows itself (--all shows them)\n  \
             0.0.0.0:3000 24678  node  PID 20  [Shop]\n  \
             5173  ant  PID 30\n  \
             [::]:8000  python  PID 40"
        );
    }

    #[test]
    fn all_and_a_single_port_include_windows() {
        let all = select(sample(), &ListOptions { all: true, ..PLAIN });
        assert_eq!((all.count, all.windows_hidden), (8, 0));
        assert!(render_list(&all).contains("0.0.0.0:445  System  PID 4"));

        let one = select(
            sample(),
            &ListOptions {
                port: Some(135),
                ..PLAIN
            },
        );
        assert_eq!((one.count, one.windows_hidden), (2, 0));
        assert_eq!(
            render_list(&one),
            "1 listening port\n  0.0.0.0:135  svchost  PID 1600"
        );
    }

    #[test]
    fn a_project_filter_ignores_case_and_says_when_nothing_matches() {
        let by = |name| {
            let options = ListOptions {
                project: Some(name),
                ..PLAIN
            };
            select(sample(), &options)
        };
        assert_eq!(by("shop").count, 3);
        assert_eq!(render_list(&by("bakery")), "No listening ports");
    }
}
