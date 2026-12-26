use crate::trail::git_scan::collect_git_trail;
use crate::trail::model::{ActivePort, TrailReport};
use crate::trail::triage::triage_untracked;
use anyhow::{Context, Result};
use magnetar::library::{default_library_json, load_library_hints};
use magnetar::ports::tcp::list_listening_ports;
use std::fs;
use std::path::Path;
use toolkit_core::paths::strip_verbatim;

pub fn collect_trail(root: &Path, include_ports: bool) -> Result<TrailReport> {
    let abs_root = strip_verbatim(
        fs::canonicalize(root).with_context(|| format!("Failed to resolve {}", root.display()))?,
    );
    let root_str = abs_root.to_string_lossy().replace('\\', "/");
    let root_lc = root_str.trim_end_matches('/').to_ascii_lowercase();
    let repo_name = abs_root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let git = collect_git_trail(&abs_root);
    let triage = triage_untracked(&abs_root, &git.untracked);

    let mut active_ports = Vec::new();
    if include_ports {
        let hints = load_library_hints(default_library_json().as_deref());
        if let Ok(listeners) = list_listening_ports(&hints) {
            for l in listeners {
                let exe_match = l
                    .exe_path
                    .as_deref()
                    .map(|p| {
                        p.replace('\\', "/")
                            .to_ascii_lowercase()
                            .starts_with(&format!("{root_lc}/"))
                    })
                    .unwrap_or(false);
                let proj_match = l
                    .project
                    .as_deref()
                    .map(|n| !repo_name.is_empty() && n.to_ascii_lowercase() == repo_name)
                    .unwrap_or(false);
                if exe_match || proj_match {
                    active_ports.push(ActivePort {
                        port: l.port,
                        pid: l.pid,
                        process_name: l.process_name,
                        project: l.project,
                    });
                }
            }
        }
    }

    let mut next_steps = Vec::new();
    if !git.markers.is_empty() {
        next_steps.push(format!(
            "Review {} open TODO/FIXME marker(s) in current changes.",
            git.markers.len()
        ));
    }
    if !git.staged.is_empty() || !git.unstaged.is_empty() {
        next_steps.push(format!(
            "Verify and commit {} staged / {} unstaged change(s) once ready.",
            git.staged.len(),
            git.unstaged.len()
        ));
    }
    if git.ahead > 0 {
        next_steps.push(format!(
            "{} local commit(s) are ahead of remote (push only when authorized).",
            git.ahead
        ));
    }
    if !active_ports.is_empty() {
        let port_list: Vec<String> = active_ports.iter().map(|p| p.port.to_string()).collect();
        next_steps.push(format!(
            "Stop temporary background server(s) on port(s) {} if no longer needed.",
            port_list.join(", ")
        ));
    }
    if !triage.delete_request.is_empty() {
        next_steps.push(format!(
            "Present {} Tier B Delete-Request item(s) to the user for approval.",
            triage.delete_request.len()
        ));
    }
    if next_steps.is_empty() {
        next_steps.push(
            "Working tree is clean; inspect README.md / AGENTS.md and proceed with next requested feature."
                .to_string(),
        );
    }

    Ok(TrailReport {
        root: root_str,
        is_git_repo: git.is_git_repo,
        branch: git.branch,
        remote: git.remote,
        ahead: git.ahead,
        behind: git.behind,
        staged: git.staged,
        unstaged: git.unstaged,
        untracked: git.untracked,
        recent_commits: git.recent_commits,
        diff_stat: git.diff_stat,
        markers: git.markers,
        active_ports,
        triage,
        recommended_next_steps: next_steps,
    })
}

pub fn render_handoff_markdown(trail: &TrailReport) -> String {
    let mut out = Vec::new();
    out.push("# Session Handoff (Radiant Trail)".to_string());
    out.push(String::new());
    out.push("## Goal & Current State".to_string());
    out.push(format!("- **Workspace**: `{}`", trail.root));
    if trail.is_git_repo {
        out.push(format!(
            "- **Git**: `{}` (remote: {}, ahead {}, behind {}) — {} staged, {} unstaged, {} untracked",
            trail.branch,
            trail.remote.as_deref().unwrap_or("none"),
            trail.ahead,
            trail.behind,
            trail.staged.len(),
            trail.unstaged.len(),
            trail.untracked.len()
        ));
    }
    out.push(String::new());

    if !trail.recent_commits.is_empty() {
        out.push("## Recent Commits".to_string());
        for c in &trail.recent_commits {
            out.push(format!("- {c}"));
        }
        out.push(String::new());
    }

    if !trail.markers.is_empty() {
        out.push("## Open Breadcrumbs (`TODO` / `FIXME`)".to_string());
        for m in &trail.markers {
            out.push(format!(
                "- `{}:{}` `[{}]` {}",
                m.path, m.line, m.tag, m.text
            ));
        }
        out.push(String::new());
    }

    if !trail.active_ports.is_empty() {
        out.push("## Active Project Ports".to_string());
        for p in &trail.active_ports {
            out.push(format!(
                "- Port `{}` — PID {} (`{}`)",
                p.port, p.pid, p.process_name
            ));
        }
        out.push(String::new());
    }

    out.push("## Immediate Next Steps".to_string());
    for (i, step) in trail.recommended_next_steps.iter().enumerate() {
        out.push(format!("{}. {step}", i + 1));
    }
    out.push(String::new());

    out.push("## Cleanup Triage".to_string());
    if trail.triage.safe_temp.is_empty() {
        out.push("- **Tier A (Safe disposable temp files)**: None".to_string());
    } else {
        let paths: Vec<String> = trail
            .triage
            .safe_temp
            .iter()
            .map(|e| format!("`{}` ({})", e.path, e.human))
            .collect();
        out.push(format!(
            "- **Tier A (Safe disposable temp files)**: {}",
            paths.join(", ")
        ));
    }
    out.push(String::new());

    out.push("## Delete-Request (Needs Your Approval)".to_string());
    if trail.triage.delete_request.is_empty() {
        out.push("None — no uncertain files found.".to_string());
    } else {
        for item in &trail.triage.delete_request {
            out.push(format!(
                "- **`[{}](file:///{})`** *({})*",
                item.path, item.abs_path, item.human
            ));
            out.push(format!("  - **What it is**: {}", item.what_it_is));
            out.push(format!(
                "  - **Why it looks obsolete**: {}",
                item.why_obsolete
            ));
            out.push(format!(
                "  - **Why I didn't delete it (risk)**: {}",
                item.risk_note
            ));
        }
    }

    out.join("\n") + "\n"
}
