//! `project-sync relocate`, always on temporary folders.
#![cfg(windows)]

use anyhow::bail;
use project_library::model::LibraryManifest;
use project_library::relocate::{relocate, relocate_with};
use project_library::scanner::{SyncOptions, sync_library};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

/// A library with one project, whose name contains a space, plus a config naming the old path.
fn library() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let from = tmp.path().join("Old Projects");
    let to = tmp.path().join("New Projects");
    let project = from.join("tools").join("demo app");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("package.json"), r#"{"name":"demo"}"#).unwrap();
    let mut manifest = LibraryManifest::load_or_init(&from).unwrap();
    let opts = SyncOptions {
        prune: false,
        refresh_profiles: false,
        dry_run: false,
    };
    sync_library(&mut manifest, opts).unwrap();
    manifest.save_atomic(&from.join("library.json")).unwrap();
    fs::write(
        from.join("bots.json"),
        serde_json::json!({ "dir": project }).to_string(),
    )
    .unwrap();
    (tmp, from, to)
}

fn snapshot(root: &Path) -> (String, bool) {
    (
        fs::read_to_string(root.join("library.json")).unwrap(),
        root.join("tools/demo app/package.json").is_file(),
    )
}

#[test]
fn moves_the_folder_updates_the_library_and_leaves_a_working_link() {
    let (_tmp, from, to) = library();
    let report = relocate(&from, &to, false).unwrap();

    assert!(report.library_paths >= 1);
    assert!(report.mentions.contains(&to.join("bots.json")));
    assert!(
        fs::symlink_metadata(&from)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(
        from.join("tools/demo app/package.json").is_file(),
        "old path works"
    );
    let manifest = LibraryManifest::load(&to.join("library.json")).unwrap();
    assert_eq!(Path::new(&manifest.settings.root_dir), to);
    assert!(manifest.validate(&to).is_empty());

    let again = relocate(&from, &to.with_file_name("Third"), false).unwrap_err();
    assert!(again.to_string().contains("already a link"), "{again:#}");
}

#[test]
fn dry_run_reports_without_changing_anything() {
    let (_tmp, from, to) = library();
    let before = snapshot(&from);
    let report = relocate(&from, &to, true).unwrap();
    assert!(report.mentions.contains(&from.join("bots.json")));
    assert_eq!(snapshot(&from), before);
    assert!(!to.exists());
}

#[test]
fn a_failed_step_is_undone() {
    let (_tmp, from, to) = library();
    let before = snapshot(&from);

    let err = relocate_with(&from, &to, false, &|_, _| bail!("no link today")).unwrap_err();
    assert!(format!("{err:#}").contains("was undone"), "{err:#}");
    assert_eq!(snapshot(&from), before);
    assert!(!to.exists());

    // Failure after the link exists: the link must go and the real folder come back.
    let err = relocate_with(&from, &to, false, &|link, target| {
        let made = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command"])
            .arg(format!(
                "New-Item -ItemType Junction -Path '{}' -Target '{}'",
                link.display(),
                target.display()
            ))
            .output()?;
        assert!(made.status.success());
        bail!("stopped after linking")
    })
    .unwrap_err();
    assert!(format!("{err:#}").contains("was undone"), "{err:#}");
    assert!(
        !fs::symlink_metadata(&from)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(snapshot(&from), before);
    assert!(!to.exists());
}

#[test]
fn names_a_program_that_only_has_a_folder_open() {
    let (_tmp, from, to) = library();
    let before = snapshot(&from);
    // Nothing in its command line mentions the folder.
    let mut child = Command::new("ping.exe")
        .args(["-n", "60", "127.0.0.1"])
        .current_dir(from.join("tools"))
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let held = relocate(&from, &to, false);
    child.kill().unwrap();
    child.wait().unwrap();
    let held = held.unwrap_err().to_string();
    let name = format!("PING.EXE (PID {})", child.id()).to_lowercase();
    assert!(held.to_lowercase().contains(&name), "{held}");
    assert_eq!(snapshot(&from), before);
}

#[test]
fn refuses_while_a_program_runs_from_the_folder_or_the_target_exists() {
    let (_tmp, from, to) = library();
    let before = snapshot(&from);
    let script = from.join("tools").join("wait.ps1");
    fs::write(&script, "Start-Sleep -Seconds 60").unwrap();
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .spawn()
        .unwrap();
    let busy = relocate(&from, &to, false);
    child.kill().unwrap();
    child.wait().unwrap();
    let busy = busy.unwrap_err().to_string();
    assert!(busy.contains(&format!("PID {}", child.id())), "{busy}");
    assert_eq!(snapshot(&from), before);

    fs::create_dir(&to).unwrap();
    let taken = relocate(&from, &to, false).unwrap_err().to_string();
    assert!(taken.contains("already exists"), "{taken}");
    let inside = relocate(&from, &from.join("sub"), false).unwrap_err();
    assert!(inside.to_string().contains("inside"), "{inside:#}");
}
