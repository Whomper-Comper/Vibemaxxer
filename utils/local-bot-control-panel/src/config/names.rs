//! Checks and cleans up paths, names and tokens.

use super::*;

pub fn strip_windows_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn expand_windows_env_vars(raw: &str) -> PathBuf {
    let clean = strip_windows_quotes(raw);
    let mut expanded = clean.clone();
    if expanded.contains("%USERPROFILE%")
        && let Ok(up) = std::env::var("USERPROFILE")
    {
        expanded = expanded.replace("%USERPROFILE%", &up);
    }
    if (expanded.starts_with("~/") || expanded.starts_with("~\\") || expanded == "~")
        && let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    {
        let rest = expanded
            .trim_start_matches('~')
            .trim_start_matches(['/', '\\']);
        return if rest.is_empty() {
            PathBuf::from(home)
        } else {
            PathBuf::from(home).join(rest)
        };
    }
    PathBuf::from(expanded)
}

pub fn is_valid_pm2_name(app: &str) -> bool {
    if app.is_empty() || app == "all" || app.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut chars = app.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn normalize_posix_dir(raw: &str) -> Result<String> {
    let t = raw.trim();
    if !t.starts_with('/') || t == "/" || t.split('/').any(|seg| seg == "..") {
        bail!("Remote bot install folder must be an absolute non-root Linux path without '..'.");
    }
    let mut parts = Vec::new();
    for seg in t.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        bail!("Remote bot install folder cannot be '/'.");
    }
    Ok(format!("/{}", parts.join("/")))
}

pub(super) fn normalize_windows_dir_key(raw: &str) -> String {
    strip_windows_quotes(raw)
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

pub fn slugify_pm2(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').chars().take(48).collect::<String>();
    let slug = if trimmed.is_empty() {
        "bot".to_string()
    } else {
        trimmed
    };
    if slug == "all" || slug.chars().all(|c| c.is_ascii_digit()) {
        format!("bot-{slug}")
    } else {
        slug
    }
}

pub fn percent_encode_token(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    for b in token.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
