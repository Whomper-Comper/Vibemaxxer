//! `dyson setup`, always on temporary folders.

use project_library::model::{LaunchMode, LaunchProfile, LibraryManifest};
use project_library::scanner::{SyncOptions, sync_library};
use project_library::setup::{FileStatus, SetupReport, setup};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const FILES: [&str; 3] = ["AGENTS.md", "CLAUDE.md", "t3.json"];

/// A library with one project, in folders whose names contain spaces.
struct Demo {
    _tmp: TempDir,
    root: PathBuf,
    project: PathBuf,
    library: LibraryManifest,
}

impl Demo {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("My Projects");
        let project = root.join("web apps").join("demo app");
        fs::create_dir_all(project.join("src")).unwrap();
        let package = json!({ "name": "demo", "scripts": {
            "dev": "vite", "test": "ant test.ts", "build": "ant build.ts",
        }});
        fs::write(project.join("package.json"), package.to_string()).unwrap();
        fs::write(project.join("ant.lock"), "").unwrap();
        let mut library = LibraryManifest::load_or_init(&root).unwrap();
        sync_library(&mut library, SyncOptions::default()).unwrap();
        assert_eq!(library.entries.len(), 1);
        Self {
            _tmp: tmp,
            root,
            project,
            library,
        }
    }

    fn setup(&self, dry_run: bool) -> SetupReport {
        setup(&self.project, &self.library, &self.root, dry_run).unwrap()
    }

    fn add_profile(&mut self, name: &str, command: &str, args: &[&str]) -> &mut LaunchProfile {
        let profiles = &mut self.library.entries[0].profiles;
        profiles.push(LaunchProfile {
            name: name.to_string(),
            command: command.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            mode: LaunchMode::Console,
            ..Default::default()
        });
        profiles.last_mut().unwrap()
    }
}

fn statuses(report: &SetupReport) -> Vec<FileStatus> {
    report.files.iter().map(|f| f.status).collect()
}

fn commands(report: &SetupReport) -> Vec<(&str, &str)> {
    (report.scripts.iter())
        .map(|s| (s.name.as_str(), s.command.as_str()))
        .collect()
}

#[test]
fn a_dry_run_shows_exactly_what_a_real_run_writes() {
    let demo = Demo::new();
    let planned = demo.setup(true);
    assert_eq!(statuses(&planned), [FileStatus::Planned; 3]);
    assert!(FILES.iter().all(|f| !demo.project.join(f).exists()));

    assert_eq!(statuses(&demo.setup(false)), [FileStatus::Written; 3]);
    let text = |name: &str| fs::read_to_string(demo.project.join(name)).unwrap();
    for file in &planned.files {
        assert_eq!(file.content.as_deref(), Some(text(file.name).as_str()));
    }
    assert_eq!(
        text("AGENTS.md"),
        "# Demo\n\nStack: ANT\n\n## Commands (PowerShell)\n\n\
         - ant dev: `ant dev`, http://localhost:5173\n- Test: `ant test`\n- Build: `ant build`\n\n\
         ## Layout\n\n- Folders: `src/`\n- Files: `package.json`\n"
    );
    assert_eq!(text("CLAUDE.md"), "# Demo\n\n@AGENTS.md\n");
    assert_eq!(
        serde_json::from_str::<Value>(&text("t3.json")).unwrap(),
        json!({ "$schema": "https://t3.codes/schema/t3.json", "scripts": [
            { "name": "ant dev", "command": "ant dev", "icon": "play",
              "previewUrl": "http://localhost:5173" },
            { "name": "Test", "command": "ant test", "icon": "test" },
        ]})
    );
}

#[test]
fn existing_files_are_never_changed_and_actions_are_still_reported() {
    let demo = Demo::new();
    for name in FILES {
        fs::write(demo.project.join(name), format!("my own {name}\r\n")).unwrap();
    }
    let report = demo.setup(false);
    assert_eq!(statuses(&report), [FileStatus::Kept; 3]);
    for name in FILES {
        let text = fs::read_to_string(demo.project.join(name)).unwrap();
        assert_eq!(text, format!("my own {name}\r\n"));
    }
    assert_eq!(
        commands(&report),
        [("ant dev", "ant dev"), ("Test", "ant test")]
    );
    assert!(report.files.iter().all(|f| f.content.is_some()));
    // Without the import, Claude Code would never see AGENTS.md.
    assert!(report.notes.iter().any(|n| n.contains("@AGENTS.md")));

    fs::write(demo.project.join("CLAUDE.md"), "# Mine\n\n@AGENTS.md\n").unwrap();
    assert!(demo.setup(false).notes.is_empty());
}

#[test]
fn the_json_has_what_t3_codes_project_actions_need() {
    let mut demo = Demo::new();
    demo.library
        .save_atomic(&demo.root.join("library.json"))
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_dyson"))
        .arg("--root")
        .arg(&demo.root)
        .args(["setup", ".", "--dry-run", "--json"])
        .current_dir(&demo.project)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["in_library"], true);
    assert_eq!(report["files"][2]["name"], "t3.json");
    assert_eq!(report["files"][2]["status"], "planned");
    assert_eq!(
        report["scripts"][0],
        json!({ "name": "ant dev", "command": "ant dev", "icon": "play",
                "runOnWorktreeCreate": false, "previewUrl": "http://localhost:5173" })
    );
    assert!(FILES.iter().all(|f| !demo.project.join(f).exists()));
}

#[test]
fn secrets_are_left_out_and_named() {
    let mut demo = Demo::new();
    let server = demo.add_profile("Server", "ant", &["server.ts"]);
    for (name, value) in [
        ("BOT_TOKEN", "hunter2-token"),
        ("DATABASE", "postgres://app:hunter2@db.example.com/app"),
        ("PORT", "4200"),
    ] {
        server.env.insert(name.to_string(), value.to_string());
    }
    demo.add_profile("Upload", "ant", &["up.ts", "--password", "hunter2"]);

    let report = demo.setup(true);
    let everything = serde_json::to_string(&report).unwrap();
    assert!(!everything.contains("hunter2"), "{everything}");
    let server = report.scripts.iter().find(|s| s.name == "Server").unwrap();
    assert!(server.command.contains("$env:PORT = '4200'; ant server.ts"));
    assert!(report.scripts.iter().all(|s| s.name != "Upload"));
    for name in ["BOT_TOKEN", "DATABASE", "Upload"] {
        assert!(report.notes.iter().any(|n| n.contains(name)), "{name}");
    }
}

#[test]
fn a_project_without_an_entry_uses_what_its_files_show() {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().join("other tool");
    fs::create_dir_all(project.join("crate one")).unwrap();
    fs::create_dir_all(project.join("node_modules")).unwrap();
    fs::write(
        project.join("README.md"),
        "# Other\n\nCounts words in text files. Fast.\n",
    )
    .unwrap();
    let cargo = "[package]\nname = \"other-tool\"\n";
    fs::write(project.join("crate one").join("Cargo.toml"), cargo).unwrap();

    let library = LibraryManifest::default();
    let report = setup(&project, &library, &tmp.path().join("none"), false).unwrap();
    assert!(!report.in_library);
    assert_eq!(
        commands(&report),
        [(
            "Test (crate one/)",
            "Push-Location 'crate one'; try { cargo test } finally { Pop-Location }"
        )]
    );
    let agents = fs::read_to_string(project.join("AGENTS.md")).unwrap();
    assert!(agents.contains("Counts words in text files."), "{agents}");
    assert!(agents.contains("- Test (crate one/): `cargo test` in `crate one/`"));
    assert!(!agents.contains("node_modules"), "{agents}");

    // Nothing to run: no t3.json, because T3 Code would offer an empty menu.
    let notes = tmp.path().join("notes");
    fs::create_dir(&notes).unwrap();
    let report = setup(&notes, &library, &tmp.path().join("none"), false).unwrap();
    assert_eq!(report.files[2].status, FileStatus::NotNeeded);
    assert!(!notes.join("t3.json").exists());
}

#[test]
fn folders_that_are_no_project_are_refused() {
    let demo = Demo::new();
    let refusal = |folder: &Path| {
        let result = setup(folder, &demo.library, &demo.root, false);
        result.unwrap_err().to_string()
    };
    assert!(refusal(&demo.project.join("missing")).contains("No folder at"));
    assert!(refusal(&demo.root).contains("several projects"));
    assert!(refusal(&demo.root.join("web apps")).contains("several projects"));
    assert!(!demo.root.join("AGENTS.md").exists());

    let companion = demo.root.join("web apps").join("assets");
    fs::create_dir(&companion).unwrap();
    fs::write(companion.join(".libraryignore"), "").unwrap();
    assert!(refusal(&companion).contains(".libraryignore"));
    let modules = demo.project.join("node_modules");
    fs::create_dir(&modules).unwrap();
    assert!(refusal(&modules).contains("no project"));
}

/// Runs an action as T3 Code does, in Windows PowerShell 5.1. The program it starts is `dyson`
/// itself: it finds the library only in the right folder and with the variable set, and writes
/// down the arguments it received.
#[cfg(windows)]
#[test]
fn powershell_passes_folder_variables_and_arguments_on_unchanged() {
    let odd = [
        "it's 100% $HOME",
        "`a` & (b) | c; d",
        "l\u{2019}\u{e9}t\u{e9}",
        "~",
        "a,b",
        "@x",
        "{y} #z",
        r"C:\dir\",
    ];
    let mut demo = Demo::new();
    fs::create_dir(demo.project.join("src").join("it's here")).unwrap();
    let id = demo.library.entries[0].id.clone();
    let mut args = vec!["set-profile", "--id", &id, "--name", "New", "--cmd", "x"];
    args.extend(["--args=-Da.b=1", "--args=-n:1"]);
    args.extend(odd.iter().flat_map(|a| ["--args", a]));
    let probe = demo.add_profile("Probe", env!("CARGO_BIN_EXE_dyson"), &args);
    probe.cwd_subpath = Some("src/it's here".to_string());
    let root = r"..\..\..\..".to_string();
    probe
        .env
        .insert("VIBEMAXXER_PROJECTS_DIR".to_string(), root);
    let file = demo.root.join("library.json");
    demo.library.save_atomic(&file).unwrap();

    let report = demo.setup(true);
    let action = report.scripts.iter().find(|s| s.name == "Probe").unwrap();
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command"])
        .arg(format!(
            "$env:VIBEMAXXER_PROJECTS_DIR = 'before'; {}; \"$env:VIBEMAXXER_PROJECTS_DIR|$PWD\"",
            action.command
        ))
        .current_dir(&demo.project)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let after = text.lines().last().unwrap_or_default();
    let (variable, folder) = after.split_once('|').expect(&text);
    assert_eq!(variable, "before");
    assert_eq!(
        fs::canonicalize(folder).unwrap(),
        fs::canonicalize(&demo.project).unwrap()
    );

    let library = LibraryManifest::load(&file).unwrap();
    let received = library.entries[0].profiles.last().unwrap();
    assert_eq!(received.name, "New", "{}", action.command);
    assert_eq!(received.args[..2], ["-Da.b=1", "-n:1"]);
    assert_eq!(received.args[2..], odd);
}
