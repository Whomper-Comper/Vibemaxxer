use crate::model::{EnvAuditReport, EnvPairReport};
use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".backups",
    ".worktrees",
];

#[derive(Default)]
struct ParsedEnvKeys {
    /// Key -> true when value is empty/blank. Secret values are NEVER stored.
    keys: BTreeMap<String, bool>,
    duplicates: Vec<String>,
}

pub fn audit_env_files(root: &Path) -> Result<EnvAuditReport> {
    let abs_root = strip_verbatim(
        fs::canonicalize(root).with_context(|| format!("Failed to resolve {}", root.display()))?,
    );
    let mut dirs = Vec::new();
    collect_dirs(&abs_root, 0, 3, &mut dirs);

    let mut pairs = Vec::new();
    for dir in dirs {
        let env_path = dir.join(".env");
        let example_path = find_example_file(&dir);
        let has_env = env_path.is_file();
        if !has_env && example_path.is_none() {
            continue;
        }

        let env_keys = if has_env {
            parse_env_keys(&env_path)?
        } else {
            ParsedEnvKeys::default()
        };
        let example_keys = match &example_path {
            Some(p) => parse_env_keys(p)?,
            None => ParsedEnvKeys::default(),
        };

        let missing_in_env: Vec<String> = if has_env {
            example_keys
                .keys
                .keys()
                .filter(|k| !env_keys.keys.contains_key(*k))
                .cloned()
                .collect()
        } else {
            example_keys.keys.keys().cloned().collect()
        };

        let extra_in_env: Vec<String> = if example_path.is_some() && has_env {
            env_keys
                .keys
                .keys()
                .filter(|k| !example_keys.keys.contains_key(*k))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };

        let empty_keys: Vec<String> = env_keys
            .keys
            .iter()
            .filter_map(|(k, is_empty)| if *is_empty { Some(k.clone()) } else { None })
            .collect();

        let rel_dir = rel_display(&abs_root, &dir);
        let env_rel = has_env.then(|| rel_display(&abs_root, &env_path));
        let example_rel = example_path.as_ref().map(|p| rel_display(&abs_root, p));
        let gitignored = env_rel
            .as_deref()
            .and_then(|rel| check_git_ignored(&abs_root, rel));

        let ok = missing_in_env.is_empty()
            && env_keys.duplicates.is_empty()
            && gitignored != Some(false);

        pairs.push(EnvPairReport {
            dir: rel_dir,
            env_file: env_rel,
            example_file: example_rel,
            missing_in_env,
            extra_in_env,
            empty_keys,
            duplicate_keys: env_keys.duplicates,
            gitignored,
            ok,
        });
    }

    let overall_ok = pairs.iter().all(|p| p.ok);
    Ok(EnvAuditReport {
        root: abs_root.to_string_lossy().replace('\\', "/"),
        ok: overall_ok,
        pairs,
    })
}

fn find_example_file(dir: &Path) -> Option<PathBuf> {
    for name in [".env.example", ".env.template", ".env.sample"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn parse_env_keys(path: &Path) -> Result<ParsedEnvKeys> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let mut parsed = ParsedEnvKeys::default();
    let mut seen = BTreeSet::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body = trimmed
            .strip_prefix("export ")
            .unwrap_or(trimmed)
            .trim_start();
        let Some((k, v)) = body.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() {
            continue;
        }
        let val_trimmed = v.trim().trim_matches('"').trim_matches('\'').trim();
        let is_empty = val_trimmed.is_empty();
        if !seen.insert(key.to_string()) && !parsed.duplicates.iter().any(|d| d == key) {
            parsed.duplicates.push(key.to_string());
        }
        parsed.keys.insert(key.to_string(), is_empty);
    }
    Ok(parsed)
}

fn check_git_ignored(repo_root: &Path, rel: &str) -> Option<bool> {
    if !repo_root.join(".git").exists() {
        return None;
    }
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo_root)
        .args(["check-ignore", "-q", rel])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let status = cmd.status().ok()?;
    Some(status.success())
}

fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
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

fn collect_dirs(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    out.push(dir.to_path_buf());
    if depth >= max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    children.sort();
    for p in children {
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) || !meta.is_dir() {
            continue;
        }
        if let Some(name) = p.file_name().and_then(|n| n.to_str())
            && SKIP_DIRS.contains(&name.to_ascii_lowercase().as_str())
        {
            continue;
        }
        collect_dirs(&p, depth + 1, max_depth, out);
    }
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
