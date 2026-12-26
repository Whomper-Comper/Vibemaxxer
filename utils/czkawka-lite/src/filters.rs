use crate::model::ScanConfig;
use std::fs;
use std::path::{Path, PathBuf};

pub use toolkit_core::paths::{is_reparse_or_symlink, strip_verbatim as strip_verbatim_prefix};

/// Developer, VCS, cache, and system directories excluded by default so build
/// artifacts do not flood duplicate scans with noisy false positives.
pub const DEFAULT_EXCLUDED_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".nuxt",
    "appdata",
    "$recycle.bin",
    "system volume information",
];

/// Checks whether a directory should be skipped during traversal.
pub fn should_exclude_dir(path: &Path, config: &ScanConfig) -> bool {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        if config.use_default_excludes && DEFAULT_EXCLUDED_DIR_NAMES.contains(&lower.as_str()) {
            return true;
        }
    }
    matches_user_excludes(path, &config.exclude_patterns)
}

/// Checks whether a file matches user-supplied exclude patterns.
pub fn should_exclude_file(path: &Path, config: &ScanConfig) -> bool {
    matches_user_excludes(path, &config.exclude_patterns)
}

fn matches_user_excludes(path: &Path, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    let path_norm = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    for raw in patterns {
        let pat = raw.trim().replace('\\', "/").to_ascii_lowercase();
        if pat.is_empty() {
            continue;
        }
        if pat.contains('*') || pat.contains('?') {
            if wildcard_match(&pat, &file_name) || wildcard_match(&pat, &path_norm) {
                return true;
            }
        } else if pat.contains('/') {
            if path_norm.contains(&pat) {
                return true;
            }
        } else if file_name == pat || path_norm.split('/').any(|seg| seg == pat) {
            return true;
        }
    }
    false
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// False-positive safety guard for common runtime DLLs, game engine assets,
/// active game save `.bak`s, and 0-byte sentinel markers.
pub fn safe_guard_reason(path: &Path, is_dir: bool) -> Option<&'static str> {
    if is_dir {
        return None;
    }
    let name_lower = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let path_lower = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();

    // 0-byte sentinel / project marker files
    if matches!(
        name_lower.as_str(),
        ".libraryignore" | ".gitkeep" | ".keep" | ".extracted" | "__init__.py" | ".nojekyll"
    ) {
        return Some("sentinel marker file");
    }

    // .NET / app runtime DLL pairs (e.g. mscordaccore.dll)
    if name_lower.starts_with("mscordaccore") && name_lower.ends_with(".dll") {
        return Some(".NET runtime DLL");
    }

    // Unity level assets inside *_Data/
    if name_lower.ends_with(".ress") && path_lower.contains("_data/") {
        return Some("Unity engine data asset");
    }

    // Active game save safety backups (e.g. Terraria / tModLoader under My Games)
    if (name_lower.ends_with(".bak") || name_lower.contains(".bak-"))
        && path_lower.contains("/my games/")
    {
        return Some("game save backup under My Games");
    }

    None
}

/// Identifies leftover backup, temp, crash-dump, or lock files for TempFiles mode.
pub fn is_temp_or_bak_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("~$") || lower.starts_with(".lock_") {
        return true;
    }
    lower.ends_with(".bak")
        || lower.ends_with(".tmp")
        || lower.ends_with(".temp")
        || lower.ends_with(".dmp")
        || lower.contains(".pre-") && lower.ends_with(".bak")
}

/// Removes child root directories that are already covered by an ancestor root
/// and deduplicates identical canonical roots so files are never scanned twice.
pub fn normalize_root_dirs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut canonical: Vec<PathBuf> = dirs
        .iter()
        .filter(|d| d.is_dir())
        .map(|d| strip_verbatim_prefix(fs::canonicalize(d).unwrap_or_else(|_| d.clone())))
        .collect();

    canonical.sort_by_key(|p| p.components().count());
    let mut kept: Vec<PathBuf> = Vec::with_capacity(canonical.len());
    for candidate in canonical {
        if kept.iter().any(|parent| candidate.starts_with(parent)) {
            continue;
        }
        kept.push(candidate);
    }
    kept
}
