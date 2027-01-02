pub mod disk;
pub mod library;
pub mod ports;
pub mod ps;
pub mod wait;
#[cfg(windows)]
mod win;

/// A program's name without `.exe`.
pub fn short_name(name: &str) -> &str {
    match name
        .len()
        .checked_sub(4)
        .and_then(|at| name.split_at_checked(at))
    {
        Some((stem, end)) if !stem.is_empty() && end.eq_ignore_ascii_case(".exe") => stem,
        _ => name,
    }
}
