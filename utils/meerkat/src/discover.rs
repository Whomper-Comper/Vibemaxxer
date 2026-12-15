use crate::model::WatchOptions;
use serde_json::Value;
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
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| {
            PathBuf::from(h)
                .join("Downloads")
                .join("Antigravity")
                .join("library.json")
        })
        .filter(|p| p.is_file())
}

pub fn default_antigravity_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads").join("Antigravity"))
        .filter(|p| p.is_dir())
}

pub fn discover_repos(opts: &WatchOptions) -> Vec<PathBuf> {
    let mut by_key: BTreeMap<String, PathBuf> = BTreeMap::new();

    if opts.use_default_roots {
        if let Some(vq) = default_vibecode_qol() {
            insert_if_git(&vq, &mut by_key);
        }
        let lib_path = opts.library_json.clone().or_else(default_library_json);
        if let Some(lp) = lib_path {
            for p in load_library_paths(&lp) {
                insert_if_git(&p, &mut by_key);
            }
        }
        if let Some(ag) = default_antigravity_root() {
            scan_for_git_repos(&ag, 0, 2, &mut by_key);
        }
    } else if let Some(ref lp) = opts.library_json {
        for p in load_library_paths(lp) {
            insert_if_git(&p, &mut by_key);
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

fn load_library_paths(lib_json: &Path) -> Vec<PathBuf> {
    let Ok(raw) = fs::read_to_string(lib_json) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(projects) = val.get("projects").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in projects {
        if let Some(s) = p.get("path").and_then(|v| v.as_str()) {
            out.push(PathBuf::from(s));
        }
    }
    out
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

pub fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn norm_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s
    }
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
