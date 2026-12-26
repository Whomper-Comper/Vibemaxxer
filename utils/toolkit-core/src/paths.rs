//! Path and size helpers.

use std::fs;
use std::path::{Path, PathBuf};

/// True for symlinks and Windows NTFS junctions (reparse points). Walks and deletions must
/// not follow either.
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

/// Removes the `\\?\` prefix that `fs::canonicalize` adds on Windows.
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(s) = path.to_str() {
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path
}

/// The path with forward slashes, for display and JSON.
pub fn norm_slashes(p: &Path) -> String {
    strip_verbatim(p.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
}

/// A key for comparing paths: forward slashes, no trailing slash, lower case on Windows.
pub fn norm_key(p: &Path) -> String {
    let s = norm_slashes(p).trim_end_matches('/').to_string();
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s
    }
}

pub fn format_bytes(bytes: u64) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_short_and_readable() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(250 * 1024 * 1024), "250 MB");
    }

    #[cfg(windows)]
    #[test]
    fn verbatim_prefixes_are_removed_and_keys_ignore_case() {
        let clean = |s: &str| strip_verbatim(PathBuf::from(s));
        assert_eq!(clean(r"\\?\C:\a"), PathBuf::from(r"C:\a"));
        assert_eq!(clean(r"\\?\UNC\srv\share"), PathBuf::from(r"\\srv\share"));
        assert_eq!(norm_key(Path::new(r"\\?\C:\Work\App\")), "c:/work/app");
    }
}
