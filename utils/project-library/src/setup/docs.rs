//! The text of AGENTS.md, CLAUDE.md and t3.json. Only facts: what is unknown is left out.

use super::T3Script;
use super::powershell::{invocation, known_folders, subfolder};
use crate::model::{AppEntry, LaunchProfile};
use crate::scanner::{README_SUMMARY_CHARS, is_readme_prose};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use toolkit_core::process::run_git;

const T3_SCHEMA: &str = "https://t3.codes/schema/t3.json";
const MAX_COMMANDS: usize = 20;
const MAX_NAMES: usize = 20;
const MAX_ABOUT_CHARS: usize = 240;

/// Names in the project folder, without hidden, generated and ignored ones.
#[derive(Default)]
pub struct Layout {
    pub folders: Vec<String>,
    pub files: Vec<String>,
}

pub fn layout(project: &Path) -> Layout {
    const GENERATED: &str = "node_modules target dist build out coverage venv __pycache__";
    const OWN: &str = "agents.md t3.json";
    let mut layout = Layout::default();
    for entry in fs::read_dir(project).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        let listed = |names: &str| names.split(' ').any(|n| n == lower);
        if name.starts_with('.') {
            continue;
        } else if entry.path().is_dir() {
            if !listed(GENERATED) {
                layout.folders.push(name);
            }
        } else if !listed(OWN) && !lower.ends_with(".lock") && !lower.contains("-lock.") {
            layout.files.push(name);
        }
    }
    layout.folders.sort_by_key(|n| n.to_lowercase());
    layout.files.sort_by_key(|n| n.to_lowercase());

    let names: Vec<&str> = (layout.folders.iter().chain(&layout.files))
        .map(String::as_str)
        .take(200)
        .collect();
    let args = [&["check-ignore", "-z", "--"], names.as_slice()].concat();
    let ignored = run_git(project, &args).unwrap_or_default();
    let ignored: HashSet<&str> = ignored.split('\0').filter(|n| !n.is_empty()).collect();
    // A repository further up that ignores the whole project says nothing about its layout.
    if ignored.len() < names.len() {
        layout.folders.retain(|n| !ignored.contains(n.as_str()));
        layout.files.retain(|n| !ignored.contains(n.as_str()));
    }
    layout
}

pub fn agents_md(
    entry: &AppEntry,
    commands: &[LaunchProfile],
    layout: &Layout,
    project: &Path,
    home: Option<&Path>,
) -> String {
    let mut out = format!("# {}\n", entry.name.trim());
    if let Some(about) = about(&entry.description, project) {
        out += &format!("\n{about}\n");
    }
    let stack = entry.runtime.trim();
    if !["", "Folder", "Archive"].contains(&stack) {
        out += &format!("\nStack: {stack}\n");
    }
    if !commands.is_empty() {
        out += "\n## Commands (PowerShell)\n\n";
    }
    for command in commands.iter().take(MAX_COMMANDS) {
        let run = invocation(command, &known_folders(command, project, home));
        out += &format!("- {}: `{run}`", command.name);
        if let Some(sub) = subfolder(command) {
            out += &format!(" in `{}/`", sub.replace('\\', "/"));
        }
        for (name, value) in &command.env {
            out += &format!(", with `{name}={value}`");
        }
        if let Some(url) = &command.url {
            out += &format!(", {url}");
        }
        out.push('\n');
    }
    let folders: Vec<String> = layout.folders.iter().map(|n| format!("{n}/")).collect();
    if !folders.is_empty() || !layout.files.is_empty() {
        out += "\n## Layout\n\n";
        out += &names("Folders", &folders);
        out += &names("Files", &layout.files);
    }
    out
}

fn names(title: &str, names: &[String]) -> String {
    if names.is_empty() {
        return String::new();
    }
    let shown: Vec<String> = names
        .iter()
        .take(MAX_NAMES)
        .map(|n| format!("`{n}`"))
        .collect();
    let more = match names.len().saturating_sub(MAX_NAMES) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("- {title}: {}{more}\n", shown.join(", "))
}

/// One line on what the project is. The library may hold only the start of the README.
fn about(description: &str, project: &Path) -> Option<String> {
    let readme = readme_paragraph(project);
    let known = description.trim().trim_start_matches("> ");
    let cut = description.chars().count() == README_SUMMARY_CHARS
        || readme.as_ref().is_some_and(|r| r.starts_with(known));
    let text = match readme {
        Some(readme) if cut => first_sentence(&readme).to_string(),
        _ => known.to_string(),
    };
    if text.chars().count() <= MAX_ABOUT_CHARS {
        return (!text.is_empty()).then_some(text);
    }
    let text: String = text.chars().take(MAX_ABOUT_CHARS).collect();
    let end = text.rfind(' ').unwrap_or(text.len());
    Some(format!("{}...", text[..end].trim_end_matches([',', ' '])))
}

fn readme_paragraph(project: &Path) -> Option<String> {
    let raw = fs::read_to_string(project.join("README.md")).ok()?;
    let lines: Vec<&str> = raw
        .lines()
        .map(|l| l.trim().trim_start_matches("> "))
        .skip_while(|l| !is_readme_prose(l))
        .take_while(|l| is_readme_prose(l))
        .collect();
    let text = lines.join(" ").replace("**", "").replace('`', "");
    (!text.is_empty()).then_some(text)
}

fn first_sentence(text: &str) -> &str {
    let end = text
        .match_indices(". ")
        .find(|(at, _)| text[at + 2..].starts_with(char::is_uppercase));
    end.map_or(text, |(at, _)| &text[..=at])
}

pub fn claude_md(name: &str) -> String {
    format!("# {}\n\n@AGENTS.md\n", name.trim())
}

pub fn t3_json(scripts: &[T3Script]) -> Option<String> {
    let row = |s: &T3Script| {
        let fields = [
            Some(("name", s.name.as_str())),
            Some(("command", s.command.as_str())),
            Some(("icon", s.icon)),
            s.preview_url.as_deref().map(|url| ("previewUrl", url)),
        ];
        let fields: Vec<String> = (fields.iter().flatten())
            .map(|(key, value)| format!("\"{key}\": {}", Value::from(*value)))
            .collect();
        format!("    {{ {} }}", fields.join(", "))
    };
    let rows: Vec<String> = scripts.iter().map(row).collect();
    (!rows.is_empty()).then(|| {
        format!(
            "{{\n  \"$schema\": \"{T3_SCHEMA}\",\n  \"scripts\": [\n{}\n  ]\n}}\n",
            rows.join(",\n")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_description_is_replaced_by_the_readmes_first_sentence() {
        let tmp = tempfile::tempdir().unwrap();
        let about = |text: &str| about(text, tmp.path());
        assert_eq!(about(""), None);
        fs::write(
            tmp.path().join("README.md"),
            "# Demo\n\n![badge](x)\n\nA **desktop** client for `demo` 2.0, written in\nRust. It does more.\n\n## Use\n",
        )
        .unwrap();
        let sentence = "A desktop client for demo 2.0, written in Rust.";
        assert_eq!(about("").as_deref(), Some(sentence));
        assert_eq!(
            about("A desktop client for demo 2.0, written in").as_deref(),
            Some(sentence)
        );
        assert_eq!(about("My own words").as_deref(), Some("My own words"));
        let long = about(&"word ".repeat(80)).unwrap();
        assert!(long.len() <= MAX_ABOUT_CHARS + 3 && long.ends_with("word..."));
    }
}
