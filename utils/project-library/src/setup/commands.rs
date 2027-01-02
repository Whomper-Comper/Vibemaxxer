//! The commands of a project: its launch profiles, and the tests and builds its files show.

use super::T3Script;
use super::powershell::{can_write, folder, known_folders, line, subfolder};
use super::secrets;
use crate::model::{AppEntry, LaunchMode, LaunchProfile};
use crate::scanner::js_runner;
use serde_json::Value;
use std::fs;
use std::net::IpAddr;
use std::path::Path;

/// The profiles that start something, the default one first. What cannot be copied is left
/// out and explained in `notes`.
pub fn runnable(entry: &AppEntry, project: &Path, notes: &mut Vec<String>) -> Vec<LaunchProfile> {
    let default = entry.active_profile();
    let (first, others): (Vec<_>, Vec<_>) =
        entry.profiles.iter().partition(|p| Some(*p) == default);
    let mut out = Vec::new();
    for profile in first.into_iter().chain(others) {
        if only_opens(profile) {
            continue;
        }
        let mut profile = profile.clone();
        profile.name = profile.name.trim().replace(".cmd ", " ");
        let here = folder(&profile, project);
        let program = profile.command.trim();
        let problem = if secrets::in_args(&profile.args) {
            Some("an argument looks like a secret")
        } else if !can_write(&profile) {
            Some("PowerShell 5.1 would damage one of its arguments")
        } else if !here.is_dir() {
            Some("its folder does not exist")
        } else if program.contains(['\\', '/']) && !here.join(program).is_file() {
            Some("its program does not exist")
        } else {
            None
        };
        if let Some(problem) = problem {
            notes.push(format!("\"{}\" is left out: {problem}.", profile.name));
            continue;
        }
        profile.env.retain(|name, value| {
            let secret = secrets::is_secret(name, value);
            if secret {
                notes.push(format!(
                    "\"{}\" needs {name}: it looks like a secret, so set it yourself.",
                    profile.name
                ));
            }
            !secret
        });
        out.push(profile);
    }
    out
}

/// True for profiles that start nothing, only show a folder or a file.
fn only_opens(profile: &LaunchProfile) -> bool {
    let command = profile.command.trim().to_lowercase();
    let program = command.rsplit(['\\', '/']).next().unwrap_or_default();
    profile.mode == LaunchMode::OpenFolder
        || program.is_empty()
        || ["explorer", "notepad"].contains(&program.trim_end_matches(".exe"))
}

/// Test and build commands for the project folder, the folders its profiles use, and
/// `folders`. A profile that already does the same job wins.
pub fn from_files(
    project: &Path,
    folders: &[String],
    profiles: &[LaunchProfile],
) -> Vec<LaunchProfile> {
    let mut places = vec![None];
    places.extend(profiles.iter().map(subfolder));
    places.extend(folders.iter().cloned().map(Some));
    let mut found: Vec<LaunchProfile> = Vec::new();
    for (i, sub) in places.iter().enumerate() {
        if places[..i].contains(sub) {
            continue;
        }
        let here = project.join(sub.as_deref().unwrap_or_default());
        for (job, program, args) in in_folder(&here) {
            let same_job = |p: &LaunchProfile| {
                subfolder(p) == *sub && icon(&p.name) == job && p.args.iter().any(|a| a == job)
            };
            if profiles.iter().any(same_job) {
                continue;
            }
            let title = if job == "test" { "Test" } else { "Build" };
            let mut name = match sub {
                Some(sub) => format!("{title} ({}/)", sub.replace('\\', "/")),
                None => title.to_string(),
            };
            if profiles.iter().chain(&found).any(|p| p.name == name) {
                name = format!("{name} with {}", program.trim_end_matches(".cmd"));
            }
            found.push(LaunchProfile {
                name,
                command: program.to_string(),
                args: args.iter().map(|a| a.to_string()).collect(),
                cwd_subpath: sub.clone(),
                mode: LaunchMode::Console,
                ..Default::default()
            });
        }
    }
    found
}

type Job = (&'static str, &'static str, Vec<&'static str>);

fn in_folder(here: &Path) -> Vec<Job> {
    let has = |name: &str| here.join(name).is_file();
    let read = |name: &str| fs::read_to_string(here.join(name)).unwrap_or_default();
    let package: Value = serde_json::from_str(&read("package.json")).unwrap_or_default();
    let mut out = Vec::new();
    for job in ["test", "build"] {
        if has("Cargo.toml") {
            out.push((job, "cargo", vec![job]));
        }
        // `npm init` writes a test script that only fails.
        let script = package["scripts"][job].as_str();
        if let Some(script) = script.filter(|s| !s.contains("no test specified")) {
            out.push(match js_runner(here).1 {
                _ if script.starts_with("ant ") => (job, "ant", vec![job]),
                "npm.cmd" => (job, "npm.cmd", vec!["run", job]),
                runner => (job, runner, vec![job]),
            });
        }
        if has("gradlew.bat") {
            out.push((job, "gradlew.bat", vec![job]));
        }
    }
    let python = ["pyproject.toml", "pytest.ini", "requirements.txt"];
    if python.iter().any(|f| read(f).contains("pytest")) {
        let venv = r".venv\Scripts\python.exe";
        let program = if has(venv) { venv } else { "python" };
        out.push(("test", program, vec!["-m", "pytest"]));
    }
    out
}

pub fn script(profile: &LaunchProfile, project: &Path, home: Option<&Path>) -> T3Script {
    T3Script {
        name: profile.name.clone(),
        command: line(profile, &known_folders(profile, project, home)),
        icon: icon(&profile.name),
        run_on_worktree_create: false,
        preview_url: profile.url.clone().filter(|url| is_local(url)),
    }
}

/// The T3 Code icon that fits a command's name.
pub fn icon(name: &str) -> &'static str {
    const ICONS: [(&str, &str); 5] = [
        ("test", "test tests"),
        ("lint", "lint format check typecheck validate"),
        ("build", "build compile package"),
        (
            "configure",
            "setup install deploy register configure migrate sync",
        ),
        ("debug", "debug logs status doctor"),
    ];
    let name = name.to_lowercase();
    let fits = |words: &str| {
        name.split(|c: char| !c.is_alphanumeric())
            .any(|word| words.split(' ').any(|w| w == word))
    };
    let found = ICONS.iter().find(|(_, words)| fits(words));
    found.map_or("play", |(icon, _)| icon)
}

fn is_local(url: &str) -> bool {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_follow_whole_words_in_the_name() {
        for (name, want) in [
            ("Dev (tsx src/index.ts)", "play"),
            ("Start Compiled (dist/index.js)", "play"),
            ("Register Slash Commands", "configure"),
            ("Gradle Build", "build"),
            ("Test (server/)", "test"),
        ] {
            assert_eq!(icon(name), want, "{name}");
        }
    }

    #[test]
    fn only_addresses_on_this_computer_are_previewed() {
        for url in [
            "http://localhost:3000",
            "http://127.0.0.1:8090/admin",
            "http://[::1]:80",
        ] {
            assert!(is_local(url), "{url}");
        }
        for url in [
            "https://app.example.com",
            "http://192.0.2.10:3000",
            "http://localhost.example.com",
        ] {
            assert!(!is_local(url), "{url}");
        }
    }
}
