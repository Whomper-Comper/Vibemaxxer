use parm::git::collect_diff_report;
use parm::model::MapOptions;
use parm::render::render_map_md;
use parm::scanner::build_repo_map;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn maps_stacks_symbols_and_respects_budget() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(root.join("README.md"), "# Demo\n").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub struct Widget {\n    pub id: u32,\n}\npub fn build_widget() -> Widget { Widget { id: 1 } }\n",
    )
    .unwrap();
    fs::write(
        root.join("src/helper.ts"),
        "export async function loadData(id: string) {\n  return id;\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/tool.py"),
        "def run_check(path):\n    return True\n\ndef _private():\n    pass\n",
    )
    .unwrap();
    // Should be ignored in fallback walk
    fs::create_dir_all(root.join("target/debug")).unwrap();
    fs::write(root.join("target/debug/ignored.bin"), "junk").unwrap();

    let map = build_repo_map(root, &MapOptions::default()).unwrap();
    assert!(map.stacks.contains(&"rust".to_string()));
    assert!(map.key_docs.contains(&"README.md".to_string()));
    assert!(
        !map.tree_lines.iter().any(|l| l.contains("ignored.bin")),
        "target/debug must not appear in tree"
    );

    let rs = map.symbols.iter().find(|f| f.path == "src/lib.rs").unwrap();
    assert!(rs.symbols.iter().any(|s| s.signature.contains("pub struct Widget")));
    assert!(rs.symbols.iter().any(|s| s.signature.contains("pub fn build_widget")));

    let ts = map.symbols.iter().find(|f| f.path == "src/helper.ts").unwrap();
    assert!(ts.symbols.iter().any(|s| s.signature.contains("export async function loadData")));

    let py = map.symbols.iter().find(|f| f.path == "src/tool.py").unwrap();
    assert!(py.symbols.iter().any(|s| s.signature.contains("def run_check")));
    assert!(!py.symbols.iter().any(|s| s.signature.contains("_private")));

    let md = render_map_md(&map, 20);
    assert!(md.lines().count() <= 20);
}

#[test]
fn git_diff_and_gitignore_are_respected() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "init", "-b", "main"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "config", "user.name", "Test"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "config", "user.email", "testuser@users.noreply.github.com"]).status().unwrap().success());

    fs::write(root.join(".gitignore"), "ignored_dir/\n").unwrap();
    fs::write(root.join("README.md"), "# Initial\n").unwrap();
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "add", "-A"]).status().unwrap().success());
    assert!(Command::new("git").args(["-C", root.to_str().unwrap(), "commit", "-m", "chore: init"]).status().unwrap().success());

    fs::create_dir_all(root.join("ignored_dir")).unwrap();
    fs::write(root.join("ignored_dir/secret.txt"), "skip me").unwrap();
    fs::write(root.join("README.md"), "# Updated\n").unwrap();
    fs::write(root.join("new.txt"), "hello\n").unwrap();

    let map = build_repo_map(root, &MapOptions::default()).unwrap();
    assert!(!map.tree_lines.iter().any(|l| l.contains("secret.txt")));
    assert_eq!(map.git.as_ref().unwrap().branch, "main");
    assert_eq!(map.git.as_ref().unwrap().changed_count, 1);
    assert_eq!(map.git.as_ref().unwrap().untracked_count, 1);

    let diff = collect_diff_report(root);
    assert!(diff.is_git_repo);
    assert_eq!(diff.unstaged.len(), 1);
    assert_eq!(diff.untracked, vec!["new.txt"]);
}
