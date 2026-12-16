use crate::map::model::{DiffReport, RepoMap};

const MAX_INLINE_HEADER_ITEMS: usize = 8;
const MAX_SYMBOL_LINE_CHARS: usize = 140;

fn format_capped_list(items: &[String], cap: usize) -> String {
    if items.len() <= cap {
        items.join(", ")
    } else {
        format!(
            "{} (+{} more)",
            items[..cap].join(", "),
            items.len() - cap
        )
    }
}

fn truncate_line(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut cut: String = chars[..max_chars.saturating_sub(3)].iter().collect();
        cut.push_str("...");
        cut
    }
}

pub fn render_map_md(map: &RepoMap, budget: usize) -> String {
    let mut lines = Vec::new();
    lines.push(format!("# Radiant Repo Map: `{}`", map.root));
    lines.push(format!(
        "- **Files**: {} | **Stacks**: {}",
        map.total_files,
        if map.stacks.is_empty() {
            "unknown".to_string()
        } else {
            map.stacks.join(", ")
        }
    ));

    if !map.key_docs.is_empty() {
        lines.push(format!(
            "- **Key docs**: {}",
            format_capped_list(&map.key_docs, MAX_INLINE_HEADER_ITEMS)
        ));
    }
    if !map.entrypoints.is_empty() {
        lines.push(format!(
            "- **Entrypoints**: {}",
            format_capped_list(&map.entrypoints, MAX_INLINE_HEADER_ITEMS)
        ));
    }

    if let Some(g) = &map.git {
        lines.push(format!(
            "- **Git**: `{}` (remote: {}) — {} changed, {} untracked",
            g.branch,
            g.remote.as_deref().unwrap_or("none"),
            g.changed_count,
            g.untracked_count
        ));
        if !g.recent_commits.is_empty() {
            lines.push("## Recent Commits".to_string());
            for c in &g.recent_commits {
                lines.push(format!("- {c}"));
            }
        }
        if !g.dirty_files.is_empty() {
            lines.push("## Working Tree Changes".to_string());
            for f in g.dirty_files.iter().take(10) {
                lines.push(format!("- `{f}`"));
            }
            if g.dirty_files.len() > 10 {
                lines.push(format!("- ... (+{} more)", g.dirty_files.len() - 10));
            }
        }
    }

    if !map.tree_lines.is_empty() {
        lines.push("## Tree".to_string());
        lines.push("```text".to_string());
        for t in &map.tree_lines {
            lines.push(t.clone());
        }
        lines.push("```".to_string());
    }

    if !map.symbols.is_empty() && lines.len() + 4 < budget {
        lines.push("## Public Symbols".to_string());
        for fsym in &map.symbols {
            if lines.len() + 2 >= budget {
                lines.push("- ... (symbol list truncated to line budget)".to_string());
                break;
            }
            let summary: Vec<String> = fsym
                .symbols
                .iter()
                .take(3)
                .map(|s| format!("L{}: `{}`", s.line, s.signature))
                .collect();
            let row = format!("- **{}**: {}", fsym.path, summary.join(" | "));
            lines.push(truncate_line(&row, MAX_SYMBOL_LINE_CHARS));
        }
    }

    if lines.len() > budget && budget > 3 {
        lines.truncate(budget - 1);
        lines.push("... (truncated to --budget)".to_string());
    }
    lines.join("\n") + "\n"
}

pub fn render_diff_md(diff: &DiffReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!("# Radiant Diff Summary: `{}`", diff.root));
    if !diff.is_git_repo {
        lines.push("Not a Git repository.".to_string());
        return lines.join("\n") + "\n";
    }
    lines.push(format!(
        "- **Branch**: `{}` | **Staged**: {} | **Unstaged**: {} | **Untracked**: {} | **Unpushed commits**: {}",
        diff.branch,
        diff.staged.len(),
        diff.unstaged.len(),
        diff.untracked.len(),
        diff.unpushed_commits.len()
    ));
    if !diff.staged.is_empty() {
        lines.push("## Staged".to_string());
        for s in &diff.staged {
            lines.push(format!("- `{s}`"));
        }
    }
    if !diff.unstaged.is_empty() {
        lines.push("## Unstaged".to_string());
        for s in &diff.unstaged {
            lines.push(format!("- `{s}`"));
        }
    }
    if !diff.untracked.is_empty() {
        lines.push("## Untracked".to_string());
        for s in &diff.untracked {
            lines.push(format!("- `{s}`"));
        }
    }
    if !diff.unpushed_commits.is_empty() {
        lines.push("## Unpushed Commits".to_string());
        for c in &diff.unpushed_commits {
            lines.push(format!("- {c}"));
        }
    }
    if !diff.diff_stat.is_empty() {
        lines.push("## Diff Stat".to_string());
        lines.push("```text".to_string());
        for s in &diff.diff_stat {
            lines.push(s.clone());
        }
        lines.push("```".to_string());
    }
    lines.join("\n") + "\n"
}
