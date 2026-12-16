use crate::config::HygieneConfig;
use crate::discover::{rel_display, strip_verbatim_prefix};
use crate::model::{FindingSeverity, HygieneFinding};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_SCAN_FILE_BYTES: u64 = 512 * 1024;
const IGNORE_MARKER: &str = "tesla:ignore";
const LEGACY_IGNORE_MARKER: &str = "vibetest:ignore";

fn has_ignore_marker(line: &str) -> bool {
    line.contains(IGNORE_MARKER) || line.contains(LEGACY_IGNORE_MARKER)
}

const SAFE_PLACEHOLDER_USERS: &[&str] = &[
    "your_user",
    "your-user",
    "youruser",
    "user",
    "username",
    "testuser",
    "example",
    "alice",
    "bob",
    "runner",
    "admin",
    "default",
    "public",
    "name",
    "<user>",
    "<username>",
    "<name>",
    "%username%",
    "%userprofile%",
    "you",
    "myuser",
    "dev",
    "ci",
];

const IGNORED_WALK_DIRS: &[&str] = &[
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

const BINARY_EXTENSIONS: &[&str] = &[
    "exe", "dll", "pdb", "rlib", "lib", "so", "dylib", "png", "jpg", "jpeg", "gif", "ico", "webp",
    "woff", "woff2", "ttf", "otf", "pdf", "zip", "tar", "gz", "tgz", "7z", "db", "sqlite",
    "sqlite3", "bin", "wasm", "mp3", "mp4", "wav",
];

/// Runs fast static hygiene & safety checks across `root` without modifying any files.
pub fn run_hygiene(root: &Path, cfg: &HygieneConfig) -> Vec<HygieneFinding> {
    if !cfg.enabled {
        return Vec::new();
    }

    let abs_root =
        strip_verbatim_prefix(fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()));
    let mut findings = Vec::new();

    // 1. Root docs presence (warn-only unless --strict)
    if cfg.check_docs_presence {
        if !abs_root.join("README.md").is_file() {
            findings.push(HygieneFinding {
                rule: "hygiene/docs-presence".to_string(),
                severity: FindingSeverity::Warn,
                path: "README.md".to_string(),
                line: None,
                message: "Root README.md is missing.".to_string(),
            });
        }
        let has_agent_doc = abs_root.join("AGENTS.md").is_file()
            || abs_root.join("AGENT.md").is_file()
            || abs_root.join("rules").join("AGENTS.md").is_file();
        if !has_agent_doc {
            findings.push(HygieneFinding {
                rule: "hygiene/docs-presence".to_string(),
                severity: FindingSeverity::Warn,
                path: "AGENTS.md".to_string(),
                line: None,
                message: "Root AGENTS.md is missing.".to_string(),
            });
        }
    }

    // 2. Collect files (tracked vs untracked non-ignored via git when available)
    let git_inventory = list_git_files(&abs_root);
    let tracked_set: Option<HashSet<String>> = git_inventory
        .as_ref()
        .map(|inv| inv.tracked.iter().cloned().collect());
    let scan_files: Vec<(String, PathBuf)> = match git_inventory {
        Some(inv) => inv
            .all
            .into_iter()
            .map(|rel| {
                let abs = abs_root.join(&rel);
                (rel, abs)
            })
            .collect(),
        None => walk_fallback_files(&abs_root)
            .into_iter()
            .map(|abs| (rel_display(&abs_root, &abs), abs))
            .collect(),
    };

    let allowed_users: HashSet<String> = SAFE_PLACEHOLDER_USERS
        .iter()
        .map(|s| (*s).to_string())
        .chain(
            cfg.allowed_user_names
                .iter()
                .map(|s| s.to_ascii_lowercase()),
        )
        .collect();

    for (rel, abs) in &scan_files {
        if is_ignored_rel(rel, &cfg.ignore_paths) {
            continue;
        }
        if !abs.is_file() {
            continue;
        }

        let is_tracked = tracked_set
            .as_ref()
            .map(|s| s.contains(rel))
            .unwrap_or(true);

        // 3. Tracked secret files check
        if is_tracked && is_forbidden_tracked_secret_file(rel) {
            findings.push(HygieneFinding {
                rule: "hygiene/secret-file".to_string(),
                severity: FindingSeverity::Error,
                path: rel.clone(),
                line: None,
                message: "Sensitive local secret/policy file should not be tracked in Git."
                    .to_string(),
            });
        }

        // 4. Antigravity global rules/AGENTS.md byte cap check
        let rel_lc = rel.to_ascii_lowercase();
        if (rel_lc == "rules/agents.md" || rel_lc.ends_with("/rules/agents.md"))
            && let Ok(meta) = fs::metadata(abs)
        {
            let bytes = meta.len() as usize;
            if bytes >= cfg.max_agents_md_bytes {
                findings.push(HygieneFinding {
                    rule: "hygiene/agents-md-cap".to_string(),
                    severity: FindingSeverity::Error,
                    path: rel.clone(),
                    line: None,
                    message: format!(
                        "Global AGENTS.md is {bytes} bytes (exceeds {} byte cap).",
                        cfg.max_agents_md_bytes
                    ),
                });
            } else if bytes >= cfg.warn_agents_md_bytes {
                findings.push(HygieneFinding {
                    rule: "hygiene/agents-md-cap".to_string(),
                    severity: FindingSeverity::Warn,
                    path: rel.clone(),
                    line: None,
                    message: format!(
                        "Global AGENTS.md is {bytes} bytes (approaching {} byte cap).",
                        cfg.max_agents_md_bytes
                    ),
                });
            }
        }

        // 5. Text content scan (secrets, hardcoded personal Windows paths, markdown links)
        if should_skip_text_scan(abs) {
            continue;
        }
        let Ok(bytes) = fs::read(abs) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };

        if is_tracked {
            scan_text_for_secrets_and_pii(rel, text, &allowed_users, &mut findings);
        }

        if cfg.check_links && is_key_markdown_doc(rel) {
            check_markdown_links(&abs_root, rel, abs, text, &mut findings);
        }
    }

    // 6. Optional library.json manifest check (when scanning an Antigravity Library root)
    let lib_manifest = abs_root.join("library.json");
    if lib_manifest.is_file() {
        check_library_manifest(&lib_manifest, &mut findings);
    }

    findings.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule.cmp(&b.rule))
    });
    findings
}

struct GitInventory {
    tracked: Vec<String>,
    all: Vec<String>,
}

fn list_git_files(root: &Path) -> Option<GitInventory> {
    let tracked = run_git_lines(root, &["ls-files"])?;
    let all = run_git_lines(root, &["ls-files", "-co", "--exclude-standard"])?;
    Some(GitInventory { tracked, all })
}

fn run_git_lines(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    Some(
        raw.lines()
            .map(|l| l.trim().replace('\\', "/"))
            .filter(|l| !l.is_empty())
            .collect(),
    )
}

fn walk_fallback_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !IGNORED_WALK_DIRS.contains(&name.as_str()) {
                    stack.push(p);
                }
            } else if meta.is_file() {
                out.push(p);
            }
        }
    }
    out
}

fn is_ignored_rel(rel: &str, patterns: &[String]) -> bool {
    let rel_lc = rel.replace('\\', "/").to_ascii_lowercase();
    for raw in patterns {
        let pat = raw.trim().replace('\\', "/").to_ascii_lowercase();
        if pat.is_empty() {
            continue;
        }
        if rel_lc == pat
            || rel_lc.starts_with(&format!("{}/", pat.trim_end_matches('/')))
            || rel_lc.contains(&pat)
        {
            return true;
        }
    }
    false
}

fn is_forbidden_tracked_secret_file(rel: &str) -> bool {
    let norm = rel.replace('\\', "/").to_ascii_lowercase();
    let fname = norm.rsplit('/').next().unwrap_or(&norm);
    if fname == ".env"
        || (fname.starts_with(".env.")
            && !fname.contains("example")
            && !fname.contains("sample")
            && !fname.contains("template"))
    {
        return true;
    }
    if fname == "access-policy.toml" || fname == "bot-panel-config.json" {
        return true;
    }
    if (fname.ends_with(".pem") || fname.ends_with(".key"))
        && !fname.contains("example")
        && !fname.contains("sample")
    {
        return true;
    }
    false
}

fn should_skip_text_scan(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return true;
    };
    if meta.len() > MAX_SCAN_FILE_BYTES {
        return true;
    }
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if BINARY_EXTENSIONS.contains(&lower.as_str()) {
            return true;
        }
    }
    false
}

fn scan_text_for_secrets_and_pii(
    rel: &str,
    text: &str,
    allowed_users: &HashSet<String>,
    findings: &mut Vec<HygieneFinding>,
) {
    let pem_marker = concat!("-----BEGIN ", "PRIVATE KEY-----");
    let rsa_marker = concat!("-----BEGIN ", "RSA PRIVATE KEY-----");
    let ec_marker = concat!("-----BEGIN ", "EC PRIVATE KEY-----");
    let ssh_marker = concat!("-----BEGIN ", "OPENSSH PRIVATE KEY-----");

    for (idx, line) in text.lines().enumerate() {
        let line_no = idx + 1;
        if has_ignore_marker(line) {
            continue;
        }

        // Private keys
        if line.contains(pem_marker)
            || line.contains(rsa_marker)
            || line.contains(ec_marker)
            || line.contains(ssh_marker)
        {
            findings.push(HygieneFinding {
                rule: "hygiene/secret-value".to_string(),
                severity: FindingSeverity::Error,
                path: rel.to_string(),
                line: Some(line_no),
                message: "Private key material detected in tracked file.".to_string(),
            });
        }

        // AWS access key ID: AKIA + 16 uppercase alphanumerics
        if contains_aws_key(line) {
            findings.push(HygieneFinding {
                rule: "hygiene/secret-value".to_string(),
                severity: FindingSeverity::Error,
                path: rel.to_string(),
                line: Some(line_no),
                message: "Possible AWS access key ID detected in tracked file.".to_string(),
            });
        }

        // GitHub personal access tokens
        if contains_github_token(line) {
            findings.push(HygieneFinding {
                rule: "hygiene/secret-value".to_string(),
                severity: FindingSeverity::Error,
                path: rel.to_string(),
                line: Some(line_no),
                message: "Possible GitHub personal access token detected in tracked file."
                    .to_string(),
            });
        }

        // Hardcoded Windows C:\Users\<name>\ personal paths
        if let Some(user_seg) = find_hardcoded_windows_user(line, allowed_users) {
            findings.push(HygieneFinding {
                rule: "hygiene/personal-path".to_string(),
                severity: FindingSeverity::Error,
                path: rel.to_string(),
                line: Some(line_no),
                message: format!(
                    "Hardcoded Windows user path (`Users\\{user_seg}`) found; use `%USERPROFILE%`, `~`, or a placeholder."
                ),
            });
        }
    }
}

fn contains_aws_key(line: &str) -> bool {
    let prefix = concat!("AK", "IA");
    let bytes = line.as_bytes();
    let mut start = 0;
    while let Some(pos) = line[start..].find(prefix) {
        let abs = start + pos;
        let end = abs + 20;
        if end <= bytes.len()
            && bytes[abs + 4..end]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            let prev_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
            let next_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                return true;
            }
        }
        start = abs + 4;
    }
    false
}

fn contains_github_token(line: &str) -> bool {
    for (prefix, min_tail) in [
        (concat!("ghp", "_"), 36usize),
        (concat!("github_pat", "_"), 22),
    ] {
        let mut start = 0;
        while let Some(pos) = line[start..].find(prefix) {
            let abs = start + pos;
            let tail_start = abs + prefix.len();
            let tail_len = line[tail_start..]
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if tail_len >= min_tail {
                return true;
            }
            start = tail_start;
        }
    }
    false
}

fn find_hardcoded_windows_user(line: &str, allowed_users: &HashSet<String>) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    for needle in [r"c:\users\", "c:/users/"] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(needle) {
            let user_start = start + pos + needle.len();
            let rest = &line[user_start..];
            let seg: String = rest
                .chars()
                .take_while(|c| {
                    !matches!(
                        c,
                        '\\' | '/' | '"' | '\'' | '`' | ' ' | '\t' | ')' | ']' | ',' | ';'
                    )
                })
                .collect();
            let seg_clean = seg.trim();
            let seg_lc = seg_clean.to_ascii_lowercase();
            if !seg_clean.is_empty()
                && !seg_clean.starts_with('%')
                && !seg_clean.starts_with('<')
                && !seg_clean.starts_with('$')
                && !seg_clean.starts_with('{')
                && !allowed_users.contains(&seg_lc)
            {
                return Some(seg_clean.to_string());
            }
            start = user_start;
        }
    }
    None
}

fn is_key_markdown_doc(rel: &str) -> bool {
    let fname = rel
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(rel)
        .to_ascii_lowercase();
    matches!(fname.as_str(), "readme.md" | "agents.md" | "agent.md")
}

fn check_markdown_links(
    abs_root: &Path,
    rel: &str,
    abs_doc: &Path,
    text: &str,
    findings: &mut Vec<HygieneFinding>,
) {
    let Some(doc_dir) = abs_doc.parent() else {
        return;
    };
    let mut in_fence = false;
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || has_ignore_marker(line) {
            continue;
        }
        for target in extract_markdown_link_targets(line) {
            if target.is_empty()
                || target.starts_with('#')
                || target.starts_with("http://")
                || target.starts_with("https://")
                || target.starts_with("mailto:")
                || target.starts_with("file://")
                || target.starts_with("conversation://")
                || target.contains('<')
                || target.contains('>')
                || target.contains('*')
                || target.contains("%USERPROFILE%")
            {
                continue;
            }
            let clean = target
                .split('#')
                .next()
                .unwrap_or(&target)
                .split('?')
                .next()
                .unwrap_or(&target)
                .trim();
            if clean.is_empty() {
                continue;
            }
            let resolved = if let Some(from_root) = clean.strip_prefix('/') {
                abs_root.join(from_root)
            } else {
                doc_dir.join(clean)
            };
            if !resolved.exists() {
                findings.push(HygieneFinding {
                    rule: "hygiene/markdown-links".to_string(),
                    severity: FindingSeverity::Error,
                    path: rel.to_string(),
                    line: Some(idx + 1),
                    message: format!("Broken local markdown link target `{clean}`."),
                });
            }
        }
    }
}

fn extract_markdown_link_targets(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut in_code = false;
    while i < chars.len() {
        if chars[i] == '`' {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if !in_code && chars[i] == ']' && i + 1 < chars.len() && chars[i + 1] == '(' {
            // Skip image references or capture target up to matching ')'
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < chars.len() && depth > 0 {
                match chars[j] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    j += 1;
                }
            }
            if depth == 0 {
                let raw: String = chars[i + 2..j].iter().collect();
                let target = raw
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches('<')
                    .trim_matches('>')
                    .to_string();
                if !target.is_empty() {
                    out.push(target);
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn check_library_manifest(manifest_path: &Path, findings: &mut Vec<HygieneFinding>) {
    let Ok(raw) = fs::read_to_string(manifest_path) else {
        findings.push(HygieneFinding {
            rule: "hygiene/library-manifest".to_string(),
            severity: FindingSeverity::Error,
            path: "library.json".to_string(),
            line: None,
            message: "Unable to read library.json.".to_string(),
        });
        return;
    };
    let val: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            findings.push(HygieneFinding {
                rule: "hygiene/library-manifest".to_string(),
                severity: FindingSeverity::Error,
                path: "library.json".to_string(),
                line: None,
                message: format!("Invalid JSON in library.json: {e}"),
            });
            return;
        }
    };

    if val
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        == 0
    {
        findings.push(HygieneFinding {
            rule: "hygiene/library-manifest".to_string(),
            severity: FindingSeverity::Error,
            path: "library.json".to_string(),
            line: None,
            message: "library.json schema_version must be >= 1.".to_string(),
        });
    }

    if let Some(entries) = val.get("entries").and_then(|v| v.as_array()) {
        for entry in entries {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let rel = entry
                .get("relative_path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if id.to_ascii_lowercase().contains("vibecode-qol")
                || rel.to_ascii_lowercase().contains("vibecode-qol")
            {
                findings.push(HygieneFinding {
                    rule: "hygiene/library-manifest".to_string(),
                    severity: FindingSeverity::Error,
                    path: "library.json".to_string(),
                    line: None,
                    message: format!("Rule 16 violation: `{id}` must not register Vibecode-QOL."),
                });
            }
            let p = Path::new(rel);
            let safe_rel = !rel.trim().is_empty()
                && !p.is_absolute()
                && p.components()
                    .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
            if !safe_rel {
                findings.push(HygieneFinding {
                    rule: "hygiene/library-manifest".to_string(),
                    severity: FindingSeverity::Error,
                    path: "library.json".to_string(),
                    line: None,
                    message: format!("Entry `{id}` has unsafe relative_path `{rel}`."),
                });
            }
        }
    }
}
