//! Moves the whole projects folder and leaves a link at the old path, so everything that
//! still uses the old path keeps working.

use crate::model::{LibraryManifest, MANIFEST_FILE_NAME};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use toolkit_core::locks::find_locks;

const MAX_SCAN_BYTES: u64 = 1024 * 1024;
const TEXT_EXTENSIONS: [&str; 16] = [
    "json", "toml", "yaml", "yml", "ini", "cfg", "env", "md", "txt", "ps1", "cmd", "bat", "py",
    "js", "mjs", "ts",
];

#[derive(Debug, Default)]
pub struct RelocateReport {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Paths rewritten inside library.json.
    pub library_paths: usize,
    /// Other files that mention the old path. They keep working through the link.
    pub mentions: Vec<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProcessInfo {
    process_id: u32,
    parent_process_id: u32,
    name: Option<String>,
    command_line: Option<String>,
    executable_path: Option<String>,
}

pub fn relocate(from: &Path, to: &Path, dry_run: bool) -> Result<RelocateReport> {
    relocate_with(from, to, dry_run, &create_link)
}

/// `link` creates the link at the first path, pointing to the second.
pub fn relocate_with(
    from: &Path,
    to: &Path,
    dry_run: bool,
    link: &dyn Fn(&Path, &Path) -> Result<()>,
) -> Result<RelocateReport> {
    let from = std::path::absolute(from)?;
    let to = std::path::absolute(to)?;
    let manifest_path = from.join(MANIFEST_FILE_NAME);

    if fs::symlink_metadata(&from)
        .with_context(|| format!("Cannot open {}", from.display()))?
        .file_type()
        .is_symlink()
    {
        bail!("{} is already a link; nothing to move", from.display());
    }
    if !manifest_path.is_file() {
        bail!("{} has no {MANIFEST_FILE_NAME}", from.display());
    }
    if fs::symlink_metadata(&to).is_ok() {
        bail!(
            "{} already exists; choose a path that does not",
            to.display()
        );
    }
    if to.starts_with(&from) {
        bail!("The new folder cannot be inside the old one");
    }
    let parent = to
        .parent()
        .context("The new folder needs a parent folder")?;
    if !parent.is_dir() {
        bail!("{} does not exist", parent.display());
    }

    let before = fs::read_to_string(&manifest_path)?;
    let manifest: LibraryManifest = serde_json::from_str(before.trim_start_matches('\u{feff}'))
        .context("Invalid library.json")?;
    let errors = manifest.validate(&from);
    if !errors.is_empty() {
        bail!("Fix library.json first:\n  {}", errors.join("\n  "));
    }

    let users = processes_using(&from)?;
    if !users.is_empty() {
        bail!(
            "Stop these programs first; they run from {}:\n  {}",
            from.display(),
            users.join("\n  ")
        );
    }

    let (after, library_paths) = replace_path(&before, &from, &to);
    let mut report = RelocateReport {
        mentions: files_mentioning(&from),
        library_paths,
        from: from.clone(),
        to: to.clone(),
    };
    if dry_run {
        return Ok(report);
    }

    if let Err(cause) = fs::rename(&from, &to) {
        bail!(
            "Could not rename {} to {}: {cause}. {}",
            from.display(),
            to.display(),
            blocked_by(&from)
        );
    }
    let finish = || -> Result<()> {
        link(&from, &to)?;
        fs::write(to.join(MANIFEST_FILE_NAME), &after)?;
        let moved = LibraryManifest::load(&to.join(MANIFEST_FILE_NAME))?;
        let errors = moved.validate(&to);
        if !errors.is_empty() {
            bail!(
                "library.json is not valid after the move: {}",
                errors.join("; ")
            );
        }
        Ok(())
    };
    if let Err(cause) = finish() {
        undo(&from, &to, &before).with_context(|| {
            format!(
                "The move failed ({cause:#}) and could not be undone; the projects are in {}",
                to.display()
            )
        })?;
        return Err(cause.context("The move failed and was undone"));
    }

    // Files inside the folder have moved with it.
    for p in &mut report.mentions {
        if let Ok(rel) = p.strip_prefix(&from) {
            *p = to.join(rel);
        }
    }
    Ok(report)
}

/// Names the programs that hold the folder or anything in it open.
fn blocked_by(dir: &Path) -> String {
    let holders = find_locks(dir).map(|r| r.holders).unwrap_or_default();
    if holders.is_empty() {
        return "No program was found holding it; the new path may be on another drive".to_string();
    }
    let list: Vec<String> = holders
        .iter()
        .map(|h| format!("{} (PID {}): {}", h.name, h.pid, h.paths[0].display()))
        .collect();
    format!(
        "Close what these programs have open:\n  {}",
        list.join("\n  ")
    )
}

fn undo(from: &Path, to: &Path, library: &str) -> Result<()> {
    if let Ok(meta) = fs::symlink_metadata(from) {
        // Only ever remove a link here. remove_dir removes the link itself, not its target.
        if !meta.file_type().is_symlink() {
            bail!("{} is unexpectedly a real folder", from.display());
        }
        fs::remove_dir(from)?;
    }
    fs::write(to.join(MANIFEST_FILE_NAME), library)?;
    fs::rename(to, from)?;
    Ok(())
}

#[cfg(windows)]
fn create_link(link: &Path, target: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    // A junction needs no administrator rights, unlike a directory symlink.
    let out = Command::new("cmd.exe")
        .raw_arg(format!(
            "/D /C mklink /J \"{}\" \"{}\"",
            link.display(),
            target.display()
        ))
        .output()?;
    if !out.status.success() {
        bail!(
            "Could not create the link: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn create_link(link: &Path, target: &Path) -> Result<()> {
    std::os::unix::fs::symlink(target, link)?;
    Ok(())
}

/// Programs whose executable or command line is inside `dir`, except this one and its parents.
#[cfg(windows)]
fn processes_using(dir: &Path) -> Result<Vec<String>> {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
        Get-CimInstance Win32_Process | \
        Select-Object ProcessId,ParentProcessId,Name,CommandLine,ExecutablePath | \
        ConvertTo-Json -Compress";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .context("Could not list running programs")?;
    let all: Vec<ProcessInfo> = serde_json::from_slice(&out.stdout)
        .context("Could not read the list of running programs")?;

    let mut own = vec![std::process::id()];
    while let Some(parent) = all
        .iter()
        .find(|p| Some(&p.process_id) == own.last())
        .map(|p| p.parent_process_id)
        .filter(|id| !own.contains(id))
    {
        own.push(parent);
    }
    Ok(all
        .iter()
        .filter(|p| !own.contains(&p.process_id))
        .filter(|p| {
            [&p.command_line, &p.executable_path]
                .into_iter()
                .flatten()
                .any(|text| find_path(text, dir).is_some())
        })
        .map(|p| {
            format!(
                "{} (PID {})",
                p.name.as_deref().unwrap_or("?"),
                p.process_id
            )
        })
        .collect())
}

#[cfg(not(windows))]
fn processes_using(_dir: &Path) -> Result<Vec<String>> {
    Ok(Vec::new())
}

/// Every way a path is written in configs: JSON-escaped, native, and with forward slashes.
pub(crate) fn spellings(path: &Path) -> [(String, &'static str); 3] {
    let native = path.to_string_lossy().replace('/', "\\");
    ["\\\\", "\\", "/"].map(|sep| (native.replace('\\', sep), sep))
}

/// Finds `needle` ignoring ASCII case, as a complete path: `C:\A` is not found in `C:\A-old`.
pub(crate) fn find_spelling(text: &str, needle: &str) -> Option<usize> {
    let (hay, pat) = (text.as_bytes(), needle.as_bytes());
    (0..(hay.len() + 1).saturating_sub(pat.len())).find(|&i| {
        hay[i..i + pat.len()].eq_ignore_ascii_case(pat)
            && match hay.get(i + pat.len()) {
                None => true,
                Some(c) => b"\\/\"'`;,)]}>\r\n".contains(c),
            }
    })
}

fn find_path(text: &str, path: &Path) -> Option<usize> {
    spellings(path)
        .iter()
        .find_map(|(needle, _)| find_spelling(text, needle))
}

fn replace_path(text: &str, old: &Path, new: &Path) -> (String, usize) {
    let mut out = text.to_string();
    let mut count = 0;
    for ((needle, _), (value, _)) in spellings(old).into_iter().zip(spellings(new)) {
        let mut done = String::new();
        let mut rest = out.as_str();
        while let Some(at) = find_spelling(rest, &needle) {
            done.push_str(&rest[..at]);
            done.push_str(&value);
            rest = &rest[at + needle.len()..];
            count += 1;
        }
        done.push_str(rest);
        out = done;
    }
    (out, count)
}

/// Looks where paths are normally configured: agent and MCP settings, and the top-level files
/// of the projects folder, its groups and its projects. A full scan would take minutes.
fn files_mentioning(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let home = PathBuf::from(home);
        files.push(home.join(".claude.json"));
        files.push(home.join(".gemini/config/mcp_config.json"));
        files.push(home.join(".gemini/antigravity/mcp_config.json"));
    }
    collect_text_files(root, 2, &mut files);
    files.retain(|p| {
        p.file_name().is_some_and(|n| n != MANIFEST_FILE_NAME)
            && fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_SCAN_BYTES)
            && fs::read(p).is_ok_and(|b| find_path(&String::from_utf8_lossy(&b), root).is_some())
    });
    files
}

fn collect_text_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if kind.is_dir() {
            if depth > 0 && !matches!(name.as_str(), ".git" | "node_modules" | "target" | ".venv") {
                collect_text_files(&path, depth - 1, out);
            }
        } else if kind.is_file()
            && name
                .rsplit('.')
                .next()
                .is_some_and(|ext| TEXT_EXTENSIONS.contains(&ext))
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_whole_paths_in_every_spelling_and_leaves_similar_names() {
        let old = Path::new(r"C:\Users\testuser\Downloads\Antigravity");
        let new = Path::new(r"C:\Users\testuser\Downloads\Projects");
        let text = r#"{"a":"C:\\Users\\testuser\\Downloads\\Antigravity\\ai","b":"c:/users/testuser/downloads/antigravity","c":"C:\\Users\\testuser\\Downloads\\Antigravity-old","id":"discord/discord-antigravity-mcp"} C:\Users\testuser\Downloads\Antigravity"#;
        let (out, count) = replace_path(text, old, new);
        assert_eq!(count, 3);
        assert_eq!(
            out,
            r#"{"a":"C:\\Users\\testuser\\Downloads\\Projects\\ai","b":"C:/Users/testuser/Downloads/Projects","c":"C:\\Users\\testuser\\Downloads\\Antigravity-old","id":"discord/discord-antigravity-mcp"} C:\Users\testuser\Downloads\Projects"#
        );
    }
}
