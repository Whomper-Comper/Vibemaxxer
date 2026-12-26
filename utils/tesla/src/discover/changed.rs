//! Which targets the changed files affect.

use super::*;

pub(super) fn detect_changed_paths(root: &Path) -> Option<Vec<String>> {
    // Porcelain paths are relative to the repository root, which may be above `root`.
    let prefix = run_git(root, &["rev-parse", "--show-prefix"])?
        .trim()
        .to_string();
    let raw = run_git(root, &["status", "--porcelain", "--untracked-files=all"])?;
    let mut paths = Vec::new();
    for line in raw.lines() {
        if line.len() < 4 {
            continue;
        }
        // A rename affects both the old and the new location.
        for p in line[3..].trim().split(" -> ") {
            let clean = p.trim_matches('"').replace('\\', "/");
            if let Some(rel) = clean.strip_prefix(&prefix)
                && !rel.is_empty()
            {
                paths.push(rel.to_string());
            }
        }
    }
    Some(paths)
}

/// Documentation and repo metadata that no build or test reads from the repository root.
pub(super) fn is_doc_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    name.ends_with(".md")
        || name.starts_with("license")
        || matches!(
            name.as_str(),
            ".gitignore" | ".gitattributes" | ".editorconfig" | ".env.example"
        )
}

/// Root-level build and config files can affect any target; root docs cannot.
pub(super) fn affects_every_target(path: &str) -> bool {
    path.starts_with(".cargo/") || (!path.contains('/') && !is_doc_file(path))
}

pub(super) fn path_contains(parent_rel: &str, path: &str) -> bool {
    let parent = parent_rel.trim_end_matches('/');
    path == parent
        || path
            .strip_prefix(parent)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub(super) fn path_changed(rel: &str, changed_paths: &[String]) -> bool {
    changed_paths.iter().any(|p| path_contains(rel, p))
}

pub(super) fn target_matches_changed(target_rel: &str, changed_paths: &[String]) -> bool {
    if target_rel == "." {
        return !changed_paths.is_empty();
    }
    changed_paths
        .iter()
        .any(|p| path_contains(target_rel, p) || affects_every_target(p))
}
