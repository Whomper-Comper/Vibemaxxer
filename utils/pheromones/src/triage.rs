use crate::model::{TriageEntry, UntrackedTriage};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

pub fn triage_untracked(root: &Path, untracked: &[String]) -> UntrackedTriage {
    let mut safe_temp = Vec::new();
    let mut delete_request = Vec::new();
    let mut regular_untracked = Vec::new();

    for rel in untracked {
        let abs = root.join(rel);
        let Ok(meta) = fs::symlink_metadata(&abs) else {
            continue;
        };
        let bytes = meta.len();
        let modified_epoch_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let abs_str = abs.to_string_lossy().replace('\\', "/");
        let lc = rel.to_ascii_lowercase();
        let fname = lc.rsplit('/').next().unwrap_or(&lc);

        if is_tier_a_disposable(fname) {
            safe_temp.push(TriageEntry {
                path: rel.clone(),
                abs_path: abs_str,
                bytes,
                human: format_bytes(bytes),
                modified_epoch_secs,
                what_it_is: "Temporary script, scratch artifact, or log file".to_string(),
                why_obsolete: "Matches disposable temp/log naming and is untracked in Git".to_string(),
                risk_note: "None (Rule 8 Tier A safe temp candidate)".to_string(),
            });
        } else if let Some((what, why, risk)) = classify_tier_b(fname, &lc) {
            delete_request.push(TriageEntry {
                path: rel.clone(),
                abs_path: abs_str,
                bytes,
                human: format_bytes(bytes),
                modified_epoch_secs,
                what_it_is: what.to_string(),
                why_obsolete: why.to_string(),
                risk_note: risk.to_string(),
            });
        } else {
            regular_untracked.push(rel.clone());
        }
    }

    UntrackedTriage {
        safe_temp,
        delete_request,
        regular_untracked,
    }
}

fn is_tier_a_disposable(fname: &str) -> bool {
    fname.starts_with("tmp_")
        || fname.starts_with("debug_")
        || fname.starts_with("scratch_")
        || fname.ends_with(".tmp")
        || fname.ends_with(".log")
}

fn classify_tier_b(fname: &str, rel_lc: &str) -> Option<(&'static str, &'static str, &'static str)> {
    if fname.ends_with(".bak") || fname.contains("_old.") || fname.contains(".old.") || fname.contains(".prev") {
        return Some((
            "Backup / legacy copy",
            "Looks like an older snapshot superseded by the active file",
            "May hold unmerged manual tweaks or user reference state",
        ));
    }
    if rel_lc.contains("backup") || rel_lc.contains("old/") {
        return Some((
            "Untracked backup/legacy folder item",
            "Resides under a backup or legacy path and is untracked",
            "Could contain user-saved fallback configs or assets",
        ));
    }
    if fname.ends_with(".md")
        && fname != "readme.md"
        && fname != "agents.md"
        && fname != "handoff.md"
        && (fname.contains("draft") || fname.contains("note") || fname.contains("plan"))
    {
        return Some((
            "Untracked draft/note Markdown file",
            "Draft notes or old plan outside tracked documentation",
            "Might still capture design context you want to keep",
        ));
    }
    None
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.1} {}", UNITS[idx])
    }
}
