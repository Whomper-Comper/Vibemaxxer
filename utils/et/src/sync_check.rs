use crate::env_check::strip_verbatim;
use crate::model::SyncStatusReport;
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const AGENTS_MD_MAX_BYTES: u64 = 24_000;
pub const AGENTS_MD_WARN_BYTES: u64 = 19_000;

pub fn default_gemini_root() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".gemini"))
}

pub fn default_agent_instructions_source() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        let direct = cwd.join("Agent-Instructions");
        if direct.join("rules").join("AGENTS.md").is_file() {
            return Some(direct);
        }
        if cwd.join("rules").join("AGENTS.md").is_file() {
            return Some(cwd);
        }
    }
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| {
            PathBuf::from(h)
                .join("Downloads")
                .join("Vibecode-QOL")
                .join("Agent-Instructions")
        })
        .filter(|p| p.join("rules").join("AGENTS.md").is_file())
}

pub fn check_sync_status(source: &Path, target: &Path) -> Result<SyncStatusReport> {
    let abs_source = strip_verbatim(
        fs::canonicalize(source)
            .with_context(|| format!("Missing Agent-Instructions source: {}", source.display()))?,
    );
    let abs_target = if target.exists() {
        strip_verbatim(fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf()))
    } else {
        target.to_path_buf()
    };

    let source_rules = abs_source.join("rules").join("AGENTS.md");
    if !source_rules.is_file() {
        bail!("Expected rules/AGENTS.md inside {}", abs_source.display());
    }
    let agents_md_bytes = fs::metadata(&source_rules)?.len();

    let mut pairs: Vec<(String, PathBuf, PathBuf)> = Vec::new();
    let config_root = abs_target.join("config");

    // 1. Global AGENTS.md
    pairs.push((
        "AGENTS.md".to_string(),
        source_rules,
        abs_target.join("AGENTS.md"),
    ));

    // 2. Hooks & global scripts
    pairs.push((
        "config/hooks.json".to_string(),
        abs_source.join("hooks").join("hooks.json"),
        config_root.join("hooks.json"),
    ));
    pairs.push((
        "config/hooks/safety-guard.mjs".to_string(),
        abs_source.join("hooks").join("safety-guard.mjs"),
        config_root.join("hooks").join("safety-guard.mjs"),
    ));
    pairs.push((
        "config/hooks/long-work-ping.mjs".to_string(),
        abs_source.join("hooks").join("long-work-ping.mjs"),
        config_root.join("hooks").join("long-work-ping.mjs"),
    ));
    let finish_push = abs_source.join("scripts").join("finish-push.mjs");
    if finish_push.is_file() {
        pairs.push((
            "config/scripts/finish-push.mjs".to_string(),
            finish_push,
            config_root.join("scripts").join("finish-push.mjs"),
        ));
    }

    // 3. Skills (recursive per managed skill folder)
    let mut extra_in_managed = Vec::new();
    let source_skills = abs_source.join("skills");
    if source_skills.is_dir() {
        let mut skill_dirs: Vec<PathBuf> = fs::read_dir(&source_skills)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        skill_dirs.sort();
        for skill_dir in skill_dirs {
            let Some(skill_name) = skill_dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let dest_skill_dir = config_root.join("skills").join(skill_name);
            let src_files = collect_rel_files(&skill_dir);
            let src_set: BTreeSet<String> = src_files.iter().cloned().collect();
            for rel in &src_files {
                pairs.push((
                    format!("config/skills/{skill_name}/{rel}"),
                    skill_dir.join(rel),
                    dest_skill_dir.join(rel),
                ));
            }
            if dest_skill_dir.is_dir() {
                for dest_rel in collect_rel_files(&dest_skill_dir) {
                    if !src_set.contains(&dest_rel) {
                        extra_in_managed.push(format!("config/skills/{skill_name}/{dest_rel}"));
                    }
                }
            }
        }
    }

    // 4. Actions (per managed entry, matching sync.mjs)
    let monorepo_actions = abs_source
        .parent()
        .map(|p| p.join("actions"))
        .filter(|p| p.is_dir());
    let source_actions = monorepo_actions.unwrap_or_else(|| abs_source.join("actions"));
    if source_actions.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&source_actions)?
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        for entry in entries {
            let Some(name) = entry.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
                continue;
            };
            if entry.is_file() {
                let dst = config_root.join("actions").join(&name);
                pairs.push((format!("config/actions/{name}"), entry, dst));
            } else if entry.is_dir() {
                for rel in collect_rel_files(&entry) {
                    pairs.push((
                        format!("config/actions/{name}/{rel}"),
                        entry.join(&rel),
                        config_root.join("actions").join(&name).join(&rel),
                    ));
                }
            }
        }
    }

    let mut modified = Vec::new();
    let mut missing_in_target = Vec::new();
    let checked_files = pairs.len();

    for (label, src, dst) in pairs {
        if !dst.is_file() {
            missing_in_target.push(label);
            continue;
        }
        let src_hash = hash_file(&src)?;
        let dst_hash = hash_file(&dst)?;
        if src_hash != dst_hash {
            modified.push(label);
        }
    }

    let in_sync = modified.is_empty() && missing_in_target.is_empty() && extra_in_managed.is_empty();

    Ok(SyncStatusReport {
        source: abs_source.to_string_lossy().replace('\\', "/"),
        target: abs_target.to_string_lossy().replace('\\', "/"),
        in_sync,
        agents_md_bytes,
        agents_md_warn: agents_md_bytes >= AGENTS_MD_WARN_BYTES,
        agents_md_over_cap: agents_md_bytes >= AGENTS_MD_MAX_BYTES,
        checked_files,
        modified,
        missing_in_target,
        extra_in_managed,
    })
}

fn hash_file(path: &Path) -> Result<blake3::Hash> {
    let bytes = fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(blake3::hash(&bytes))
}

fn collect_rel_files(root: &Path) -> Vec<String> {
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
                stack.push(p);
            } else if meta.is_file()
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}
