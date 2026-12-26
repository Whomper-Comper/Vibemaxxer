use crate::config::{BotProfile, BotTarget, ServerConfig};
use crate::remote_ops::{run_scp_file, run_ssh_capture, sh_quote};
use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

pub const MAX_EDITOR_READ_BYTES: u64 = 512 * 1024;
pub const MAX_EDITOR_WRITE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_REMOTE_DOWNLOAD_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Dir,
    File,
    BrokenLink,
    Other,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub kind: EntryKind,
    pub is_symlink: bool,
    pub size: u64,
    pub mtime_secs: i64,
    pub mode: String,
    pub link_target: String,
}

#[derive(Debug, Clone)]
pub struct FileListing {
    pub path: String,
    pub home: String,
    pub entries: Vec<FileEntry>,
}

#[derive(Debug, Clone)]
pub struct FileContent {
    pub path: String,
    pub name: String,
    pub size: usize,
    pub binary: bool,
    pub content: String,
}

pub fn list_dir(server: &ServerConfig, bot: &BotProfile, target_path: &str) -> Result<FileListing> {
    match bot.target {
        BotTarget::LocalWindows => list_local_dir(bot, target_path),
        BotTarget::RemoteOracle => list_remote_dir(server, bot, target_path),
    }
}

pub fn read_file(server: &ServerConfig, bot: &BotProfile, file_path: &str) -> Result<FileContent> {
    match bot.target {
        BotTarget::LocalWindows => read_local_file(file_path),
        BotTarget::RemoteOracle => read_remote_file(server, file_path),
    }
}

pub fn write_file(
    server: &ServerConfig,
    bot: &BotProfile,
    file_path: &str,
    content: &str,
) -> Result<(String, usize)> {
    if content.len() > MAX_EDITOR_WRITE_BYTES {
        bail!("File content exceeds 2 MB editor limit.");
    }
    match bot.target {
        BotTarget::LocalWindows => write_local_file(file_path, content),
        BotTarget::RemoteOracle => write_remote_file(server, file_path, content),
    }
}

pub fn create_dir(server: &ServerConfig, bot: &BotProfile, dir_path: &str) -> Result<String> {
    match bot.target {
        BotTarget::LocalWindows => {
            let p = PathBuf::from(dir_path.trim());
            if p.as_os_str().is_empty() {
                bail!("Enter a folder path.");
            }
            if p.is_file() {
                bail!("A file already exists at {}", p.display());
            }
            fs::create_dir_all(&p)
                .with_context(|| format!("Failed to create folder {}", p.display()))?;
            Ok(p.to_string_lossy().to_string())
        }
        BotTarget::RemoteOracle => {
            let clean = validate_remote_path(dir_path, false)?;
            if clean == "/" || clean == "~" {
                bail!("Cannot create root or home directory.");
            }
            let script = format!(
                "set -e\n{}\n[ ! -e \"$RAW\" ] || [ -d \"$RAW\" ] || {{ echo \"@@EXP_ERR A file already exists at: $RAW\"; exit 1; }}\nmkdir -p -- \"$RAW\"\necho \"@@EXP_PATH $(cd \"$RAW\" && pwd -P)\"\n",
                expand_remote_var("RAW", &clean, "")
            );
            let out = run_explorer_ssh(server, &script, &server.mask_values())?;
            Ok(extract_tag(&out, "EXP_PATH").unwrap_or(clean))
        }
    }
}

pub fn rename_path(
    server: &ServerConfig,
    bot: &BotProfile,
    from_path: &str,
    to_path: &str,
) -> Result<String> {
    match bot.target {
        BotTarget::LocalWindows => {
            let from = PathBuf::from(from_path.trim());
            let to = PathBuf::from(to_path.trim());
            if !from.exists() {
                bail!("Source does not exist: {}", from.display());
            }
            if to.exists() {
                bail!("Destination already exists: {}", to.display());
            }
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&from, &to).with_context(|| {
                format!("Failed to rename {} to {}", from.display(), to.display())
            })?;
            Ok(to.to_string_lossy().to_string())
        }
        BotTarget::RemoteOracle => {
            let from_clean = validate_remote_path(from_path, false)?;
            let to_clean = validate_remote_path(to_path, false)?;
            if matches!(from_clean.as_str(), "/" | "~") || matches!(to_clean.as_str(), "/" | "~") {
                bail!("Cannot rename root or home directory.");
            }
            if from_clean == to_clean {
                bail!("Source and destination paths are identical.");
            }
            let script = format!(
                "set -e\n{}\n{}\n[ -e \"$FROM\" ] || [ -L \"$FROM\" ] || {{ echo \"@@EXP_ERR Source does not exist: $FROM\"; exit 1; }}\n\
[ ! -e \"$TO\" ] && [ ! -L \"$TO\" ] || {{ echo \"@@EXP_ERR Destination already exists: $TO\"; exit 1; }}\n\
mkdir -p -- \"$(dirname \"$TO\")\"\nmv -- \"$FROM\" \"$TO\"\necho \"@@EXP_PATH $TO\"\n",
                expand_remote_var("FROM", &from_clean, ""),
                expand_remote_var("TO", &to_clean, "")
            );
            let out = run_explorer_ssh(server, &script, &server.mask_values())?;
            Ok(extract_tag(&out, "EXP_PATH").unwrap_or(to_clean))
        }
    }
}

pub fn delete_path(server: &ServerConfig, bot: &BotProfile, target_path: &str) -> Result<()> {
    match bot.target {
        BotTarget::LocalWindows => delete_local_path(target_path),
        BotTarget::RemoteOracle => {
            let clean = validate_remote_path(target_path, false)?;
            if clean == "/" || clean == "~" {
                bail!("Refusing to delete root or home directory.");
            }
            let script = format!(
                "set -e\n{}\nTARGET=$(realpath -m -- \"$RAW\" 2>/dev/null || printf '%s' \"$RAW\")\n\
HOME_REAL=$(realpath -m -- \"$HOME\" 2>/dev/null || printf '%s' \"$HOME\")\n\
[ -n \"$TARGET\" ] && [ \"$TARGET\" != \"/\" ] && [ \"$TARGET\" != \"$HOME_REAL\" ] || {{ echo \"@@EXP_ERR Refusing to delete root or home directory.\"; exit 1; }}\n\
[ -e \"$RAW\" ] || [ -L \"$RAW\" ] || {{ echo \"@@EXP_ERR Path does not exist: $RAW\"; exit 1; }}\n\
rm -rf -- \"$RAW\"\necho \"@@EXP_OK 1\"\n",
                expand_remote_var("RAW", &clean, "")
            );
            let _ = run_explorer_ssh(server, &script, &server.mask_values())?;
            Ok(())
        }
    }
}

pub fn upload_local_file(
    server: &ServerConfig,
    bot: &BotProfile,
    source_local: &Path,
    dest_dir: &str,
) -> Result<String> {
    let fname = source_local
        .file_name()
        .and_then(|s| s.to_str())
        .context("Invalid source filename")?;
    match bot.target {
        BotTarget::LocalWindows => {
            let dest = PathBuf::from(dest_dir).join(fname);
            fs::copy(source_local, &dest)
                .with_context(|| format!("Failed copying to {}", dest.display()))?;
            Ok(dest.to_string_lossy().to_string())
        }
        BotTarget::RemoteOracle => {
            let remote_target = join_path(BotTarget::RemoteOracle, dest_dir, fname);
            let clean = validate_remote_path(&remote_target, false)?;
            let parent = parent_path(BotTarget::RemoteOracle, &clean);
            let mkdir_script = format!("mkdir -p -- {}", sh_quote(&parent));
            let _ = run_explorer_ssh(server, &mkdir_script, &server.mask_values())?;
            run_scp_file(server, source_local, &clean)?;
            if fname == ".env" {
                let _ = run_explorer_ssh(
                    server,
                    &format!("chmod 600 -- {}", sh_quote(&clean)),
                    &server.mask_values(),
                );
            }
            Ok(clean)
        }
    }
}

pub fn download_remote_file(
    server: &ServerConfig,
    remote_path: &str,
    dest_local: &Path,
) -> Result<usize> {
    let clean = validate_remote_path(remote_path, false)?;
    let script = format!(
        "set -e\n{}\n[ -e \"$RAW\" ] || {{ echo \"@@EXP_ERR File not found: $RAW\"; exit 1; }}\n\
[ -f \"$RAW\" ] || {{ echo \"@@EXP_ERR Only regular files can be downloaded.\"; exit 1; }}\n\
SIZE=$(wc -c < \"$RAW\")\n\
[ \"$SIZE\" -le {MAX_REMOTE_DOWNLOAD_BYTES} ] || {{ echo \"@@EXP_ERR File exceeds 25 MB download limit ($SIZE bytes).\"; exit 1; }}\n\
echo \"@@EXP_B64\"\nbase64 < \"$RAW\" | tr -d '\\n'\necho \"\"\necho \"@@EXP_END\"\n",
        expand_remote_var("RAW", &clean, "")
    );
    let out = run_explorer_ssh(server, &script, &[])?;
    let b64 = extract_b64(&out)?;
    let bytes = B64.decode(b64).context("Failed decoding downloaded file")?;
    fs::write(dest_local, &bytes)
        .with_context(|| format!("Failed writing {}", dest_local.display()))?;
    Ok(bytes.len())
}

// ---- Local Windows helpers ----

fn list_local_dir(bot: &BotProfile, target_path: &str) -> Result<FileListing> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    let dir = if target_path.trim().is_empty() {
        let d = bot.resolved_local_dir();
        if d.as_os_str().is_empty() {
            PathBuf::from(&home)
        } else {
            d
        }
    } else {
        PathBuf::from(target_path.trim())
    };
    if !dir.exists() {
        bail!("Path does not exist: {}", dir.display());
    }
    if !dir.is_dir() {
        bail!("Not a directory: {}", dir.display());
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&dir)
        .with_context(|| format!("Cannot open directory {}", dir.display()))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let sym_meta = fs::symlink_metadata(entry.path()).ok();
        let is_symlink = sym_meta
            .as_ref()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let meta = fs::metadata(entry.path()).ok();
        let kind = match (&meta, is_symlink) {
            (Some(m), _) if m.is_dir() => EntryKind::Dir,
            (Some(m), _) if m.is_file() => EntryKind::File,
            (None, true) => EntryKind::BrokenLink,
            _ => EntryKind::Other,
        };
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime_secs = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let readonly = meta
            .as_ref()
            .map(|m| m.permissions().readonly())
            .unwrap_or(false);
        let mode = if kind == EntryKind::Dir {
            "dir".to_string()
        } else if readonly {
            "ro".to_string()
        } else {
            "rw".to_string()
        };
        let link_target = if is_symlink {
            fs::read_link(entry.path())
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        entries.push(FileEntry {
            name,
            kind,
            is_symlink,
            size,
            mtime_secs,
            mode,
            link_target,
        });
    }
    Ok(FileListing {
        path: dir.to_string_lossy().to_string(),
        home,
        entries,
    })
}

fn read_local_file(file_path: &str) -> Result<FileContent> {
    let p = PathBuf::from(file_path.trim());
    if !p.exists() {
        bail!("File not found: {}", p.display());
    }
    if p.is_dir() {
        bail!("Cannot open a folder in the file editor.");
    }
    let meta = fs::metadata(&p)?;
    if meta.len() > MAX_EDITOR_READ_BYTES {
        bail!(
            "File is too large for the inline editor ({} bytes; max 512 KB).",
            meta.len()
        );
    }
    let bytes = fs::read(&p).with_context(|| format!("Failed to read {}", p.display()))?;
    let binary = bytes.contains(&0);
    let content = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&bytes).to_string()
    };
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    Ok(FileContent {
        path: p.to_string_lossy().to_string(),
        name,
        size: bytes.len(),
        binary,
        content,
    })
}

fn write_local_file(file_path: &str, content: &str) -> Result<(String, usize)> {
    let p = PathBuf::from(file_path.trim());
    if p.is_dir() {
        bail!("Cannot overwrite a directory with a file.");
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&p, content.as_bytes())
        .with_context(|| format!("Failed to write {}", p.display()))?;
    Ok((p.to_string_lossy().to_string(), content.len()))
}

fn delete_local_path(target_path: &str) -> Result<()> {
    let p = PathBuf::from(target_path.trim());
    if !p.exists() {
        bail!("Path does not exist: {}", p.display());
    }
    if p.parent().is_none() {
        bail!("Refusing to delete a drive or filesystem root.");
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let h = PathBuf::from(home);
        if p.eq_ignore_ascii_case_path(&h) {
            bail!("Refusing to delete the user home directory.");
        }
    }
    if p.is_dir() {
        fs::remove_dir_all(&p)
            .with_context(|| format!("Failed to delete folder {}", p.display()))?;
    } else {
        fs::remove_file(&p).with_context(|| format!("Failed to delete file {}", p.display()))?;
    }
    Ok(())
}

trait PathEqIgnoreAscii {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool;
}

impl PathEqIgnoreAscii for Path {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(other.to_string_lossy().trim_end_matches(['\\', '/']))
    }
}

// ---- Remote Oracle SSH helpers ----

pub fn validate_remote_path(target: &str, allow_empty: bool) -> Result<String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        if allow_empty {
            return Ok(String::new());
        }
        bail!("Enter a remote file or folder path.");
    }
    if trimmed.contains('\0') || trimmed.contains('\r') || trimmed.contains('\n') {
        bail!("Invalid remote path.");
    }
    if trimmed == "~" || trimmed.starts_with("~/") {
        let rest = trimmed.strip_prefix("~/").unwrap_or("");
        if rest.split('/').any(|s| s == "..") {
            bail!("Invalid remote path.");
        }
        return Ok(if rest.is_empty() || rest == "." {
            "~".to_string()
        } else {
            format!("~/{}", rest.trim_end_matches('/'))
        });
    }
    if !trimmed.starts_with('/') {
        bail!("Remote path must be absolute (start with / or ~).");
    }
    let mut parts = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop();
        } else {
            parts.push(seg);
        }
    }
    Ok(if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    })
}

fn expand_remote_var(var: &str, raw_path: &str, fallback: &str) -> String {
    let assign = if raw_path.is_empty() {
        fallback.to_string()
    } else {
        sh_quote(raw_path)
    };
    format!(
        "{var}={assign}\ncase \"${var}\" in \"~\") {var}=\"$HOME\" ;; \"~/\"*) {var}=\"$HOME/${{{var}#~/}}\" ;; esac"
    )
}

fn list_remote_dir(
    server: &ServerConfig,
    bot: &BotProfile,
    target_path: &str,
) -> Result<FileListing> {
    let clean = validate_remote_path(target_path, true)?;
    let script = format!(
        "set -e\nDIR={}\n{}\n\
[ -e \"$RAW\" ] || {{ echo \"@@EXP_ERR Path does not exist: $RAW\"; exit 1; }}\n\
[ -d \"$RAW\" ] || {{ echo \"@@EXP_ERR Not a directory: $RAW\"; exit 1; }}\n\
RESOLVED=$(cd \"$RAW\" 2>/dev/null && pwd -P) || {{ echo \"@@EXP_ERR Cannot open directory: $RAW\"; exit 1; }}\n\
echo \"@@EXP_HOME $HOME\"\necho \"@@EXP_PATH $RESOLVED\"\necho \"@@EXP_B64\"\n\
find \"$RESOLVED\" -maxdepth 1 -mindepth 1 -printf '%y\\t%Y\\t%s\\t%Ts\\t%m\\t%f\\t%l\\0' 2>/dev/null | base64 | tr -d '\\n'\n\
echo \"\"\necho \"@@EXP_END\"\n",
        sh_quote(&bot.dir),
        expand_remote_var("RAW", &clean, "\"${DIR:-$HOME}\"")
    );
    let out = run_explorer_ssh(server, &script, &server.mask_values())?;
    let path = extract_tag(&out, "EXP_PATH").unwrap_or_else(|| bot.dir.clone());
    let home = extract_tag(&out, "EXP_HOME").unwrap_or_else(|| "~".to_string());
    let entries = parse_remote_list_records(&extract_b64(&out)?)?;
    Ok(FileListing {
        path,
        home,
        entries,
    })
}

fn read_remote_file(server: &ServerConfig, file_path: &str) -> Result<FileContent> {
    let clean = validate_remote_path(file_path, false)?;
    let script = format!(
        "set -e\n{}\n[ -e \"$RAW\" ] || {{ echo \"@@EXP_ERR File not found: $RAW\"; exit 1; }}\n\
[ ! -d \"$RAW\" ] || {{ echo \"@@EXP_ERR Cannot open a folder in the file editor.\"; exit 1; }}\n\
[ -f \"$RAW\" ] || {{ echo \"@@EXP_ERR Not a regular file: $RAW\"; exit 1; }}\n\
SIZE=$(wc -c < \"$RAW\")\n\
[ \"$SIZE\" -le {MAX_EDITOR_READ_BYTES} ] || {{ echo \"@@EXP_ERR File is too large for editor ($SIZE bytes; max 512 KB). Use Download instead.\"; exit 1; }}\n\
echo \"@@EXP_PATH $RAW\"\necho \"@@EXP_B64\"\nbase64 < \"$RAW\" | tr -d '\\n'\necho \"\"\necho \"@@EXP_END\"\n",
        expand_remote_var("RAW", &clean, "")
    );
    let out = run_explorer_ssh(server, &script, &[])?;
    let resolved = extract_tag(&out, "EXP_PATH").unwrap_or(clean);
    let bytes = B64
        .decode(extract_b64(&out)?)
        .context("Base64 decode failed")?;
    let binary = bytes.contains(&0);
    let content = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&bytes).to_string()
    };
    let name = resolved.rsplit('/').next().unwrap_or("file").to_string();
    Ok(FileContent {
        path: resolved,
        name,
        size: bytes.len(),
        binary,
        content,
    })
}

fn write_remote_file(
    server: &ServerConfig,
    file_path: &str,
    content: &str,
) -> Result<(String, usize)> {
    let clean = validate_remote_path(file_path, false)?;
    if clean == "/" || clean == "~" {
        bail!("Invalid target file path.");
    }
    let tmp_id = uuid::Uuid::new_v4();
    let local_tmp = std::env::temp_dir().join(format!("botpanel-ed-{tmp_id}.tmp"));
    let remote_tmp = format!("/tmp/botpanel-edit-{tmp_id}.tmp");
    fs::write(&local_tmp, content.as_bytes())?;
    let scp_res = run_scp_file(server, &local_tmp, &remote_tmp);
    let _ = fs::remove_file(&local_tmp);
    scp_res?;

    let script = format!(
        "set -e\n{}\nTMP={}\ncleanup() {{ rm -f -- \"$TMP\"; }}\ntrap cleanup EXIT\n\
[ ! -d \"$TARGET\" ] || {{ echo \"@@EXP_ERR Cannot overwrite a directory with a file.\"; exit 1; }}\n\
mkdir -p -- \"$(dirname \"$TARGET\")\"\n\
if [ -e \"$TARGET\" ]; then\n  cat -- \"$TMP\" > \"$TARGET\"\nelse\n  mv -f -- \"$TMP\" \"$TARGET\"\n  case \"$(basename -- \"$TARGET\")\" in .env) chmod 600 -- \"$TARGET\" ;; esac\nfi\n\
echo \"@@EXP_PATH $TARGET\"\necho \"@@EXP_SIZE $(wc -c < \"$TARGET\")\"\n",
        expand_remote_var("TARGET", &clean, ""),
        sh_quote(&remote_tmp)
    );
    let out = run_explorer_ssh(server, &script, &server.mask_values())?;
    let final_path = extract_tag(&out, "EXP_PATH").unwrap_or(clean);
    let size = extract_tag(&out, "EXP_SIZE")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(content.len());
    Ok((final_path, size))
}

fn run_explorer_ssh(server: &ServerConfig, script: &str, masks: &[String]) -> Result<String> {
    let (code, out) = run_ssh_capture(server, script, Duration::from_secs(45), masks)?;
    if let Some(err) = extract_tag(&out, "EXP_ERR") {
        bail!("{err}");
    }
    if code != 0 {
        let tail = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" ");
        bail!(
            "{}",
            if tail.is_empty() {
                format!("SSH file operation failed (exit {code})")
            } else {
                tail
            }
        );
    }
    Ok(out)
}

pub fn parse_remote_list_records(b64: &str) -> Result<Vec<FileEntry>> {
    if b64.is_empty() {
        return Ok(Vec::new());
    }
    let raw_bytes = B64
        .decode(b64)
        .context("Failed to decode remote file listing")?;
    let raw = String::from_utf8_lossy(&raw_bytes);
    let mut entries = Vec::new();
    for rec in raw.split('\0') {
        if rec.is_empty() {
            continue;
        }
        let cols: Vec<&str> = rec.split('\t').collect();
        if cols.len() < 6 {
            continue;
        }
        let name = cols[5];
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let is_symlink = cols[0] == "l";
        let resolved = if is_symlink { cols[1] } else { cols[0] };
        let kind = match resolved {
            "d" => EntryKind::Dir,
            "f" => EntryKind::File,
            _ if is_symlink => EntryKind::BrokenLink,
            _ => EntryKind::Other,
        };
        entries.push(FileEntry {
            name: name.to_string(),
            kind,
            is_symlink,
            size: cols[2].parse().unwrap_or(0),
            mtime_secs: cols[3].parse().unwrap_or(0),
            mode: cols[4].to_string(),
            link_target: cols.get(6).copied().unwrap_or("").to_string(),
        });
    }
    Ok(entries)
}

fn extract_tag(out: &str, name: &str) -> Option<String> {
    let prefix = format!("@@{name} ");
    out.lines().find_map(|l| {
        l.trim_start()
            .strip_prefix(&prefix)
            .map(|v| v.trim().to_string())
    })
}

fn extract_b64(out: &str) -> Result<String> {
    let mut in_block = false;
    let mut buf = String::new();
    for line in out.lines() {
        let t = line.trim();
        if t == "@@EXP_B64" {
            in_block = true;
            continue;
        }
        if t == "@@EXP_END" {
            return Ok(buf);
        }
        if in_block {
            buf.push_str(t);
        }
    }
    bail!("Unexpected response from remote file command.")
}

// ---- Cross-target path helpers ----

pub fn join_path(target: BotTarget, base: &str, name: &str) -> String {
    match target {
        BotTarget::LocalWindows => Path::new(base).join(name).to_string_lossy().to_string(),
        BotTarget::RemoteOracle => {
            let b = base.trim_end_matches('/');
            let c = name.trim_start_matches('/');
            if b.is_empty() || b == "/" {
                format!("/{c}")
            } else {
                format!("{b}/{c}")
            }
        }
    }
}

pub fn parent_path(target: BotTarget, current: &str) -> String {
    match target {
        BotTarget::LocalWindows => Path::new(current)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| current.to_string()),
        BotTarget::RemoteOracle => {
            let trimmed = current.trim_end_matches('/');
            match trimmed.rfind('/') {
                Some(0) | None => "/".to_string(),
                Some(idx) => trimmed[..idx].to_string(),
            }
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut scaled = bytes as f64 / 1024.0;
    let mut idx = 0;
    while scaled >= 1024.0 && idx < units.len() - 1 {
        scaled /= 1024.0;
        idx += 1;
    }
    if scaled >= 10.0 {
        format!("{} {}", scaled.round() as u64, units[idx])
    } else {
        format!("{scaled:.1} {}", units[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BotStore, LocalRuntime};
    use tempfile::tempdir;

    #[test]
    fn local_explorer_crud_and_binary_detection() {
        let dir = tempdir().unwrap();
        let mut store = BotStore::default();
        store
            .add_local(
                "Explorer Bot",
                &dir.path().to_string_lossy(),
                "",
                LocalRuntime::Auto,
                "",
                "",
                "",
                "",
            )
            .unwrap();
        let bot = &store.bots[0];
        let srv = &store.server;

        let sub = join_path(BotTarget::LocalWindows, &bot.local_dir, "src");
        create_dir(srv, bot, &sub).unwrap();

        let txt = join_path(BotTarget::LocalWindows, &sub, "index.ts");
        write_file(srv, bot, &txt, "console.log('ok');").unwrap();
        let read = read_file(srv, bot, &txt).unwrap();
        assert!(!read.binary);
        assert_eq!(read.content, "console.log('ok');");

        let bin = join_path(BotTarget::LocalWindows, &sub, "data.bin");
        fs::write(&bin, [0u8, 1, 2, 3]).unwrap();
        let read_bin = read_file(srv, bot, &bin).unwrap();
        assert!(read_bin.binary);

        let renamed = join_path(BotTarget::LocalWindows, &sub, "main.ts");
        rename_path(srv, bot, &txt, &renamed).unwrap();
        let listing = list_dir(srv, bot, &sub).unwrap();
        assert!(listing.entries.iter().any(|e| e.name == "main.ts"));

        delete_path(srv, bot, &renamed).unwrap();
        let listing2 = list_dir(srv, bot, &sub).unwrap();
        assert!(!listing2.entries.iter().any(|e| e.name == "main.ts"));
    }

    #[test]
    fn parses_remote_find_records_and_validates_paths() {
        assert_eq!(
            validate_remote_path("/home/opc/bots/a/", false).unwrap(),
            "/home/opc/bots/a"
        );
        assert!(validate_remote_path("relative/path", false).is_err());

        let sample = "d\td\t4096\t1700000000\t755\tsrc\t\0f\tf\t128\t1700000001\t600\t.env\t\0";
        let entries = parse_remote_list_records(&B64.encode(sample.as_bytes())).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, EntryKind::Dir);
        assert_eq!(entries[1].name, ".env");
        assert_eq!(entries[1].mode, "600");
    }
}
