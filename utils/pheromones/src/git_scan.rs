use crate::model::TodoMarker;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MARKERS: &[&str] = &["TODO", "FIXME", "HACK", "XXX", "unimplemented!(", "todo!("];

pub struct GitTrailInfo {
    pub is_git_repo: bool,
    pub branch: String,
    pub remote: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub recent_commits: Vec<String>,
    pub diff_stat: Vec<String>,
    pub markers: Vec<TodoMarker>,
}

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

pub fn collect_git_trail(root: &Path) -> GitTrailInfo {
    let Some(branch_raw) = run_git(root, &["branch", "--show-current"]) else {
        return GitTrailInfo {
            is_git_repo: false,
            branch: String::new(),
            remote: None,
            ahead: 0,
            behind: 0,
            staged: Vec::new(),
            unstaged: Vec::new(),
            untracked: Vec::new(),
            recent_commits: Vec::new(),
            diff_stat: Vec::new(),
            markers: Vec::new(),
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

    let remote = run_git(root, &["remote"])
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|s| !s.is_empty());

    let (ahead, behind) = run_git(root, &["rev-list", "--left-right", "--count", "@{u}...HEAD"])
        .map(|s| {
            let parts: Vec<&str> = s.split_whitespace().collect();
            let b = parts.first().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            let a = parts.get(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            (a, b)
        })
        .unwrap_or((0, 0));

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
        let p = line[3..].trim().replace('\\', "/");
        if x == '?' && y == '?' {
            untracked.push(p);
        } else {
            if x != ' ' {
                staged.push(format!("{x} {p}"));
            }
            if y != ' ' {
                unstaged.push(format!("{y} {p}"));
            }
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

    let diff_stat = run_git(root, &["diff", "--stat", "HEAD"])
        .or_else(|| run_git(root, &["diff", "--stat"]))
        .map(|s| {
            s.lines()
                .map(|l| l.trim_end().to_string())
                .filter(|l| !l.trim().is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut markers = scan_diff_markers(root);
    scan_untracked_markers(root, &untracked, &mut markers);
    markers.truncate(30);

    GitTrailInfo {
        is_git_repo: true,
        branch,
        remote,
        ahead,
        behind,
        staged,
        unstaged,
        untracked,
        recent_commits,
        diff_stat,
        markers,
    }
}

fn scan_diff_markers(root: &Path) -> Vec<TodoMarker> {
    let diff = run_git(root, &["diff", "HEAD", "-U0", "--no-color"])
        .or_else(|| run_git(root, &["diff", "-U0", "--no-color"]))
        .unwrap_or_default();

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut cur_file = String::new();
    let mut cur_line = 0usize;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            cur_file = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            // Format: @@ -a,b +c,d @@
            if let Some(plus) = rest.split(" +").nth(1) {
                let num_part = plus.split([',', ' ']).next().unwrap_or("0");
                cur_line = num_part.parse::<usize>().unwrap_or(1).max(1);
            }
        } else if let Some(added) = line.strip_prefix('+')
            && !line.starts_with("+++")
        {
            if let Some(tag) = find_marker_tag(added) {
                let key = (cur_file.clone(), cur_line);
                if seen.insert(key) {
                    out.push(TodoMarker {
                        path: cur_file.clone(),
                        line: cur_line,
                        tag: tag.to_string(),
                        text: added.trim().chars().take(120).collect(),
                    });
                }
            }
            cur_line += 1;
        }
    }
    out
}

fn scan_untracked_markers(root: &Path, untracked: &[String], out: &mut Vec<TodoMarker>) {
    for rel in untracked {
        if out.len() >= 30 {
            break;
        }
        if !is_source_ext(rel) {
            continue;
        }
        let abs = root.join(rel);
        let Ok(meta) = fs::symlink_metadata(&abs) else {
            continue;
        };
        if !meta.is_file() || meta.len() > 256 * 1024 {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&abs) else {
            continue;
        };
        for (idx, line) in raw.lines().enumerate() {
            if let Some(tag) = find_marker_tag(line) {
                out.push(TodoMarker {
                    path: rel.clone(),
                    line: idx + 1,
                    tag: tag.to_string(),
                    text: line.trim().chars().take(120).collect(),
                });
                if out.len() >= 30 {
                    break;
                }
            }
        }
    }
}

fn find_marker_tag(line: &str) -> Option<&'static str> {
    // Only match comment/macro markers to avoid false positives on regular words
    let trimmed = line.trim();
    if trimmed.contains("unimplemented!(") {
        return Some("unimplemented!");
    }
    if trimmed.contains("todo!(") {
        return Some("todo!");
    }
    let has_comment = trimmed.contains("//") || trimmed.starts_with('#') || trimmed.contains("/*");
    if !has_comment {
        return None;
    }
    MARKERS[..4].iter().copied().find(|&tag| trimmed.contains(tag))
}

fn is_source_ext(rel: &str) -> bool {
    let lc = rel.to_ascii_lowercase();
    [".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".ps1", ".cmd"]
        .iter()
        .any(|ext| lc.ends_with(ext))
}

pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}
