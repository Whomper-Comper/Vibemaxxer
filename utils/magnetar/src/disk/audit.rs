use crate::disk::model::{
    AuditOptions, AuditReport, CleanCategory, CleanScope, CleanupItem, PreservedBinary,
};
use crate::disk::safety::{
    format_bytes, has_tracked_under, is_protected_gemini_path, is_reparse_or_symlink,
    list_tracked_files, measure_path_bytes, norm_key, norm_slashes, query_drive_space,
    strip_verbatim,
};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_WALK_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    ".venv",
    "venv",
    ".backups",
    ".worktrees",
];

const UNTRACKED_CACHE_DIRS: &[&str] = &[
    ".next",
    ".nuxt",
    ".turbo",
    ".parcel-cache",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    "coverage",
];

const RUST_RELEASE_INTERMEDIATE_DIRS: &[&str] =
    &["deps", "build", "incremental", ".fingerprint", "examples"];

const RUST_RELEASE_INTERMEDIATE_EXTS: &[&str] = &["pdb", "rlib", "d", "lib", "exp", "rmeta"];

const GEMINI_MEDIA_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "webm", "mp4", "gif"];

pub fn run_audit(opts: &AuditOptions) -> Result<AuditReport> {
    let abs_repo = strip_verbatim(
        fs::canonicalize(&opts.repo_dir)
            .with_context(|| format!("Failed to resolve {}", opts.repo_dir.display()))?,
    );
    let drive_before = query_drive_space(&abs_repo);

    let mut items = Vec::new();
    let mut preserved_exes = Vec::new();
    let mut protected_notes = vec![
        "All target/release/*.exe and *.dll binaries are strictly preserved.".to_string(),
        "Active conversation, .md plans/walkthroughs, .jsonl transcripts, conversations/, config/, AGENTS.md, mcp/, and bin/ are strictly protected.".to_string(),
    ];

    if matches!(opts.scope, CleanScope::Repo | CleanScope::All) {
        scan_repo_builds_and_logs(&abs_repo, &mut items, &mut preserved_exes);
        if matches!(opts.scope, CleanScope::All)
            && let Some(lib_dir) = &opts.library_dir
            && lib_dir.is_dir()
        {
            scan_library_repos(lib_dir, &abs_repo, &mut items, &mut preserved_exes);
        }
    }

    if matches!(opts.scope, CleanScope::Caches | CleanScope::All) {
        scan_dev_caches(&mut items);
    }

    if matches!(opts.scope, CleanScope::Gemini | CleanScope::All)
        && let Some(gemini_root) = &opts.gemini_root
        && gemini_root.is_dir()
    {
        let active = opts
            .active_conv
            .clone()
            .or_else(|| std::env::var("ANTIGRAVITY_CONVERSATION_ID").ok());
        if let Some(ref cid) = active {
            protected_notes.push(format!("Active conversation excluded: {cid}"));
        }
        scan_gemini_bloat(gemini_root, active.as_deref(), &mut items);
    }

    items.retain(|i| i.bytes > 0);
    items.sort_by(|a, b| a.tier.cmp(&b.tier).then_with(|| b.bytes.cmp(&a.bytes)));
    preserved_exes.sort_by(|a, b| a.path.cmp(&b.path));

    let tier1_bytes: u64 = items.iter().filter(|i| i.tier == 1).map(|i| i.bytes).sum();
    let tier2_bytes: u64 = items.iter().filter(|i| i.tier == 2).map(|i| i.bytes).sum();

    Ok(AuditReport {
        scope: opts.scope,
        drive_before,
        tier1_bytes,
        tier1_human: format_bytes(tier1_bytes),
        tier2_bytes,
        tier2_human: format_bytes(tier2_bytes),
        items,
        preserved_exes,
        protected_notes,
    })
}

fn scan_library_repos(
    lib_dir: &Path,
    already_scanned: &Path,
    items: &mut Vec<CleanupItem>,
    preserved: &mut Vec<PreservedBinary>,
) {
    let Ok(groups) = fs::read_dir(lib_dir) else {
        return;
    };
    let already_key = norm_key(already_scanned);
    for g in groups.flatten() {
        let gp = g.path();
        let Ok(gm) = fs::symlink_metadata(&gp) else {
            continue;
        };
        if is_reparse_or_symlink(&gm) || !gm.is_dir() {
            continue;
        }
        let Ok(projects) = fs::read_dir(&gp) else {
            continue;
        };
        for p in projects.flatten() {
            let pp = p.path();
            let Ok(pm) = fs::symlink_metadata(&pp) else {
                continue;
            };
            if is_reparse_or_symlink(&pm) || !pm.is_dir() {
                continue;
            }
            if norm_key(&pp) == already_key {
                continue;
            }
            scan_repo_builds_and_logs(&pp, items, preserved);
        }
    }
}

fn scan_repo_builds_and_logs(
    repo_root: &Path,
    items: &mut Vec<CleanupItem>,
    preserved: &mut Vec<PreservedBinary>,
) {
    let tracked = list_tracked_files(repo_root);
    walk_repo(repo_root, repo_root, 0, &tracked, items, preserved);
}

fn walk_repo(
    repo_root: &Path,
    dir: &Path,
    depth: usize,
    tracked: &HashSet<String>,
    items: &mut Vec<CleanupItem>,
    preserved: &mut Vec<PreservedBinary>,
) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if is_reparse_or_symlink(&meta) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lc = name.to_ascii_lowercase();
        let rel = p
            .strip_prefix(repo_root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();

        if meta.is_dir() {
            if SKIP_WALK_DIRS.contains(&lc.as_str()) {
                continue;
            }
            if lc == "target"
                && (dir.join("Cargo.toml").is_file()
                    || p.join("debug").is_dir()
                    || p.join("release").is_dir()
                    || p.join("CACHEDIR.TAG").is_file())
            {
                inspect_rust_target(repo_root, &p, tracked, items, preserved);
                continue;
            }
            if UNTRACKED_CACHE_DIRS.contains(&lc.as_str()) {
                if !has_tracked_under(tracked, &rel) {
                    let bytes = measure_path_bytes(&p);
                    if bytes > 0 {
                        items.push(CleanupItem {
                            path: norm_slashes(&p),
                            category: CleanCategory::Builds,
                            tier: CleanCategory::Builds.tier(),
                            is_dir: true,
                            bytes,
                            human: format_bytes(bytes),
                            note: "regeneratable build/test cache".to_string(),
                        });
                    }
                }
                continue;
            }
            if lc == "dist" {
                if let Ok(dist_rd) = fs::read_dir(&p) {
                    for d_ent in dist_rd.flatten() {
                        let d_name = d_ent.file_name().to_string_lossy().to_ascii_lowercase();
                        if !d_name.starts_with("stage-") {
                            continue;
                        }
                        let dp = d_ent.path();
                        let Ok(dm) = fs::symlink_metadata(&dp) else {
                            continue;
                        };
                        let drel = dp
                            .strip_prefix(repo_root)
                            .map(|r| r.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_default();
                        if !is_reparse_or_symlink(&dm)
                            && dm.is_dir()
                            && !has_tracked_under(tracked, &drel)
                        {
                            let bytes = measure_path_bytes(&dp);
                            if bytes > 0 {
                                items.push(CleanupItem {
                                    path: norm_slashes(&dp),
                                    category: CleanCategory::Builds,
                                    tier: CleanCategory::Builds.tier(),
                                    is_dir: true,
                                    bytes,
                                    human: format_bytes(bytes),
                                    note: "staging dist directory".to_string(),
                                });
                            }
                        }
                    }
                }
                continue;
            }
            walk_repo(repo_root, &p, depth + 1, tracked, items, preserved);
        } else if meta.is_file() && depth <= 3 {
            let rel_key = if cfg!(windows) {
                rel.to_ascii_lowercase()
            } else {
                rel.clone()
            };
            if !tracked.contains(&rel_key) && is_log_filename(&lc) && meta.len() > 0 {
                items.push(CleanupItem {
                    path: norm_slashes(&p),
                    category: CleanCategory::Logs,
                    tier: CleanCategory::Logs.tier(),
                    is_dir: false,
                    bytes: meta.len(),
                    human: format_bytes(meta.len()),
                    note: "untracked log file".to_string(),
                });
            }
        }
    }
}

fn inspect_rust_target(
    repo_root: &Path,
    target_dir: &Path,
    tracked: &HashSet<String>,
    items: &mut Vec<CleanupItem>,
    preserved: &mut Vec<PreservedBinary>,
) {
    let debug_dir = target_dir.join("debug");
    if let Ok(dm) = fs::symlink_metadata(&debug_dir)
        && !is_reparse_or_symlink(&dm)
        && dm.is_dir()
    {
        let rel = debug_dir
            .strip_prefix(repo_root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if !has_tracked_under(tracked, &rel) {
            let bytes = measure_path_bytes(&debug_dir);
            if bytes > 0 {
                items.push(CleanupItem {
                    path: norm_slashes(&debug_dir),
                    category: CleanCategory::Builds,
                    tier: CleanCategory::Builds.tier(),
                    is_dir: true,
                    bytes,
                    human: format_bytes(bytes),
                    note: "Rust target/debug artifacts".to_string(),
                });
            }
        }
    }

    let release_dir = target_dir.join("release");
    if let Ok(rm) = fs::symlink_metadata(&release_dir)
        && !is_reparse_or_symlink(&rm)
        && rm.is_dir()
        && let Ok(rd) = fs::read_dir(&release_dir)
    {
        for ent in rd.flatten() {
            let p = ent.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_ascii_lowercase();
            let rel = p
                .strip_prefix(repo_root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();

            if meta.is_file() && (name.ends_with(".exe") || name.ends_with(".dll")) {
                preserved.push(PreservedBinary {
                    path: norm_slashes(&p),
                    bytes: meta.len(),
                    human: format_bytes(meta.len()),
                });
                continue;
            }
            if meta.is_dir() && RUST_RELEASE_INTERMEDIATE_DIRS.contains(&name.as_str()) {
                if !has_tracked_under(tracked, &rel) {
                    let bytes = measure_path_bytes(&p);
                    if bytes > 0 {
                        items.push(CleanupItem {
                            path: norm_slashes(&p),
                            category: CleanCategory::Builds,
                            tier: CleanCategory::Builds.tier(),
                            is_dir: true,
                            bytes,
                            human: format_bytes(bytes),
                            note: "Rust target/release intermediate dir (release .exes preserved)"
                                .to_string(),
                        });
                    }
                }
            } else if meta.is_file()
                && let Some(ext) = p.extension().and_then(|e| e.to_str())
                && RUST_RELEASE_INTERMEDIATE_EXTS.contains(&ext.to_ascii_lowercase().as_str())
                && meta.len() > 0
            {
                let rel_key = if cfg!(windows) {
                    rel.to_ascii_lowercase()
                } else {
                    rel
                };
                if !tracked.contains(&rel_key) {
                    items.push(CleanupItem {
                        path: norm_slashes(&p),
                        category: CleanCategory::Builds,
                        tier: CleanCategory::Builds.tier(),
                        is_dir: false,
                        bytes: meta.len(),
                        human: format_bytes(meta.len()),
                        note: "Rust target/release intermediate file".to_string(),
                    });
                }
            }
        }
    }
}

fn is_log_filename(lc: &str) -> bool {
    lc.ends_with(".log")
        || lc.contains(".log.")
        || lc.starts_with("npm-debug.log")
        || lc.starts_with("yarn-debug.log")
        || lc.starts_with("yarn-error.log")
        || lc.starts_with("pnpm-debug.log")
        || lc.starts_with("ant-debug.log")
}

fn scan_dev_caches(items: &mut Vec<CleanupItem>) {
    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming_app = std::env::var_os("APPDATA").map(PathBuf::from);
    let user_profile = std::env::var_os("USERPROFILE").map(PathBuf::from);

    let mut tier1_dirs: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(ref la) = local_app {
        tier1_dirs.push((la.join("pip").join("cache"), "pip wheel/HTTP cache"));
        tier1_dirs.push((la.join("uv").join("cache"), "uv package cache"));
        tier1_dirs.push((la.join("npm-cache"), "npm local cache"));
        tier1_dirs.push((la.join("CrashDumps"), "Windows crash dumps"));
    }
    if let Some(ref ra) = roaming_app {
        tier1_dirs.push((ra.join("npm-cache"), "npm roaming cache"));
    }
    for (dir, note) in tier1_dirs {
        if dir.is_dir() {
            let bytes = measure_path_bytes(&dir);
            if bytes > 0 {
                items.push(CleanupItem {
                    path: norm_slashes(&dir),
                    category: CleanCategory::Caches,
                    tier: CleanCategory::Caches.tier(),
                    is_dir: true,
                    bytes,
                    human: format_bytes(bytes),
                    note: note.to_string(),
                });
            }
        }
    }

    if let Some(ref up) = user_profile {
        let cargo_cache = up.join(".cargo").join("registry").join("cache");
        if cargo_cache.is_dir() {
            let bytes = measure_path_bytes(&cargo_cache);
            if bytes > 0 {
                items.push(CleanupItem {
                    path: norm_slashes(&cargo_cache),
                    category: CleanCategory::CargoCache,
                    tier: CleanCategory::CargoCache.tier(),
                    is_dir: true,
                    bytes,
                    human: format_bytes(bytes),
                    note: "Cargo crate tarballs (re-downloads on next fresh build)".to_string(),
                });
            }
        }
    }

    if let Some(ref la) = local_app {
        for (sub, note) in [
            (
                la.join("NVIDIA").join("DXCache"),
                "NVIDIA DX shader cache (rebuilds automatically)",
            ),
            (
                la.join("D3DSCache"),
                "Direct3D shader cache (rebuilds automatically)",
            ),
        ] {
            if sub.is_dir() {
                let bytes = measure_path_bytes(&sub);
                if bytes > 0 {
                    items.push(CleanupItem {
                        path: norm_slashes(&sub),
                        category: CleanCategory::ShaderCache,
                        tier: CleanCategory::ShaderCache.tier(),
                        is_dir: true,
                        bytes,
                        human: format_bytes(bytes),
                        note: note.to_string(),
                    });
                }
            }
        }
    }
}

fn scan_gemini_bloat(gemini_root: &Path, active_conv: Option<&str>, items: &mut Vec<CleanupItem>) {
    let antigravity = gemini_root.join("antigravity");

    let brain = antigravity.join("brain");
    if let Ok(rd) = fs::read_dir(&brain) {
        for ent in rd.flatten() {
            let conv_dir = ent.path();
            let Ok(cm) = fs::symlink_metadata(&conv_dir) else {
                continue;
            };
            if is_reparse_or_symlink(&cm) || !cm.is_dir() {
                continue;
            }
            if is_protected_gemini_path(&conv_dir, gemini_root, active_conv) {
                continue;
            }
            for (sub, cat, note) in [
                (
                    ".tempmediaStorage",
                    CleanCategory::GeminiMedia,
                    "past chat temp media storage",
                ),
                (
                    "scratch",
                    CleanCategory::GeminiScratch,
                    "past chat scratch folder",
                ),
            ] {
                let sp = conv_dir.join(sub);
                if sp.is_dir() && !is_protected_gemini_path(&sp, gemini_root, active_conv) {
                    let bytes = measure_path_bytes(&sp);
                    if bytes > 0 {
                        items.push(CleanupItem {
                            path: norm_slashes(&sp),
                            category: cat,
                            tier: cat.tier(),
                            is_dir: true,
                            bytes,
                            human: format_bytes(bytes),
                            note: note.to_string(),
                        });
                    }
                }
            }
            if let Ok(conv_rd) = fs::read_dir(&conv_dir) {
                for f_ent in conv_rd.flatten() {
                    let fp = f_ent.path();
                    let Ok(fm) = fs::symlink_metadata(&fp) else {
                        continue;
                    };
                    if is_reparse_or_symlink(&fm) || !fm.is_file() {
                        continue;
                    }
                    if is_protected_gemini_path(&fp, gemini_root, active_conv) {
                        continue;
                    }
                    if let Some(ext) = fp.extension().and_then(|e| e.to_str())
                        && GEMINI_MEDIA_EXTS.contains(&ext.to_ascii_lowercase().as_str())
                        && fm.len() > 0
                    {
                        items.push(CleanupItem {
                            path: norm_slashes(&fp),
                            category: CleanCategory::GeminiMedia,
                            tier: CleanCategory::GeminiMedia.tier(),
                            is_dir: false,
                            bytes: fm.len(),
                            human: format_bytes(fm.len()),
                            note: "past chat embedded media (plans & transcripts preserved)"
                                .to_string(),
                        });
                    }
                }
            }
        }
    }

    for (sub, cat, note) in [
        (
            "browser_recordings",
            CleanCategory::GeminiMedia,
            "Antigravity browser recordings",
        ),
        (
            "scratch",
            CleanCategory::GeminiScratch,
            "Antigravity global scratch",
        ),
    ] {
        let p = antigravity.join(sub);
        if p.is_dir() && !is_protected_gemini_path(&p, gemini_root, active_conv) {
            let bytes = measure_path_bytes(&p);
            if bytes > 0 {
                items.push(CleanupItem {
                    path: norm_slashes(&p),
                    category: cat,
                    tier: cat.tier(),
                    is_dir: true,
                    bytes,
                    human: format_bytes(bytes),
                    note: note.to_string(),
                });
            }
        }
    }

    let backups = gemini_root.join(".backups");
    if backups.is_dir() && !is_protected_gemini_path(&backups, gemini_root, active_conv) {
        let bytes = measure_path_bytes(&backups);
        if bytes > 0 {
            items.push(CleanupItem {
                path: norm_slashes(&backups),
                category: CleanCategory::GeminiBackups,
                tier: CleanCategory::GeminiBackups.tier(),
                is_dir: true,
                bytes,
                human: format_bytes(bytes),
                note: "old sync.mjs config backups".to_string(),
            });
        }
    }
}
