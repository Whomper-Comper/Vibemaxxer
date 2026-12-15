use crate::audit::run_audit;
use crate::model::{AuditOptions, CleanReport, CleanSelection, SkippedEntry};
use crate::safety::{
    format_bytes, is_hard_protected_file, is_protected_gemini_path, is_reparse_or_symlink,
    query_drive_space,
};
use anyhow::{Result, bail};
use std::fs;
use std::path::PathBuf;

pub fn run_clean(audit_opts: &AuditOptions, sel: &CleanSelection) -> Result<CleanReport> {
    if !sel.any_selected() {
        bail!(
            "No cleanup category selected. Pass --tier1 or explicit flags (--builds, --logs, --caches, --gemini-media, --gemini-scratch, --gemini-backups, --cargo-cache, --shader-cache)."
        );
    }

    let audit = run_audit(audit_opts)?;
    let active_conv = audit_opts
        .active_conv
        .clone()
        .or_else(|| std::env::var("ANTIGRAVITY_CONVERSATION_ID").ok());

    let mut reclaimed_bytes = 0u64;
    let mut removed_paths = Vec::new();
    let mut skipped_locked = Vec::new();
    let mut skipped_protected = Vec::new();

    for item in &audit.items {
        if !sel.includes(item.category) {
            continue;
        }
        let pb = PathBuf::from(&item.path);
        if is_hard_protected_file(&pb) {
            skipped_protected.push(SkippedEntry {
                path: item.path.clone(),
                reason: "hard-protected binary/secret/VCS path".to_string(),
            });
            continue;
        }
        if let Some(ref gr) = audit_opts.gemini_root
            && is_protected_gemini_path(&pb, gr, active_conv.as_deref())
        {
            skipped_protected.push(SkippedEntry {
                path: item.path.clone(),
                reason: "protected ~/.gemini core state or active conversation".to_string(),
            });
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&pb) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) {
            skipped_protected.push(SkippedEntry {
                path: item.path.clone(),
                reason: "symlink/NTFS junction skipped".to_string(),
            });
            continue;
        }

        if sel.dry_run {
            removed_paths.push(item.path.clone());
            reclaimed_bytes += item.bytes;
            continue;
        }

        let res = if item.is_dir {
            remove_dir_graceful(&pb)
        } else {
            fs::remove_file(&pb)
        };

        match res {
            Ok(()) => {
                removed_paths.push(item.path.clone());
                reclaimed_bytes += item.bytes;
            }
            Err(err) => {
                skipped_locked.push(SkippedEntry {
                    path: item.path.clone(),
                    reason: err.to_string(),
                });
            }
        }
    }

    // Verify all preserved release .exe/.dll files remain intact with size > 0
    let mut preserved_ok = true;
    if !sel.dry_run {
        for exe in &audit.preserved_exes {
            let ok = fs::metadata(&exe.path)
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false);
            if !ok {
                preserved_ok = false;
            }
        }
    }

    let drive_after = query_drive_space(&audit_opts.repo_dir);

    Ok(CleanReport {
        ok: preserved_ok,
        dry_run: sel.dry_run,
        reclaimed_bytes,
        reclaimed_human: format_bytes(reclaimed_bytes),
        removed_count: removed_paths.len(),
        removed_paths,
        skipped_locked,
        skipped_protected,
        preserved_exes_verified: preserved_ok,
        preserved_exes: audit.preserved_exes.into_iter().map(|e| e.path).collect(),
        drive_before: audit.drive_before,
        drive_after,
    })
}

fn remove_dir_graceful(dir: &PathBuf) -> std::io::Result<()> {
    // Try direct recursive removal first; if Windows reports locked child files, remove unlocked children best-effort.
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            if let Ok(rd) = fs::read_dir(dir) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if let Ok(meta) = fs::symlink_metadata(&p) {
                        if is_reparse_or_symlink(&meta) {
                            continue;
                        }
                        if meta.is_dir() {
                            let _ = fs::remove_dir_all(&p);
                        } else {
                            let _ = fs::remove_file(&p);
                        }
                    }
                }
            }
            let _ = fs::remove_dir(dir);
            if !dir.exists() {
                Ok(())
            } else {
                Err(first_err)
            }
        }
    }
}
