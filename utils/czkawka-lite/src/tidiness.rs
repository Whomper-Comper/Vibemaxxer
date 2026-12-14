use crate::engine::emit_progress;
use crate::filters::{
    is_reparse_or_symlink, is_temp_or_bak_file, normalize_root_dirs, safe_guard_reason,
    should_exclude_dir, should_exclude_file,
};
use crate::model::{
    FileRecord, ScanConfig, ScanMode, ScanOutput, ScanProgress, ScanStage, system_time_to_unix,
};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Instant;

pub fn run_tidiness_scan(
    mode: ScanMode,
    config: &ScanConfig,
    cancel: &Arc<AtomicBool>,
    progress: Option<&Sender<ScanProgress>>,
) -> ScanOutput {
    let started = Instant::now();
    let mut output = ScanOutput::empty(mode);
    let roots = normalize_root_dirs(&config.dirs);
    if roots.is_empty() {
        output.stats.duration_ms = started.elapsed().as_millis() as u64;
        emit_progress(
            progress,
            ScanStage::Done,
            0,
            0,
            0,
            0,
            "No valid directories selected.",
        );
        return output;
    }

    emit_progress(
        progress,
        ScanStage::ScanningTidiness,
        0,
        0,
        0,
        0,
        format!("Running {} scan...", mode.label()),
    );

    match mode {
        ScanMode::EmptyFolders => {
            for root in &roots {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let _ = walk_empty_folders(root, true, config, cancel, &mut output);
            }
            output.empty_folders.sort();
        }
        ScanMode::EmptyFiles | ScanMode::TempFiles => {
            let mut stack: Vec<_> = roots.into_iter().rev().collect();
            while let Some(dir) = stack.pop() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                output.stats.dirs_visited += 1;
                let entries = match fs::read_dir(&dir) {
                    Ok(rd) => rd,
                    Err(e) => {
                        output.stats.errors.push(format!("{}: {e}", dir.display()));
                        continue;
                    }
                };
                for entry_res in entries {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(entry) = entry_res else {
                        continue;
                    };
                    let path = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if config.skip_reparse_points && is_reparse_or_symlink(&meta) {
                        output.stats.skipped_excluded += 1;
                        continue;
                    }
                    if meta.is_dir() {
                        if should_exclude_dir(&path, config) {
                            output.stats.skipped_excluded += 1;
                            continue;
                        }
                        stack.push(path);
                        continue;
                    }
                    if !meta.is_file() {
                        continue;
                    }
                    if should_exclude_file(&path, config) {
                        output.stats.skipped_excluded += 1;
                        continue;
                    }
                    if config.use_safe_guard && safe_guard_reason(&path, false).is_some() {
                        output.stats.skipped_protected += 1;
                        continue;
                    }

                    output.stats.files_visited += 1;
                    let size = meta.len();
                    let modified_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
                    match mode {
                        ScanMode::EmptyFiles if size == 0 => {
                            output.empty_files.push(FileRecord {
                                path,
                                size: 0,
                                modified_unix,
                                hash: String::new(),
                            });
                        }
                        ScanMode::TempFiles if is_temp_or_bak_file(&path) => {
                            output.temp_files.push(FileRecord {
                                path,
                                size,
                                modified_unix,
                                hash: String::new(),
                            });
                        }
                        _ => {}
                    }
                }
            }
            output.empty_files.sort_by(|a, b| a.path.cmp(&b.path));
            output
                .temp_files
                .sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
        }
        ScanMode::Duplicates => {}
    }

    output.stats.duration_ms = started.elapsed().as_millis() as u64;
    emit_progress(
        progress,
        if cancel.load(Ordering::Relaxed) {
            ScanStage::Cancelled
        } else {
            ScanStage::Done
        },
        output.stats.files_visited,
        output.stats.files_visited,
        0,
        0,
        "Scan complete.",
    );
    output
}

/// Returns `true` when `dir` is completely empty or contains only empty subdirectories.
fn walk_empty_folders(
    dir: &Path,
    is_root: bool,
    config: &ScanConfig,
    cancel: &Arc<AtomicBool>,
    output: &mut ScanOutput,
) -> bool {
    if cancel.load(Ordering::Relaxed) {
        return false;
    }
    output.stats.dirs_visited += 1;
    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            output.stats.errors.push(format!("{}: {e}", dir.display()));
            return false;
        }
    };

    let mut all_children_empty = true;
    let mut sub_empty_candidates = Vec::new();
    for entry_res in entries {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let Ok(entry) = entry_res else {
            all_children_empty = false;
            continue;
        };
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            all_children_empty = false;
            continue;
        };
        if config.skip_reparse_points && is_reparse_or_symlink(&meta) {
            output.stats.skipped_excluded += 1;
            all_children_empty = false;
            continue;
        }
        if meta.is_dir() {
            if should_exclude_dir(&path, config) {
                output.stats.skipped_excluded += 1;
                all_children_empty = false;
                continue;
            }
            if walk_empty_folders(&path, false, config, cancel, output) {
                sub_empty_candidates.push(path);
            } else {
                all_children_empty = false;
            }
        } else {
            output.stats.files_visited += 1;
            all_children_empty = false;
        }
    }

    if all_children_empty && !is_root {
        // Parent is itself completely empty (or holds only empty subfolders): report
        // the highest empty folder in this branch to keep output concise.
        true
    } else {
        output.empty_folders.extend(sub_empty_candidates);
        false
    }
}
