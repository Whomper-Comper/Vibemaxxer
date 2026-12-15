use crate::discover::{discover_repos, is_reparse_or_symlink};
use crate::model::{RepoStatus, WatchOptions, WatchReport};
use rayon::prelude::*;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn watch_repos(opts: &WatchOptions) -> WatchReport {
    let repos = discover_repos(opts);
    let mut statuses: Vec<RepoStatus> = repos
        .par_iter()
        .map(|repo| inspect_repo(repo, opts.with_sizes))
        .collect();

    statuses.sort_by(|a, b| {
        b.attention
            .cmp(&a.attention)
            .then_with(|| b.ahead.cmp(&a.ahead))
            .then_with(|| (b.dirty_count + b.untracked_count).cmp(&(a.dirty_count + a.untracked_count)))
            .then_with(|| a.name.cmp(&b.name))
    });

    let attention_count = statuses.iter().filter(|r| r.attention).count();
    let total_unpushed_commits = statuses.iter().map(|r| r.ahead).sum();
    let total_dirty_files = statuses
        .iter()
        .map(|r| r.dirty_count + r.untracked_count)
        .sum();

    WatchReport {
        total_repos: statuses.len(),
        attention_count,
        total_unpushed_commits,
        total_dirty_files,
        repos: statuses,
    }
}

fn run_git(repo: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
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

fn inspect_repo(repo: &Path, with_sizes: bool) -> RepoStatus {
    let name = repo
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("repo")
        .to_string();
    let path_str = repo.to_string_lossy().replace('\\', "/");

    let branch_raw = run_git(repo, &["branch", "--show-current"]).unwrap_or_default();
    let branch_trimmed = branch_raw.trim();
    let detached = branch_trimmed.is_empty();
    let branch = if detached {
        "(detached)".to_string()
    } else {
        branch_trimmed.to_string()
    };

    let has_head = run_git(repo, &["rev-parse", "--verify", "HEAD"]).is_some();
    let upstream = if has_head {
        run_git(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    let mut ahead = 0usize;
    let mut behind = 0usize;
    let mut no_upstream = false;
    if has_head {
        if let Some(ref up) = upstream {
            if let Some(counts) = run_git(repo, &["rev-list", "--left-right", "--count", &format!("{up}...HEAD")]) {
                let parts: Vec<&str> = counts.split_whitespace().collect();
                behind = parts.first().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
                ahead = parts.get(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
            }
        } else {
            // Check if a remote exists at all; if so, commits are unpushed without upstream
            let has_remote = run_git(repo, &["remote"])
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if has_remote {
                no_upstream = true;
                ahead = run_git(repo, &["rev-list", "--count", "HEAD"])
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(0);
            }
        }
    }

    let status_raw = run_git(repo, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
    let mut dirty_count = 0usize;
    let mut untracked_count = 0usize;
    for line in status_raw.lines() {
        if line.len() < 4 {
            continue;
        }
        if line.starts_with("??") {
            untracked_count += 1;
        } else {
            dirty_count += 1;
        }
    }

    let stash_count = run_git(repo, &["stash", "list"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);

    let wt_count = run_git(repo, &["worktree", "list", "--porcelain"])
        .map(|s| s.lines().filter(|l| l.starts_with("worktree ")).count())
        .unwrap_or(1);
    let secondary_worktrees = wt_count.saturating_sub(1);

    let email_noreply_ok = run_git(repo, &["config", "user.email"])
        .map(|s| {
            let em = s.trim().to_ascii_lowercase();
            em.is_empty() || em.ends_with("@users.noreply.github.com")
        })
        .unwrap_or(true);

    let (target_bytes, target_human) = if with_sizes {
        let bytes = measure_target_dirs(repo);
        (Some(bytes), Some(format_bytes(bytes)))
    } else {
        (None, None)
    };

    let mut alerts = Vec::new();
    if ahead > 0 {
        alerts.push(format!("{ahead} unpushed commit(s)"));
    }
    if behind > 0 {
        alerts.push(format!("{behind} commit(s) behind remote"));
    }
    if no_upstream {
        alerts.push("branch has no upstream tracking".to_string());
    }
    if dirty_count > 0 {
        alerts.push(format!("{dirty_count} modified/staged file(s)"));
    }
    if untracked_count > 0 {
        alerts.push(format!("{untracked_count} untracked file(s)"));
    }
    if stash_count > 0 {
        alerts.push(format!("{stash_count} stash(es)"));
    }
    if secondary_worktrees > 0 {
        alerts.push(format!("{secondary_worktrees} secondary worktree(s)"));
    }
    if !email_noreply_ok {
        alerts.push("non-noreply git user.email".to_string());
    }
    if detached {
        alerts.push("detached HEAD".to_string());
    }

    let attention = !alerts.is_empty();
    RepoStatus {
        name,
        path: path_str,
        branch,
        detached,
        upstream,
        ahead,
        behind,
        dirty_count,
        untracked_count,
        stash_count,
        secondary_worktrees,
        email_noreply_ok,
        target_bytes,
        target_human,
        alerts,
        attention,
    }
}

fn measure_target_dirs(repo: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![(repo.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) || !meta.is_dir() {
                continue;
            }
            let lc = ent.file_name().to_string_lossy().to_ascii_lowercase();
            if lc == "target" && dir.join("Cargo.toml").is_file() {
                total += measure_dir_bytes(&p);
            } else if depth < 3 && !matches!(lc.as_str(), ".git" | "node_modules" | ".venv") {
                stack.push((p, depth + 1));
            }
        }
    }
    total
}

fn measure_dir_bytes(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&cur) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) {
            continue;
        }
        if meta.is_file() {
            total += meta.len();
        } else if meta.is_dir()
            && let Ok(rd) = fs::read_dir(&cur)
        {
            for ent in rd.flatten() {
                stack.push(ent.path());
            }
        }
    }
    total
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else if val >= 100.0 {
        format!("{val:.0} {}", UNITS[idx])
    } else {
        format!("{val:.1} {}", UNITS[idx])
    }
}
