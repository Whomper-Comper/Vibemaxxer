use toolkit_core::library::read_entries;
use toolkit_core::paths::{is_reparse_or_symlink, norm_key, strip_verbatim};
use crate::watch::model::WatchOptions;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_vibecode_qol() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads").join("Vibecode-QOL"))
        .filter(|p| p.join(".git").exists())
}

pub fn default_library_json() -> Option<PathBuf> {
    toolkit_core::projects::library_json()
}

pub fn default_projects_root() -> Option<PathBuf> {
    Some(toolkit_core::projects::projects_dir()).filter(|p| p.is_dir())
}

pub fn discover_repos(opts: &WatchOptions) -> Vec<PathBuf> {
    let mut by_key: BTreeMap<String, PathBuf> = BTreeMap::new();

    if opts.use_default_roots {
        if let Some(vq) = default_vibecode_qol() {
            insert_if_git(&vq, &mut by_key);
        }
        let lib_path = opts.library_json.clone().or_else(default_library_json);
        if let Some(lp) = lib_path {
            for entry in read_entries(&lp) {
                insert_if_git(&entry.path, &mut by_key);
            }
        }
        if let Some(root) = default_projects_root() {
            scan_for_git_repos(&root, 0, 2, &mut by_key);
        }
    } else if let Some(ref lp) = opts.library_json {
        for entry in read_entries(lp) {
            insert_if_git(&entry.path, &mut by_key);
        }
    }

    for root in &opts.roots {
        if root.join(".git").exists() {
            insert_if_git(root, &mut by_key);
        } else if root.is_dir() {
            scan_for_git_repos(root, 0, 2, &mut by_key);
        }
    }

    by_key.into_values().collect()
}

fn insert_if_git(dir: &Path, map: &mut BTreeMap<String, PathBuf>) {
    if !dir.join(".git").exists() {
        return;
    }
    let abs = strip_verbatim(fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
    let key = norm_key(&abs);
    map.entry(key).or_insert(abs);
}

fn scan_for_git_repos(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    map: &mut BTreeMap<String, PathBuf>,
) {
    if dir.join(".git").exists() {
        insert_if_git(dir, map);
        return;
    }
    if depth >= max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) || !meta.is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_ascii_lowercase();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | ".venv" | "venv" | "__pycache__" | "dist"
        ) {
            continue;
        }
        scan_for_git_repos(&p, depth + 1, max_depth, map);
    }
}
