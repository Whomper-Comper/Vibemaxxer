use crate::model::{DuplicateGroup, ScanMode, ScanOutput};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteAction {
    RecycleBin,
    Permanent,
}

#[derive(Debug, Clone, Default)]
pub struct DeleteResult {
    pub deleted: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
    pub bytes_reclaimed: u64,
}

/// Returns hashes of any duplicate groups where *every* file in the group is selected.
pub fn find_all_selected_groups(
    groups: &[DuplicateGroup],
    selected: &HashSet<PathBuf>,
) -> Vec<String> {
    groups
        .iter()
        .filter(|g| !g.files.is_empty() && g.files.iter().all(|f| selected.contains(&f.path)))
        .map(|g| g.hash.clone())
        .collect()
}

/// Executes safe deletion (Recycle Bin via `trash`, or permanent removal).
pub fn execute_delete(paths: &[PathBuf], mode: ScanMode, action: DeleteAction) -> DeleteResult {
    let mut result = DeleteResult::default();
    if paths.is_empty() {
        return result;
    }

    let sizes: Vec<u64> = paths
        .iter()
        .map(|p| {
            fs::symlink_metadata(p)
                .map(|m| if m.is_file() { m.len() } else { 0 })
                .unwrap_or(0)
        })
        .collect();

    match action {
        DeleteAction::RecycleBin => {
            if trash::delete_all(paths).is_ok() {
                result.bytes_reclaimed = sizes.iter().sum();
                result.deleted.extend(paths.iter().cloned());
                return result;
            }
            // Fallback per-item if a single locked/missing item failed the batch
            for (path, size) in paths.iter().zip(sizes.iter()) {
                match trash::delete(path) {
                    Ok(()) => {
                        result.bytes_reclaimed += *size;
                        result.deleted.push(path.clone());
                    }
                    Err(e) => result.failed.push((path.clone(), e.to_string())),
                }
            }
        }
        DeleteAction::Permanent => {
            for (path, size) in paths.iter().zip(sizes.iter()) {
                let res = if mode == ScanMode::EmptyFolders || path.is_dir() {
                    fs::remove_dir_all(path)
                } else {
                    fs::remove_file(path)
                };
                match res {
                    Ok(()) => {
                        result.bytes_reclaimed += *size;
                        result.deleted.push(path.clone());
                    }
                    Err(e) => result.failed.push((path.clone(), e.to_string())),
                }
            }
        }
    }

    result
}

/// Removes deleted paths from an in-memory `ScanOutput` so the UI updates
/// immediately without forcing a full re-scan.
pub fn prune_deleted_from_output(output: &mut ScanOutput, deleted: &HashSet<PathBuf>) {
    for group in &mut output.groups {
        group.files.retain(|f| !deleted.contains(&f.path));
        group.wasted_bytes = group
            .size
            .saturating_mul(group.files.len().saturating_sub(1) as u64);
    }
    output.groups.retain(|g| g.files.len() >= 2);
    output.empty_folders.retain(|p| !deleted.contains(p));
    output.empty_files.retain(|f| !deleted.contains(&f.path));
    output.temp_files.retain(|f| !deleted.contains(&f.path));
}
