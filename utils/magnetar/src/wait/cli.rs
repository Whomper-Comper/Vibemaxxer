//! The `magnetar wait` command.

use crate::wait::exit::ExitWatch;
use crate::wait::log::LogWatch;
use crate::wait::url::Page;
use crate::wait::{
    LONG_PAUSE, SHORT_PAUSE, State, Status, WaitReport, look_at_file, look_at_port, wait_until,
};
use anyhow::{Result, bail};
use clap::{Args, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Args)]
pub struct WaitArgs {
    #[command(subcommand)]
    target: Target,
    /// Give up after this many seconds; agents often end a command after 120
    #[arg(long, global = true, value_name = "SECONDS", default_value_t = 110)]
    timeout: u64,
    /// Emit compact JSON
    #[arg(long, global = true)]
    json: bool,
}

#[derive(Subcommand)]
enum Target {
    /// Something listens on the port
    Port {
        #[arg(value_parser = clap::value_parser!(u16).range(1..))]
        port: u16,
        /// Wait until the port is free instead
        #[arg(long)]
        gone: bool,
    },
    /// A web address answers with a status below 400
    Url {
        address: String,
        /// The page also has to contain this text
        #[arg(long, allow_hyphen_values = true)]
        text: Option<String>,
    },
    /// A text appears in a log file; upper and lower case do not matter
    Log {
        /// May be created later
        file: PathBuf,
        #[arg(allow_hyphen_values = true)]
        text: String,
        /// End early as failed when this text comes first
        #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
        fail: Option<String>,
    },
    /// A file or folder exists
    File {
        path: PathBuf,
        /// Wait until it is gone instead
        #[arg(long)]
        gone: bool,
    },
    /// A program has ended
    Exit {
        /// PID, or a name such as node; a name waits until none of them runs
        #[arg(value_name = "PID_OR_NAME")]
        program: String,
    },
}

pub fn run(args: WaitArgs) -> Result<ExitCode> {
    let timeout = Duration::from_secs(args.timeout);
    let mut look = match args.target.prepare() {
        Ok(look) => look,
        Err(error) => {
            eprintln!("error: {error:#}");
            return Ok(ExitCode::from(2));
        }
    };
    let report = wait_until(timeout, look.pause, |left| (look.state)(left))?;
    print_report(&report, args.json)?;
    Ok(ExitCode::from(match report.status {
        Status::Ready => 0,
        Status::Failed => 1,
        Status::TimedOut => 3,
    }))
}

fn print_report(report: &WaitReport, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string(report)?);
    } else {
        println!("{}", report.message);
    }
    Ok(())
}

struct Look {
    pause: Duration,
    state: Box<dyn FnMut(Duration) -> Result<State>>,
}

impl Target {
    /// Checks what was typed. An error here means wrong usage.
    fn prepare(self) -> Result<Look> {
        let mut pause = SHORT_PAUSE;
        let state: Box<dyn FnMut(Duration) -> Result<State>> = match self {
            Self::Port { port, gone } => Box::new(move |_| look_at_port(port, gone)),
            Self::File { path, gone } => Box::new(move |_| Ok(look_at_file(&path, gone))),
            Self::Url { address, text } => {
                if let Some(text) = &text {
                    check_text(text)?;
                }
                let mut page = Page::new(&address, text.as_deref())?;
                pause = LONG_PAUSE;
                Box::new(move |left| page.look(left))
            }
            Self::Log { file, text, fail } => {
                check_text(&text)?;
                if let Some(fail) = &fail {
                    check_text(fail)?;
                }
                if file.is_dir() {
                    bail!("{} is a folder. Name the log file in it", file.display());
                }
                let mut log = LogWatch::new(&file, &text, fail.as_deref());
                Box::new(move |left| Ok(log.look(left)))
            }
            Self::Exit { program } => {
                let program = ExitWatch::new(program.trim())?;
                Box::new(move |_| program.look())
            }
        };
        Ok(Look { pause, state })
    }
}

fn check_text(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        bail!("The text to look for is empty");
    }
    if text.contains(['\n', '\r']) {
        bail!("The text to look for has to be on one line");
    }
    Ok(())
}
