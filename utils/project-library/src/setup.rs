//! `dyson setup`: adds the files that Claude Code, Antigravity and T3 Code read to a project.
//! Files that exist are never changed.

mod commands;
mod docs;
mod powershell;
mod secrets;

use crate::model::LibraryManifest;
use crate::scanner::{detect_project, should_skip_dir};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use toolkit_core::paths::strip_verbatim;

/// An action in T3 Code's project menu.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct T3Script {
    pub name: String,
    pub command: String,
    pub icon: &'static str,
    pub run_on_worktree_create: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Written,
    /// Dry run: missing, and would be written.
    Planned,
    /// Exists, and was left alone.
    Kept,
    /// There is nothing to put in it.
    NotNeeded,
}

#[derive(Debug, Serialize)]
pub struct SetupFile {
    pub name: &'static str,
    pub status: FileStatus,
    /// What belongs in it, also when the file exists already.
    pub content: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SetupReport {
    pub folder: PathBuf,
    pub name: String,
    pub in_library: bool,
    pub dry_run: bool,
    pub files: Vec<SetupFile>,
    /// Every action found, also when t3.json exists already.
    pub scripts: Vec<T3Script>,
    /// What was left out, and what the user has to do.
    pub notes: Vec<String>,
}

pub fn setup(
    folder: &Path,
    library: &LibraryManifest,
    root: &Path,
    dry_run: bool,
) -> Result<SetupReport> {
    let project = fs::canonicalize(folder).map(strip_verbatim);
    let Some(project) = project.ok().filter(|p| p.is_dir()) else {
        bail!(
            "No folder at {}. Pass the folder of a project.",
            folder.display()
        );
    };
    let real = |p: &Path| fs::canonicalize(p).map(strip_verbatim).ok();
    let known = library.entries.iter().map(|e| (e, e.resolve_dir(root)));
    let known: Vec<_> = known
        .filter_map(|(e, dir)| Some((e, real(&dir)?, dir)))
        .collect();
    let entry = known.iter().find(|(_, dir, _)| *dir == project);

    let name = project.file_name().unwrap_or_default().to_string_lossy();
    if entry.is_none() {
        if real(root).is_some_and(|r| r == project)
            || known.iter().any(|(_, dir, _)| dir.starts_with(&project))
        {
            bail!(
                "{} holds several projects. Pass the folder of one of them.",
                project.display()
            );
        }
        if project.join(".libraryignore").exists() {
            bail!(
                "{} is marked as no project. Delete its .libraryignore file first.",
                project.display()
            );
        }
        if should_skip_dir(&name, &project) {
            bail!("A folder named {name} is no project. Pass the folder of a project.");
        }
    }
    let group = project.parent().and_then(Path::file_name);
    let group = group.unwrap_or_default().to_string_lossy();
    let detected = || detect_project(&group, &name, &project);
    let facts = entry.map_or_else(detected, |(e, _, _)| (*e).clone());
    // Profiles may contain the path as it is written in library.json.
    let spelled = entry.map_or(&project, |(_, _, dir)| dir);

    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let mut notes = Vec::new();
    let layout = docs::layout(&project);
    let run = commands::runnable(&facts, spelled, &mut notes);
    let found = commands::from_files(spelled, &layout.folders, &run);
    let (tests, builds): (Vec<_>, Vec<_>) = found
        .into_iter()
        .partition(|p| commands::icon(&p.name) == "test");
    let actions = [run, tests].concat();
    let scripts: Vec<T3Script> = actions
        .iter()
        .map(|p| commands::script(p, spelled, home.as_deref()))
        .collect();
    let all = [actions, builds].concat();
    let agents_md = docs::agents_md(&facts, &all, &layout, spelled, home.as_deref());

    let files = vec![
        add(&project, "AGENTS.md", Some(agents_md), dry_run)?,
        add(
            &project,
            "CLAUDE.md",
            Some(docs::claude_md(&facts.name)),
            dry_run,
        )?,
        add(&project, "t3.json", docs::t3_json(&scripts), dry_run)?,
    ];
    if files[1].status == FileStatus::Kept
        && !fs::read_to_string(project.join("CLAUDE.md"))
            .is_ok_and(|text| text.contains("@AGENTS.md") || text.contains("@./AGENTS.md"))
    {
        notes.push(
            "CLAUDE.md does not import AGENTS.md, so Claude Code will not read it. To change \
             that, add this line to CLAUDE.md: @AGENTS.md"
                .to_string(),
        );
    }
    Ok(SetupReport {
        folder: project.clone(),
        name: facts.name,
        in_library: entry.is_some(),
        dry_run,
        files,
        scripts,
        notes,
    })
}

fn add(
    project: &Path,
    name: &'static str,
    content: Option<String>,
    dry_run: bool,
) -> Result<SetupFile> {
    let path = project.join(name);
    let status = match &content {
        _ if fs::symlink_metadata(&path).is_ok() => FileStatus::Kept,
        None => FileStatus::NotNeeded,
        Some(_) if dry_run => FileStatus::Planned,
        // `create_new` never opens a file that exists, even one that appeared just now.
        Some(text) => match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => file
                .write_all(text.as_bytes())
                .map(|()| FileStatus::Written),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(FileStatus::Kept),
            Err(e) => Err(e),
        }
        .with_context(|| format!("Could not write {}", path.display()))?,
    };
    Ok(SetupFile {
        name,
        status,
        content,
    })
}
