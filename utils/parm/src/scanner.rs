use crate::git::{collect_git_summary, list_git_files};
use crate::model::{MapOptions, RepoMap};
use crate::symbols::extract_repo_symbols;
use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const FALLBACK_SKIP_DIRS: &[&str] = &[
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
    "coverage",
];

pub fn build_repo_map(root: &Path, opts: &MapOptions) -> Result<RepoMap> {
    let abs_root = strip_verbatim(
        fs::canonicalize(root).with_context(|| format!("Failed to resolve {}", root.display()))?,
    );
    let rel_files = match list_git_files(&abs_root) {
        Some(list) => list,
        None => walk_fallback(&abs_root),
    };

    let stacks = detect_stacks(&rel_files);
    let key_docs = detect_key_docs(&rel_files);
    let entrypoints = detect_entrypoints(&rel_files);
    let tree_budget = (opts.budget / 2).max(20);
    let tree_lines = build_compact_tree(&rel_files, opts.max_depth, tree_budget);
    let symbols = if opts.include_symbols {
        extract_repo_symbols(&abs_root, &rel_files)
    } else {
        Vec::new()
    };
    let git = if opts.include_git {
        collect_git_summary(&abs_root)
    } else {
        None
    };

    Ok(RepoMap {
        root: abs_root.to_string_lossy().replace('\\', "/"),
        total_files: rel_files.len(),
        stacks,
        key_docs,
        entrypoints,
        tree_lines,
        symbols,
        git,
    })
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

fn walk_fallback(root: &Path) -> Vec<String> {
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
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !FALLBACK_SKIP_DIRS.contains(&name.as_str()) {
                    stack.push(p);
                }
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

fn detect_stacks(files: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for f in files {
        let lc = f.to_ascii_lowercase();
        let fname = lc.rsplit('/').next().unwrap_or(&lc);
        if fname == "cargo.toml" {
            set.insert("rust".to_string());
        } else if fname == "ant.lock" {
            set.insert("ant".to_string());
        } else if fname == "package.json" {
            set.insert("js/ts".to_string());
        } else if fname == "pyproject.toml" || fname == "requirements.txt" {
            set.insert("python".to_string());
        } else if lc.ends_with("rules/agents.md") {
            set.insert("agent-instructions".to_string());
        }
    }
    set.into_iter().collect()
}

fn detect_key_docs(files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in files {
        let lc = f.to_ascii_lowercase();
        let fname = lc.rsplit('/').next().unwrap_or(&lc);
        let depth = f.matches('/').count();
        if (depth <= 2
            && (fname == "readme.md"
                || fname == "agents.md"
                || fname == "handoff.md"
                || fname == "toolkit-guide.md"))
            || lc == "docs/toolkit-guide.md"
        {
            out.push(f.clone());
        }
    }
    out
}

fn detect_entrypoints(files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in files {
        let lc = f.to_ascii_lowercase();
        let fname = lc.rsplit('/').next().unwrap_or(&lc);
        if fname == "main.rs"
            || lc.contains("/src/bin/")
            || fname == "index.ts"
            || fname == "index.js"
            || fname == "index.mjs"
            || fname == "app.py"
            || fname == "main.py"
            || (lc.contains("/scripts/") && (lc.ends_with(".mjs") || lc.ends_with(".ts")))
        {
            out.push(f.clone());
        }
    }
    out.truncate(24);
    out
}

#[derive(Default)]
struct TreeNode {
    dirs: BTreeMap<String, TreeNode>,
    files: Vec<String>,
}

fn build_compact_tree(files: &[String], max_depth: usize, max_lines: usize) -> Vec<String> {
    let mut root = TreeNode::default();
    for f in files {
        let parts: Vec<&str> = f.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }
        insert_path(&mut root, &parts);
    }

    let mut lines = Vec::new();
    render_node(&root, 0, max_depth, max_lines, &mut lines);
    lines
}

fn insert_path(node: &mut TreeNode, parts: &[&str]) {
    if parts.len() == 1 {
        node.files.push(parts[0].to_string());
    } else {
        let child = node.dirs.entry(parts[0].to_string()).or_default();
        insert_path(child, &parts[1..]);
    }
}

fn count_files(node: &TreeNode) -> usize {
    node.files.len() + node.dirs.values().map(count_files).sum::<usize>()
}

fn render_node(
    node: &TreeNode,
    depth: usize,
    max_depth: usize,
    max_lines: usize,
    lines: &mut Vec<String>,
) {
    let indent = "  ".repeat(depth);
    let max_files_here = if depth == 0 { 12 } else { 8 };

    for (name, child) in &node.dirs {
        if lines.len() >= max_lines {
            return;
        }
        if depth + 1 >= max_depth {
            let total = count_files(child);
            lines.push(format!("{indent}{name}/ ({total} files)"));
        } else {
            lines.push(format!("{indent}{name}/"));
            render_node(child, depth + 1, max_depth, max_lines, lines);
        }
    }

    let shown = node.files.len().min(max_files_here);
    for fname in &node.files[..shown] {
        if lines.len() >= max_lines {
            return;
        }
        lines.push(format!("{indent}{fname}"));
    }
    if node.files.len() > shown && lines.len() < max_lines {
        let remaining = node.files.len() - shown;
        lines.push(format!("{indent}... (+{remaining} more files)"));
    }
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
