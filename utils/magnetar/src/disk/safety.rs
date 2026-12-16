use crate::disk::model::DriveSpace;
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn format_bytes(bytes: u64) -> String {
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

pub fn norm_slashes(p: &Path) -> String {
    strip_verbatim(p.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
}

pub fn norm_key(p: &Path) -> String {
    let s = norm_slashes(p).trim_end_matches('/').to_string();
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

/// Returns true when metadata represents a symlink or Windows NTFS junction/reparse point.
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

/// Measures a file or directory tree safely in parallel, skipping junctions/symlinks.
pub fn measure_path_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if is_reparse_or_symlink(&meta) {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(rd) = fs::read_dir(path) else {
        return 0;
    };
    let entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.par_iter().map(|p| measure_subtree_serial(p)).sum()
}

fn measure_subtree_serial(root: &Path) -> u64 {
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
            for entry in rd.flatten() {
                stack.push(entry.path());
            }
        }
    }
    total
}

/// Returns true if a path under ~/.gemini is strictly protected and MUST NEVER be deleted.
pub fn is_protected_gemini_path(path: &Path, gemini_root: &Path, active_conv: Option<&str>) -> bool {
    let p_norm = norm_key(path);
    let g_norm = norm_key(gemini_root);
    if !p_norm.starts_with(&g_norm) {
        return false;
    }
    let rel = p_norm
        .strip_prefix(&g_norm)
        .unwrap_or("")
        .trim_start_matches('/');

    if rel.is_empty() {
        return true;
    }
    if rel == "agents.md"
        || rel == "config"
        || rel.starts_with("config/")
        || rel == "antigravity/conversations"
        || rel.starts_with("antigravity/conversations/")
        || rel == "antigravity/conversation_summaries.db"
        || rel == "antigravity/mcp"
        || rel.starts_with("antigravity/mcp/")
        || rel == "antigravity/bin"
        || rel.starts_with("antigravity/bin/")
    {
        return true;
    }
    if rel.ends_with(".md") || rel.ends_with(".jsonl") {
        return true;
    }
    if let Some(conv) = active_conv
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        let active_prefix = format!("antigravity/brain/{conv}");
        if rel == active_prefix || rel.starts_with(&format!("{active_prefix}/")) {
            return true;
        }
    }
    false
}

/// Hard-protects compiled release executables and core secrets/VCS files.
pub fn is_hard_protected_file(path: &Path) -> bool {
    let p_norm = norm_key(path);
    let fname = p_norm.rsplit('/').next().unwrap_or(&p_norm);
    if p_norm.contains("/.git/") || p_norm.ends_with("/.git") {
        return true;
    }
    if fname == ".env" || fname == "access-policy.toml" {
        return true;
    }
    if p_norm.contains("/target/release/") && (fname.ends_with(".exe") || fname.ends_with(".dll")) {
        return true;
    }
    false
}

pub fn list_tracked_files(repo_root: &Path) -> HashSet<String> {
    let mut set = HashSet::new();
    if !repo_root.join(".git").exists() {
        return set;
    }
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo_root)
        .arg("-c")
        .arg("core.quotepath=false")
        .args(["ls-files"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return set;
    };
    if !out.status.success() {
        return set;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let t = line.trim().replace('\\', "/");
        if !t.is_empty() {
            set.insert(if cfg!(windows) {
                t.to_ascii_lowercase()
            } else {
                t
            });
        }
    }
    set
}

pub fn has_tracked_under(tracked: &HashSet<String>, rel_dir: &str) -> bool {
    let key = if cfg!(windows) {
        rel_dir
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    } else {
        rel_dir.replace('\\', "/").trim_end_matches('/').to_string()
    };
    let prefix = format!("{key}/");
    tracked
        .iter()
        .any(|item| item == &key || item.starts_with(&prefix))
}

pub fn query_drive_space(path: &Path) -> Option<DriveSpace> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let abs = strip_verbatim(fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
        let s = abs.to_string_lossy();
        let root = if s.len() >= 2 && s.as_bytes()[1] == b':' {
            format!("{}\\", &s[..2])
        } else {
            return None;
        };
        let wide: Vec<u16> = std::ffi::OsStr::new(&root)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut total_free,
            )
        };
        if ok != 0 {
            let gb = 1024.0 * 1024.0 * 1024.0;
            return Some(DriveSpace {
                drive: root,
                free_bytes: free_avail,
                total_bytes: total,
                free_gb: ((free_avail as f64 / gb) * 100.0).round() / 100.0,
                total_gb: ((total as f64 / gb) * 100.0).round() / 100.0,
            });
        }
        None
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}
