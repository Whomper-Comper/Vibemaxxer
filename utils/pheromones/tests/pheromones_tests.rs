use pheromones::render::{collect_trail, render_handoff_markdown};
use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn gathers_todo_markers_and_triages_tier_a_and_tier_b() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "init", "-b", "main"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "config", "user.name", "Test"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "config", "user.email", "testuser@users.noreply.github.com"]).status().unwrap().success());

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "add", "-A"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "commit", "-m", "chore: init"]).status().unwrap().success());

    // Modified file with a new TODO marker
    fs::write(root.join("src/main.rs"), "fn main() {\n    // TODO: wire CLI\n}\n").unwrap();
    // Tier A safe temp + Tier B Delete-Request backup
    fs::write(root.join("tmp_probe.log"), "temp log\n").unwrap();
    fs::write(root.join("config.bak"), "old config\n").unwrap();

    let trail = collect_trail(root, false).unwrap();
    assert!(trail.is_git_repo);
    assert_eq!(trail.markers.len(), 1);
    assert_eq!(trail.markers[0].tag, "TODO");
    assert_eq!(trail.markers[0].path, "src/main.rs");
    assert!(trail.triage.safe_temp.iter().any(|e| e.path == "tmp_probe.log"));
    assert!(trail.triage.delete_request.iter().any(|e| e.path == "config.bak"));

    let md = render_handoff_markdown(&trail);
    assert!(md.contains("## Open Breadcrumbs"));
    assert!(md.contains("## Delete-Request"));
    assert!(md.contains("config.bak"));
}
