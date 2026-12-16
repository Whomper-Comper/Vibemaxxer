use std::fs;
use std::path::{Path, PathBuf};

pub const AGENTS_MD_MAX_BYTES: u64 = 24_000;
pub const AGENTS_MD_WARN_BYTES: u64 = 19_000;
pub const WORKSPACE_AGENTS_WARN_BYTES: u64 = 4_000;
pub const SKILL_HEADER_WARN_BYTES: u64 = 260;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn default_gemini_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".gemini"))
}

pub fn est_tokens(bytes: u64) -> u64 {
    if bytes == 0 { 0 } else { bytes.div_ceil(4) }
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

pub fn norm_slashes(p: &Path) -> String {
    strip_verbatim(p.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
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

pub fn rel_display(root: &Path, target: &Path) -> String {
    target
        .strip_prefix(root)
        .map(|p| {
            let s = p.to_string_lossy().replace('\\', "/");
            if s.is_empty() { ".".to_string() } else { s }
        })
        .unwrap_or_else(|_| target.to_string_lossy().replace('\\', "/"))
}
