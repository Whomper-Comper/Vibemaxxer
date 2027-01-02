//! Waits until a program has ended.

use crate::ports::procs::list_programs;
use crate::short_name;
use crate::wait::State;
use anyhow::Result;

pub enum ExitWatch {
    /// A program that was running when the wait began. The open handle keeps Windows from giving
    /// its PID to another program meanwhile.
    #[cfg(windows)]
    Program {
        pid: u32,
        name: String,
        process: std::os::windows::io::OwnedHandle,
    },
    /// A PID this user may not open, so only the list of programs can tell.
    Listed {
        pid: u32,
        name: String,
    },
    Name(String),
    Gone(String),
}

impl ExitWatch {
    /// `program` is a PID or a name, with or without `.exe`.
    pub fn new(program: &str) -> Result<Self> {
        let Ok(pid) = program.parse::<u32>() else {
            let name = short_name(program).to_string();
            return Ok(match pids_of(&name)?.is_empty() {
                true => Self::Gone(name),
                false => Self::Name(name),
            });
        };
        let Some((_, _, name)) = list_programs()?.into_iter().find(|p| p.0 == pid) else {
            return Ok(Self::Gone(format!("PID {pid}")));
        };
        let name = short_name(&name).to_string();
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::{
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            };
            match crate::win::open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE) {
                Ok(process) => return Ok(Self::Program { pid, name, process }),
                Err(crate::win::NOT_RUNNING) => return Ok(Self::Gone(format!("PID {pid}"))),
                Err(_) => {}
            }
        }
        Ok(Self::Listed { pid, name })
    }

    pub fn look(&self) -> Result<State> {
        Ok(match self {
            Self::Gone(what) => State::Already(format!("{what} is not running")),
            #[cfg(windows)]
            Self::Program { pid, name, process } => {
                if crate::win::has_ended(process, std::time::Duration::ZERO) {
                    let code = match crate::win::exit_code(process) {
                        Some(code) => format!(" with exit code {code}"),
                        None => String::new(),
                    };
                    State::Ready(format!("{name} (PID {pid}) ended{code}"))
                } else {
                    State::Waiting(format!("{name} (PID {pid}) is still running"))
                }
            }
            Self::Listed { pid, name } => {
                if pids_of(name)?.contains(pid) {
                    State::Waiting(format!("{name} (PID {pid}) is still running"))
                } else {
                    State::Ready(format!("{name} (PID {pid}) ended"))
                }
            }
            Self::Name(name) => {
                let pids = pids_of(name)?;
                if pids.is_empty() {
                    State::Ready(format!("{name} ended"))
                } else {
                    State::Waiting(format!("{name} is still running ({})", show_pids(&pids)))
                }
            }
        })
    }
}

/// Every program with this name except Magnetar itself, which is only asking.
fn pids_of(name: &str) -> Result<Vec<u32>> {
    let own = std::process::id();
    Ok(list_programs()?
        .into_iter()
        .filter(|(pid, _, other)| *pid != own && short_name(other).eq_ignore_ascii_case(name))
        .map(|(pid, _, _)| pid)
        .collect())
}

fn show_pids(pids: &[u32]) -> String {
    let first: Vec<String> = pids.iter().take(5).map(u32::to_string).collect();
    match pids.len().saturating_sub(5) {
        0 => format!("PID {}", first.join(", ")),
        more => format!("PID {} and {more} more", first.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_with_and_without_exe_in_any_case() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_stem().unwrap().to_string_lossy().into_owned();
        // This program is left out, so the list is taken directly.
        let listed = list_programs().unwrap();
        assert!(
            listed
                .iter()
                .any(|p| short_name(&p.2).eq_ignore_ascii_case(&name))
        );

        for other in ["svchost", "SVCHOST.EXE"] {
            assert!(matches!(ExitWatch::new(other).unwrap(), ExitWatch::Name(_)));
        }
        assert_eq!(
            ExitWatch::new("no-such-program.exe")
                .unwrap()
                .look()
                .unwrap(),
            State::Already("no-such-program is not running".into())
        );
    }

    #[test]
    fn many_pids_are_cut_short() {
        assert_eq!(show_pids(&[4, 8]), "PID 4, 8");
        assert_eq!(
            show_pids(&[1, 2, 3, 4, 5, 6, 7]),
            "PID 1, 2, 3, 4, 5 and 2 more"
        );
    }
}
