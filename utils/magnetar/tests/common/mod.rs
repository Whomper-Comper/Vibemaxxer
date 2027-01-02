//! Programs for tests. They are copies of the test's own EXE that play a part, so the tests can
//! end them without touching anything else on the computer.
//!
//! A test file that uses this needs a test called `play` that calls [`play`].

// Each test file uses only a part of this.
#![allow(dead_code)]

use magnetar::ports::model::ProcessInfo;
use magnetar::ports::procs::snapshot_processes;
use serde::{Deserialize, Serialize};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const PART: &str = "MAGNETAR_TEST_PART";
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Serialize, Deserialize)]
pub struct Part {
    exe: PathBuf,
    folder: PathBuf,
    /// Receives the PID and the port.
    note: PathBuf,
    listens: bool,
    through_cmd: bool,
    /// It is started again whenever it ends.
    again: bool,
    starts: Vec<Part>,
}

impl Part {
    pub fn listens(mut self) -> Self {
        self.listens = true;
        self
    }

    pub fn starts(mut self, other: Part) -> Self {
        self.starts.push(other);
        self
    }

    /// Starts the other one with `cmd /c`, as launchers and some agents do.
    pub fn starts_through_cmd(self, mut other: Part) -> Self {
        other.through_cmd = true;
        self.starts(other)
    }

    pub fn keeps_starting(self, mut other: Part) -> Self {
        other.again = true;
        self.starts(other)
    }

    /// The program reads stdin and ends when nobody holds the other end any more.
    fn command(&self) -> Command {
        let mut command = if self.through_cmd {
            let mut cmd = Command::new("cmd");
            cmd.args(["/d", "/c"]).arg(&self.exe);
            cmd
        } else {
            Command::new(&self.exe)
        };
        command
            .args(["play", "--exact", "--nocapture"])
            .current_dir(&self.folder)
            .env(PART, serde_json::to_string(self).unwrap())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

/// Plays the part if this is such a copy. Otherwise it does nothing.
pub fn play() {
    let Ok(part) = std::env::var(PART) else {
        return;
    };
    let part: Part = serde_json::from_str(&part).unwrap();
    for other in part.starts {
        std::thread::spawn(
            move || {
                while other.command().spawn().unwrap().wait().is_ok() && other.again {}
            },
        );
    }
    let listener = part
        .listens
        .then(|| TcpListener::bind("127.0.0.1:0").unwrap());
    let port = listener
        .as_ref()
        .map_or(0, |l| l.local_addr().unwrap().port());
    let draft = part.note.with_extension(std::process::id().to_string());
    fs::write(&draft, format!("{} {port}", std::process::id())).unwrap();
    fs::rename(&draft, &part.note).unwrap();

    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    std::process::exit(0);
}

/// A folder with projects, and the programs that were started in it.
pub struct Stage {
    dir: Option<TempDir>,
    children: Vec<Child>,
}

impl Stage {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("notes")).unwrap();
        fs::create_dir_all(dir.path().join("projects")).unwrap();
        Self {
            dir: Some(dir),
            children: Vec::new(),
        }
    }

    pub fn path(&self, inside: &str) -> PathBuf {
        self.dir.as_ref().unwrap().path().join(inside)
    }

    /// A program at `exe` that runs in `folder`, both inside the stage.
    pub fn part(&self, exe: &str, folder: &str) -> Part {
        let exe = self.path(exe);
        let folder = self.path(folder);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::create_dir_all(&folder).unwrap();
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        Part {
            note: self.note(exe.file_stem().unwrap().to_str().unwrap()),
            exe,
            folder,
            listens: false,
            through_cmd: false,
            again: false,
            starts: Vec::new(),
        }
    }

    fn note(&self, name: &str) -> PathBuf {
        self.path("notes").join(name)
    }

    pub fn begin(&mut self, part: &Part) {
        let child = part.command().stdin(Stdio::piped()).spawn().unwrap();
        self.children.push(child);
    }

    /// The program called `name` once it runs, and its port.
    pub fn program(&self, name: &str) -> (ProcessInfo, u16) {
        let note = self.note(name);
        wait_for(name, || {
            let text = fs::read_to_string(&note).ok()?;
            let (pid, port) = text.split_once(' ')?;
            let info = snapshot_processes().unwrap().remove(&pid.parse().ok()?)?;
            Some((info, port.parse().ok()?))
        })
    }

    /// Closes the input of every program, which makes them end.
    pub fn finish(&mut self) {
        for mut child in self.children.drain(..) {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }

    /// Runs Magnetar on this stage. Returns its exit code, its output and its errors.
    pub fn magnetar(&self, args: &[&str]) -> (i32, String, String) {
        let output = self.command(args).output().unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_string();
        (
            output.status.code().unwrap(),
            text(&output.stdout),
            text(&output.stderr),
        )
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_magnetar"));
        command
            .args(args)
            .current_dir(self.path(""))
            .env("VIBEMAXXER_PROJECTS_DIR", self.path("projects"))
            .env("USERPROFILE", self.path("home"))
            .env("HOME", self.path("home"));
        command
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.finish();
        let dir = self.dir.take().unwrap();
        // The EXEs cannot be deleted before every copy has ended.
        let end = Instant::now() + PATIENCE;
        while fs::remove_dir_all(dir.path()).is_err() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// True if this very program still runs, not just one with its PID.
pub fn runs(program: &ProcessInfo) -> bool {
    let all = snapshot_processes().unwrap();
    all.get(&program.pid)
        .is_some_and(|now| now.started == program.started)
}

pub fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "{what} did not happen");
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}
