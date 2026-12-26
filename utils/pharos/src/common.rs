use std::path::{Path, PathBuf};

pub use toolkit_core::paths::{is_reparse_or_symlink, norm_slashes, strip_verbatim};

pub const AGENTS_MD_MAX_BYTES: u64 = 24_000;
pub const AGENTS_MD_WARN_BYTES: u64 = 19_000;
pub const WORKSPACE_AGENTS_WARN_BYTES: u64 = 4_000;
pub const SKILL_HEADER_WARN_BYTES: u64 = 260;

pub fn default_gemini_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".gemini"))
}

pub fn est_tokens(bytes: u64) -> u64 {
    if bytes == 0 { 0 } else { bytes.div_ceil(4) }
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
