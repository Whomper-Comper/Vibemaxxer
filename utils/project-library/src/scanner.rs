use crate::model::{AppEntry, LaunchMode, LaunchProfile, LibraryManifest, RunStats, title_case};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// How much of the README's first line becomes a new entry's description.
pub(crate) const README_SUMMARY_CHARS: usize = 160;

#[derive(Debug, Clone, Copy, Default)]
pub struct SyncOptions {
    pub prune: bool,
    pub refresh_profiles: bool,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub marked_missing: Vec<String>,
    pub pruned: Vec<String>,
    pub untouched: usize,
    pub warnings: Vec<String>,
}

/// Discovers `<root>/<group>/<project>` folders and merges them losslessly into `manifest`.
pub fn sync_library(manifest: &mut LibraryManifest, options: SyncOptions) -> Result<SyncReport> {
    let root_dir = Path::new(&manifest.settings.root_dir).to_path_buf();
    if !root_dir.is_dir() {
        anyhow::bail!("Library root does not exist: {}", root_dir.display());
    }

    let mut report = SyncReport::default();
    let mut discovered: Vec<(String, String, std::path::PathBuf)> = Vec::new();

    let mut group_entries: Vec<_> = fs::read_dir(&root_dir)
        .with_context(|| format!("Failed to read root dir {}", root_dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .collect();
    group_entries.sort_by_key(|e| e.file_name());

    for group_dir in group_entries {
        let group_name = group_dir.file_name().to_string_lossy().to_string();
        if should_skip_dir(&group_name, &group_dir.path()) {
            continue;
        }

        let mut proj_entries: Vec<_> = fs::read_dir(group_dir.path())
            .with_context(|| format!("Failed to read group dir {}", group_dir.path().display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .collect();
        proj_entries.sort_by_key(|e| e.file_name());

        for proj_dir in proj_entries {
            let proj_name = proj_dir.file_name().to_string_lossy().to_string();
            if should_skip_dir(&proj_name, &proj_dir.path()) {
                continue;
            }
            discovered.push((group_name.clone(), proj_name, proj_dir.path()));
        }
    }

    let mut by_rel_path: HashMap<String, usize> = HashMap::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (idx, entry) in manifest.entries.iter().enumerate() {
        by_rel_path.insert(norm_rel(&entry.relative_path), idx);
        by_id.insert(entry.id.clone(), idx);
    }

    let mut seen_indices = HashSet::new();

    for (group_id, folder_name, full_path) in &discovered {
        manifest.ensure_group(group_id);
        let rel_path = format!("{group_id}\\{folder_name}");
        let rel_key = norm_rel(&rel_path);
        let entry_id = format!("{group_id}/{folder_name}");

        let detected = detect_project(group_id, folder_name, full_path);

        let existing_idx = by_rel_path
            .get(&rel_key)
            .copied()
            .or_else(|| by_id.get(&entry_id).copied());

        if let Some(idx) = existing_idx {
            seen_indices.insert(idx);
            let existing = &mut manifest.entries[idx];
            let mut changed = false;

            if existing.missing {
                existing.missing = false;
                changed = true;
            }
            if existing.group != *group_id {
                existing.group = group_id.clone();
                changed = true;
            }
            if norm_rel(&existing.relative_path) != rel_key {
                existing.relative_path = rel_path.clone();
                changed = true;
            }
            if existing.runtime.is_empty() && !detected.runtime.is_empty() {
                existing.runtime = detected.runtime.clone();
                changed = true;
            }
            if existing.description.is_empty() && !detected.description.is_empty() {
                existing.description = detected.description.clone();
                changed = true;
            }
            if options.refresh_profiles || existing.profiles.is_empty() {
                existing.profiles = detected.profiles;
                existing.default_profile = 0;
                changed = true;
            }

            if changed {
                report.updated.push(existing.id.clone());
            } else {
                report.untouched += 1;
            }
        } else {
            report.added.push(detected.id.clone());
            manifest.entries.push(detected);
        }
    }

    let mut pruned_ids = Vec::new();
    let mut kept_entries = Vec::with_capacity(manifest.entries.len());
    for (idx, mut entry) in manifest.entries.drain(..).enumerate() {
        let on_disk = seen_indices.contains(&idx) || entry.resolve_dir(&root_dir).is_dir();
        if !on_disk && entry.managed_by_sync {
            if options.prune {
                pruned_ids.push(entry.id.clone());
                continue;
            } else if !entry.missing {
                entry.missing = true;
                report.marked_missing.push(entry.id.clone());
            }
        }
        kept_entries.push(entry);
    }
    manifest.entries = kept_entries;
    report.pruned = pruned_ids;

    // Sort deterministically by group order, pinned first, then name.
    let order_map: HashMap<String, i32> = manifest
        .groups
        .iter()
        .map(|g| (g.id.clone(), g.order))
        .collect();
    manifest.entries.sort_by(|a, b| {
        let oa = order_map.get(&a.group).copied().unwrap_or(90);
        let ob = order_map.get(&b.group).copied().unwrap_or(90);
        (oa, !a.pinned, a.name.to_lowercase(), a.id.clone()).cmp(&(
            ob,
            !b.pinned,
            b.name.to_lowercase(),
            b.id.clone(),
        ))
    });

    if !options.dry_run {
        manifest.touch_updated_at();
    }

    Ok(report)
}

/// Fast read-only git branch / short-HEAD lookup without spawning git subprocesses.
pub fn read_git_branch(project_dir: &Path) -> Option<String> {
    let git_entry = project_dir.join(".git");
    let head_path = if git_entry.is_dir() {
        git_entry.join("HEAD")
    } else if git_entry.is_file() {
        // Handle git worktrees / submodules where `.git` is a `gitdir: ...` file
        let raw = fs::read_to_string(&git_entry).ok()?;
        let target = raw.strip_prefix("gitdir:")?.trim();
        let resolved = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            project_dir.join(target)
        };
        resolved.join("HEAD")
    } else {
        return None;
    };

    let head = fs::read_to_string(head_path).ok()?;
    let trimmed = head.trim();
    if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
        Some(branch.to_string())
    } else if trimmed.len() >= 7 {
        Some(trimmed[..7].to_string())
    } else {
        None
    }
}

pub(crate) fn should_skip_dir(name: &str, path: &Path) -> bool {
    if name.starts_with('.') {
        return true;
    }
    if matches!(
        name.to_ascii_lowercase().as_str(),
        "launcher" | "node_modules" | "target" | ".venv" | "venv" | "__pycache__"
    ) {
        return true;
    }
    path.join(".libraryignore").exists()
}

fn norm_rel(p: &str) -> String {
    p.replace('/', "\\").trim_matches('\\').to_ascii_lowercase()
}

pub(crate) fn detect_project(group_id: &str, folder_name: &str, dir: &Path) -> AppEntry {
    let archived = group_id == "archive";
    let mut name = title_case(folder_name);
    let mut description = String::new();
    let mut runtime = "Folder".to_string();
    let mut tags = Vec::new();
    let mut profiles = Vec::new();

    if archived {
        // Preserve archive items quietly as OpenFolder (or direct EXE if present), never auto-executing scripts.
        if let Some(exe) = find_first_exe(dir) {
            runtime = "Archive / EXE".to_string();
            profiles.push(LaunchProfile {
                name: format!("Run {}", exe),
                command: exe,
                args: Vec::new(),
                cwd_subpath: None,
                url: None,
                mode: LaunchMode::GuiWindow,
                env: BTreeMap::new(),
            });
        }
        profiles.push(LaunchProfile::default());
        return AppEntry {
            id: format!("{group_id}/{folder_name}"),
            name,
            group: group_id.to_string(),
            relative_path: format!("{group_id}\\{folder_name}"),
            description,
            runtime,
            tags: vec!["archive".to_string()],
            pinned: false,
            archived: true,
            missing: false,
            managed_by_sync: true,
            default_profile: 0,
            profiles,
            stats: RunStats::default(),
        };
    }

    // 1. PowerShell or CMD launchers
    if dir.join("launch_gui.ps1").is_file() {
        runtime = "Python".to_string();
        tags.push("gui".to_string());
        profiles.push(LaunchProfile {
            name: "Launch GUI (Server)".to_string(),
            command: "powershell.exe".to_string(),
            args: vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                "launch_gui.ps1".to_string(),
                "-NoOpen".to_string(),
            ],
            cwd_subpath: None,
            url: Some("http://127.0.0.1:8765".to_string()),
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        });
    } else if dir.join("start.ps1").is_file() {
        runtime = if dir.join("pyproject.toml").is_file() {
            "Python".to_string()
        } else {
            "PowerShell".to_string()
        };
        profiles.push(LaunchProfile {
            name: "Start".to_string(),
            command: "powershell.exe".to_string(),
            args: vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                "start.ps1".to_string(),
            ],
            cwd_subpath: None,
            url: None,
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        });
    } else if let Some(cmd_file) = find_launcher_cmd(dir) {
        runtime = "Windows Script".to_string();
        let mode = if cmd_file.to_ascii_lowercase().contains("optimizer") {
            LaunchMode::GuiWindow
        } else {
            LaunchMode::Console
        };
        profiles.push(LaunchProfile {
            name: format!("Run {}", cmd_file),
            command: "cmd.exe".to_string(),
            args: vec!["/c".to_string(), cmd_file],
            cwd_subpath: None,
            url: None,
            mode,
            env: BTreeMap::new(),
        });
    }

    // 2. Cargo (root or rust/ subdir)
    let cargo_root = if dir.join("Cargo.toml").is_file() {
        Some((dir.join("Cargo.toml"), None))
    } else if dir.join("rust").join("Cargo.toml").is_file() {
        Some((
            dir.join("rust").join("Cargo.toml"),
            Some("rust".to_string()),
        ))
    } else {
        None
    };

    if let Some((cargo_toml, cwd_sub)) = cargo_root {
        runtime = "Rust".to_string();
        tags.push("rust".to_string());
        if let Some(pkg_name) = read_cargo_name(&cargo_toml) {
            name = title_case(&pkg_name);
        }
        profiles.push(LaunchProfile {
            name: "Cargo Run (Release)".to_string(),
            command: "cargo".to_string(),
            args: vec!["run".to_string(), "--release".to_string()],
            cwd_subpath: cwd_sub,
            url: None,
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        });
    }

    // 3. Node / ANT / TypeScript (package.json at root or website/)
    let pkg_root = if dir.join("package.json").is_file() {
        Some((dir.join("package.json"), None))
    } else if dir.join("website").join("package.json").is_file() {
        Some((
            dir.join("website").join("package.json"),
            Some("website".to_string()),
        ))
    } else {
        None
    };

    if let Some((pkg_path, cwd_sub)) = pkg_root
        && let Ok(raw) = fs::read_to_string(&pkg_path)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
    {
        if let Some(pkg_desc) = val.get("description").and_then(|v| v.as_str())
            && !pkg_desc.trim().is_empty()
            && description.is_empty()
        {
            description = pkg_desc.trim().to_string();
        }
        if let Some(pkg_name) = val.get("name").and_then(|v| v.as_str())
            && !pkg_name.trim().is_empty()
            && name == title_case(folder_name)
        {
            name = title_case(pkg_name);
        }

        let pkg_dir = pkg_path.parent().unwrap_or(dir);
        let (js_runtime, runner_cmd) = js_runner(pkg_dir);
        runtime = js_runtime.to_string();

        if let Some(scripts) = val.get("scripts").and_then(|v| v.as_object()) {
            for candidate in ["dev", "start", "start:client"] {
                if scripts.contains_key(candidate) {
                    let args = if runner_cmd == "ant" || runner_cmd == "pnpm.cmd" {
                        vec![candidate.to_string()]
                    } else {
                        vec!["run".to_string(), candidate.to_string()]
                    };
                    let url = infer_dev_url(scripts.get(candidate).and_then(|v| v.as_str()));
                    profiles.push(LaunchProfile {
                        name: format!("{runner_cmd} {candidate}"),
                        command: runner_cmd.to_string(),
                        args,
                        cwd_subpath: cwd_sub.clone(),
                        url,
                        mode: LaunchMode::Console,
                        env: BTreeMap::new(),
                    });
                }
            }
        }
    }

    // 4. Python (app.py / main.py / pyproject.toml) if not already populated
    if profiles.is_empty()
        && (dir.join("app.py").is_file()
            || dir.join("main.py").is_file()
            || dir.join("pyproject.toml").is_file())
    {
        runtime = "Python".to_string();
        tags.push("python".to_string());
        let venv_py = dir.join(".venv").join("Scripts").join("python.exe");
        let py_cmd = if venv_py.is_file() {
            r".venv\Scripts\python.exe".to_string()
        } else {
            "python".to_string()
        };
        if dir.join("app.py").is_file() {
            profiles.push(LaunchProfile {
                name: "Run app.py".to_string(),
                command: py_cmd,
                args: vec!["app.py".to_string()],
                cwd_subpath: None,
                url: None,
                mode: LaunchMode::Console,
                env: BTreeMap::new(),
            });
        } else if dir.join("main.py").is_file() {
            profiles.push(LaunchProfile {
                name: "Run main.py".to_string(),
                command: py_cmd,
                args: vec!["main.py".to_string()],
                cwd_subpath: None,
                url: None,
                mode: LaunchMode::Console,
                env: BTreeMap::new(),
            });
        }
    }

    // 5. Browser extension manifest.json
    if dir.join("manifest.json").is_file()
        && let Ok(raw) = fs::read_to_string(dir.join("manifest.json"))
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
    {
        runtime = "Browser Extension".to_string();
        tags.push("extension".to_string());
        if let Some(ext_name) = val.get("name").and_then(|v| v.as_str()) {
            name = ext_name.to_string();
        }
        if let Some(ext_desc) = val.get("description").and_then(|v| v.as_str())
            && description.is_empty()
        {
            description = ext_desc.to_string();
        }
    }

    // 6. Gradle / Java projects
    if profiles.is_empty() && dir.join("gradlew.bat").is_file() {
        runtime = "Gradle / Java".to_string();
        tags.push("java".to_string());
        profiles.push(LaunchProfile {
            name: "Gradle Build".to_string(),
            command: "cmd.exe".to_string(),
            args: vec![
                "/c".to_string(),
                "gradlew.bat".to_string(),
                "build".to_string(),
            ],
            cwd_subpath: None,
            url: None,
            mode: LaunchMode::Console,
            env: BTreeMap::new(),
        });
    }

    if profiles.is_empty() {
        profiles.push(LaunchProfile::default());
    }

    if description.is_empty()
        && let Some(first_line) = read_readme_summary(dir)
    {
        description = first_line;
    }

    AppEntry {
        id: format!("{group_id}/{folder_name}"),
        name,
        group: group_id.to_string(),
        relative_path: format!("{group_id}\\{folder_name}"),
        description,
        runtime,
        tags,
        pinned: false,
        archived: false,
        missing: false,
        managed_by_sync: true,
        default_profile: 0,
        profiles,
        stats: RunStats::default(),
    }
}

/// The runtime of a package.json, and the program that runs its scripts.
pub(crate) fn js_runner(pkg_dir: &Path) -> (&'static str, &'static str) {
    if pkg_dir.join("ant.lock").is_file() {
        ("ANT", "ant")
    } else if pkg_dir.join("pnpm-lock.yaml").is_file() {
        ("Node / pnpm", "pnpm.cmd")
    } else {
        ("Node.js", "npm.cmd")
    }
}

fn find_first_exe(dir: &Path) -> Option<String> {
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("exe"))
                    .unwrap_or(false)
            {
                return Some(e.file_name().to_string_lossy().to_string());
            }
        }
    }
    None
}

fn find_launcher_cmd(dir: &Path) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let lc = name.to_ascii_lowercase();
        if (lc.starts_with("launch") || lc.starts_with("run"))
            && (lc.ends_with(".cmd") || lc.ends_with(".bat"))
        {
            return Some(name);
        }
    }
    None
}

fn read_cargo_name(cargo_toml: &Path) -> Option<String> {
    let raw = fs::read_to_string(cargo_toml).ok()?;
    for line in raw.lines().take(20) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("name")
            && let Some(eq) = rest.trim_start().strip_prefix('=')
        {
            return Some(eq.trim().trim_matches('"').trim_matches('\'').to_string());
        }
    }
    None
}

fn infer_dev_url(script_body: Option<&str>) -> Option<String> {
    let body = script_body?;
    if body.contains("next dev") || body.contains("next start") {
        Some("http://localhost:3000".to_string())
    } else if body.contains("vite") {
        Some("http://localhost:5173".to_string())
    } else {
        None
    }
}

/// False for headings, badges, HTML and empty lines.
pub(crate) fn is_readme_prose(line: &str) -> bool {
    !(line.is_empty()
        || line.starts_with('#')
        || line.starts_with('<')
        || line.starts_with('[')
        || line.starts_with("![")
        || line == "---")
}

fn read_readme_summary(dir: &Path) -> Option<String> {
    let raw = fs::read_to_string(dir.join("README.md")).ok()?;
    for line in raw.lines().take(25) {
        let t = line.trim();
        if !is_readme_prose(t) {
            continue;
        }
        let clean = t.replace("**", "").replace('`', "");
        if clean.len() >= 12 {
            return Some(clean.chars().take(README_SUMMARY_CHARS).collect());
        }
    }
    None
}
