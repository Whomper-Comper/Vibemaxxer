//! Decides which running programs belong to which project, and what belongs together.
//!
//! It works on a list of programs, so every rule can be tested without running anything.

use crate::ports::model::ProcessInfo;
use crate::ports::procs::parent_of;
use crate::ps::details::Details;
use crate::ps::kind::{Facts, Kind, is_headless, kind_of, runs_scripts_without_console};
use crate::ps::projects::Projects;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use toolkit_core::paths::norm_key;

/// No real chain of programs is this long.
const MAX_DEPTH: usize = 64;

/// A program together with the programs it started.
#[derive(Debug)]
pub struct Group {
    pub project: usize,
    /// An agent runs it for itself, for example as an MCP server.
    pub agent_tool: bool,
    /// The program itself, then what it started. A parent always comes before its children.
    pub pids: Vec<u32>,
}

/// Who a program works for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// The person who started it, also through an agent's shell.
    Person,
    Agent,
    Editor,
}

pub struct Tree<'a> {
    programs: &'a HashMap<u32, ProcessInfo>,
    details: &'a HashMap<u32, Details>,
    ports: &'a HashMap<u32, BTreeSet<u16>>,
    projects: &'a Projects,
    children: HashMap<u32, Vec<u32>>,
    kinds: HashMap<u32, Kind>,
    /// Magnetar and the programs that started it.
    callers: HashSet<u32>,
}

impl<'a> Tree<'a> {
    pub fn new(
        programs: &'a HashMap<u32, ProcessInfo>,
        details: &'a HashMap<u32, Details>,
        ports: &'a HashMap<u32, BTreeSet<u16>>,
        projects: &'a Projects,
        own_pid: u32,
    ) -> Self {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for program in programs.values() {
            if let Some(parent) = parent_of(program, programs) {
                children.entry(parent.pid).or_default().push(program.pid);
            }
        }
        children.values_mut().for_each(|pids| pids.sort_unstable());
        let mut tree = Self {
            programs,
            details,
            ports,
            projects,
            children,
            kinds: HashMap::new(),
            callers: callers(programs, own_pid),
        };
        tree.kinds = programs.values().map(|p| (p.pid, tree.sort(p))).collect();
        tree
    }

    /// The programs that count, each with everything it started.
    pub fn groups(&self) -> Vec<Group> {
        let places: HashMap<u32, (usize, For)> = self
            .programs
            .values()
            .filter_map(|p| Some((p.pid, (self.project_of(p)?, self.works_for(p)))))
            .collect();

        let mut groups: BTreeMap<u32, Group> = BTreeMap::new();
        for (&pid, &(project, works_for)) in &places {
            if works_for == For::Editor {
                continue;
            }
            groups.entry(self.top(pid, &places)).or_insert(Group {
                project,
                agent_tool: works_for == For::Agent,
                pids: Vec::new(),
            });
        }
        for (&top, group) in &mut groups {
            self.collect(top, top, &places, &mut group.pids);
        }
        groups.into_values().collect()
    }

    fn sort(&self, program: &ProcessInfo) -> Kind {
        let exe = program.exe_path.as_deref();
        let kind = kind_of(&Facts {
            pid: program.pid,
            name: &program.name,
            exe,
            args: self.args(program.pid),
            in_project: self.project_by_file(program).is_some(),
        });
        // A browser runs as many programs. The first one tells whether a person or a test uses it.
        if kind == Kind::Browser
            && let Some(parent) = parent_of(program, self.programs)
            && parent.name == program.name
        {
            return self.sort(parent);
        }
        kind
    }

    fn args(&self, pid: u32) -> &[String] {
        self.details.get(&pid).map_or(&[], |d| d.args.as_slice())
    }

    fn kind(&self, pid: u32) -> Kind {
        self.kinds.get(&pid).copied().unwrap_or(Kind::System)
    }

    /// The programs above this one, the nearest first.
    fn above(&self, program: &'a ProcessInfo) -> impl Iterator<Item = &'a ProcessInfo> {
        let next = |p: &&'a ProcessInfo| parent_of(p, self.programs);
        std::iter::successors(Some(program), next)
            .skip(1)
            .take(MAX_DEPTH)
    }

    /// The project a program's own file lies in.
    fn project_by_file(&self, program: &ProcessInfo) -> Option<usize> {
        let path = program.exe_path.as_deref()?;
        self.projects.find(&norm_key(Path::new(path)))
    }

    /// The project of a program: where its file lies, otherwise the first file or folder of a
    /// project on its command line, otherwise its working folder.
    fn project_of(&self, program: &ProcessInfo) -> Option<usize> {
        if self.callers.contains(&program.pid) || self.kind(program.pid) != Kind::Program {
            return None;
        }
        if let Some(project) = self.project_by_file(program) {
            return Some(project);
        }
        let details = self.details.get(&program.pid)?;
        // An editor, a viewer or an office program that has something from a project open.
        if details.windowed
            && !runs_scripts_without_console(&program.name)
            && !is_headless(&details.args)
        {
            return None;
        }
        // The ssh that Git starts for a push or a fetch.
        let parent = parent_of(program, self.programs);
        if parent.is_some_and(|p| self.kind(p.pid) == Kind::Git) {
            return None;
        }
        let folder = details.folder.as_deref();
        let mut args = details.args.iter().skip(1);
        args.find_map(|arg| self.project_in_argument(arg, folder))
            .or_else(|| self.projects.locate(folder?))
    }

    fn project_in_argument(&self, arg: &str, folder: Option<&str>) -> Option<usize> {
        // Also `--config=C:\...`
        let values = [Some(arg), arg.split_once('=').map(|(_, value)| value)];
        values.into_iter().flatten().find_map(|value| {
            let is_absolute = value.get(1..3).is_some_and(|s| s == ":\\" || s == ":/");
            if is_absolute {
                return self.projects.locate(value);
            }
            if value.is_empty() || value.starts_with('-') || value.contains(':') {
                return None;
            }
            let path = std::path::absolute(Path::new(folder?).join(value)).ok()?;
            let project = self.projects.find(&norm_key(&path))?;
            // `run` in `npm run dev` is a word, unless there is a file with that name.
            path.exists().then_some(project)
        })
    }

    /// Agents and editors start helpers for themselves. What they run through a shell, a person
    /// or the agent's task asked for.
    fn works_for(&self, program: &'a ProcessInfo) -> For {
        let mut below = program;
        for above in self.above(program) {
            match self.kind(above.pid) {
                Kind::LanguageServer => return For::Editor,
                Kind::Agent if self.is_own_tool(below.pid) => return For::Agent,
                Kind::Agent | Kind::Editor | Kind::ShellCommand | Kind::Terminal => break,
                _ => below = above,
            }
        }
        For::Person
    }

    /// Whether an agent started this directly for itself. Launchers such as npx always go through
    /// `cmd /c`, and some agents run every command that way, so there the rest has to tell: a
    /// server with a port is the project's unless it is about MCP.
    fn is_own_tool(&self, pid: u32) -> bool {
        if self.kind(pid) != Kind::CmdCommand {
            return true;
        }
        let mut open = vec![pid];
        let mut started = HashSet::new();
        while let Some(pid) = open.pop() {
            let behind_shell = matches!(
                self.kind(pid),
                Kind::ShellCommand | Kind::Terminal | Kind::Agent
            );
            if !behind_shell && started.insert(pid) {
                open.extend(self.children.get(&pid).into_iter().flatten());
            }
        }
        let about_mcp = |pid: &u32| {
            let mut args = self.args(*pid).iter();
            args.any(|arg| arg.to_ascii_lowercase().contains("mcp"))
        };
        started.iter().any(about_mcp) || !started.iter().any(|pid| self.ports.contains_key(pid))
    }

    /// The first program of the group this one belongs to.
    fn top(&self, pid: u32, places: &HashMap<u32, (usize, For)>) -> u32 {
        let mut top = pid;
        for above in self.above(&self.programs[&pid]) {
            match places.get(&above.pid) {
                Some(place) if *place == places[&pid] => top = above.pid,
                Some(_) => break,
                None if self.goes_with_its_parent(above.pid) => {}
                None => break,
            }
        }
        top
    }

    /// Adds a program and what it started. Anything that stands for itself is left out, together
    /// with what it started.
    fn collect(
        &self,
        pid: u32,
        top: u32,
        places: &HashMap<u32, (usize, For)>,
        pids: &mut Vec<u32>,
    ) {
        let belongs = match places.get(&pid) {
            Some(place) => *place == places[&top],
            None => self.goes_with_its_parent(pid),
        };
        if !belongs || pids.contains(&pid) {
            return;
        }
        pids.push(pid);
        for &child in self.children.get(&pid).into_iter().flatten() {
            self.collect(child, top, places, pids);
        }
    }

    /// True for a program that has no project of its own and may be counted, and stopped, with
    /// the one that started it. Never an agent, editor, browser, terminal, Git or Windows.
    fn goes_with_its_parent(&self, pid: u32) -> bool {
        let kind = self.kind(pid);
        !self.callers.contains(&pid)
            && matches!(kind, Kind::Program | Kind::ShellCommand | Kind::CmdCommand)
    }
}

/// Magnetar and everything above it. In doubt a program counts as a caller, because callers are
/// never stopped.
fn callers(programs: &HashMap<u32, ProcessInfo>, own_pid: u32) -> HashSet<u32> {
    let mut callers = HashSet::from([own_pid]);
    let mut current = programs.get(&own_pid);
    while let Some(program) = current {
        current = programs.get(&program.parent_pid).filter(|parent| {
            let too_young =
                matches!((parent.started, program.started), (Some(p), Some(c)) if p > c);
            !too_young && callers.insert(parent.pid)
        });
    }
    callers
}

#[cfg(test)]
mod tests;
