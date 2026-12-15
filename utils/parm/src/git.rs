use crate::model::{DiffReport, GitSummary};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run_git(root: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(root)
        .arg("-c")
        .arg("core.quotepath=false")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn list_git_files(root: &Path) -> Option<Vec<String>> {
    let raw = run_git(root, &["ls-files", "-co", "--exclude-standard"])?;
    let mut files: Vec<String> = raw
        .lines()
        .map(|l| l.trim().replace('\\', "/"))
        .filter(|l| !l.is_empty())
        .collect();
    files.sort();
    files.dedup();
    Some(files)
}

pub fn collect_git_summary(root: &Path) -> Option<GitSummary> {
    let branch_raw = run_git(root, &["branch", "--show-current"])?;
    let branch = branch_raw.trim().to_string();
    let branch_display = if branch.is_empty() {
        "(detached)".to_string()
    } else {
        branch
    };

    let remote = run_git(root, &["remote"])
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|s| !s.is_empty());

    let status_raw = run_git(root, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
    let mut changed_count = 0usize;
    let mut untracked_count = 0usize;
    let mut dirty_files = Vec::new();
    for line in status_raw.lines() {
        if line.len() < 4 {
            continue;
        }
        let xy = &line[..2];
        let path = line[3..].trim().replace('\\', "/");
        if xy == "??" {
            untracked_count += 1;
        } else {
            changed_count += 1;
        }
        if dirty_files.len() < 20 {
            dirty_files.push(format!("{xy} {path}"));
        }
    }

    let recent_commits = run_git(root, &["log", "--oneline", "-n", "5"])
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();

    Some(GitSummary {
        branch: branch_display,
        remote,
        changed_count,
        untracked_count,
        dirty_files,
        recent_commits,
    })
}

pub fn collect_diff_report(root: &Path) -> DiffReport {
    let root_str = root.to_string_lossy().replace('\\', "/");
    let Some(branch_raw) = run_git(root, &["branch", "--show-current"]) else {
        return DiffReport {
            root: root_str,
            is_git_repo: false,
            branch: String::new(),
            staged: Vec::new(),
            unstaged: Vec::new(),
            untracked: Vec::new(),
            unpushed_commits: Vec::new(),
            diff_stat: Vec::new(),
        };
    };

    let branch = {
        let b = branch_raw.trim();
        if b.is_empty() {
            "(detached)".to_string()
        } else {
            b.to_string()
        }
    };

    let status_raw = run_git(root, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();

    for line in status_raw.lines() {
        if line.len() < 4 {
            continue;
        }
        let bytes = line.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let path = line[3..].trim().replace('\\', "/");
        if x == '?' && y == '?' {
            untracked.push(path);
        } else {
            if x != ' ' {
                staged.push(format!("{x} {path}"));
            }
            if y != ' ' {
                unstaged.push(format!("{y} {path}"));
            }
        }
    }

    let unpushed_commits = run_git(root, &["log", "--oneline", "@{u}..HEAD"])
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let diff_stat = run_git(root, &["diff", "--stat", "HEAD"])
        .or_else(|| run_git(root, &["diff", "--stat"]))
        .map(|s| {
            s.lines()
                .map(|l| l.trim_end().to_string())
                .filter(|l| !l.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();

    DiffReport {
        root: root_str,
        is_git_repo: true,
        branch,
        staged,
        unstaged,
        untracked,
        unpushed_commits,
        diff_stat,
    }
}
