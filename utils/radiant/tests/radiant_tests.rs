use radiant::map::git::collect_diff_report;
use radiant::map::model::{FileSymbols, MapOptions, RepoMap, SymbolEntry};
use radiant::map::render::render_map_md;
use radiant::map::scanner::build_repo_map;
use radiant::trail::render::{collect_trail, render_handoff_markdown};
use radiant::watch::model::WatchOptions;
use radiant::watch::scan::watch_repos;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn git(cwd: &std::path::Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

#[test]
fn maps_stacks_symbols_and_respects_budget_and_line_caps() {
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
    fs::create_dir_all(root.join("target/debug")).unwrap();
    fs::write(root.join("target/debug/ignored.bin"), "junk").unwrap();

    let map = build_repo_map(root, &MapOptions::default()).unwrap();
    assert!(map.stacks.contains(&"rust".to_string()));
    assert!(map.key_docs.contains(&"README.md".to_string()));
    assert!(!map.tree_lines.iter().any(|l| l.contains("ignored.bin")));

    let rs = map.symbols.iter().find(|f| f.path == "src/lib.rs").unwrap();
    assert!(
        rs.symbols
            .iter()
            .any(|s| s.signature.contains("pub struct Widget"))
    );
    assert!(
        rs.symbols
            .iter()
            .any(|s| s.signature.contains("pub fn build_widget"))
    );

    let ts = map
        .symbols
        .iter()
        .find(|f| f.path == "src/helper.ts")
        .unwrap();
    assert!(
        ts.symbols
            .iter()
            .any(|s| s.signature.contains("export async function loadData"))
    );

    let py = map
        .symbols
        .iter()
        .find(|f| f.path == "src/tool.py")
        .unwrap();
    assert!(
        py.symbols
            .iter()
            .any(|s| s.signature.contains("def run_check"))
    );
    assert!(!py.symbols.iter().any(|s| s.signature.contains("_private")));

    let md = render_map_md(&map, 20);
    assert!(md.lines().count() <= 20);

    // Verify large key_docs / entrypoints / long symbol lines stay capped for token safety
    let synthetic = RepoMap {
        root: "C:/demo".to_string(),
        total_files: 100,
        stacks: vec!["rust".to_string()],
        key_docs: (0..20).map(|i| format!("pkg{i}/README.md")).collect(),
        entrypoints: (0..15).map(|i| format!("pkg{i}/src/main.rs")).collect(),
        tree_lines: vec!["src/".to_string()],
        symbols: vec![FileSymbols {
            path: "src/very_long_module_name.rs".to_string(),
            symbols: (0..5)
                .map(|i| SymbolEntry {
                    line: i + 1,
                    kind: "fn".to_string(),
                    signature: format!(
                        "pub fn super_verbose_signature_{i}(arg_a: String, arg_b: Vec<u8>) -> Result<()>"
                    ),
                })
                .collect(),
        }],
        git: None,
    };
    let rendered = render_map_md(&synthetic, 60);
    assert!(
        rendered.contains("(+12 more)"),
        "key_docs should cap at 8 inline items"
    );
    assert!(
        rendered.contains("(+7 more)"),
        "entrypoints should cap at 8 inline items"
    );
    for line in rendered.lines() {
        if line.starts_with("- **src/") {
            assert!(
                line.chars().count() <= 140,
                "symbol line exceeded 140 chars: {line}"
            );
        }
    }
}

#[test]
fn git_diff_and_gitignore_are_respected() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.name", "Test"]);
    git(
        root,
        &["config", "user.email", "testuser@users.noreply.github.com"],
    );

    fs::write(root.join(".gitignore"), "ignored_dir/\n").unwrap();
    fs::write(root.join("README.md"), "# Initial\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "chore: init"]);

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

#[test]
fn watch_detects_clean_ahead_dirty_and_non_noreply_email_without_leaking_email() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    let remote = root.join("remote.git");
    let clean = root.join("repos/repo-clean");
    let ahead = root.join("repos/repo-ahead");
    let dirty = root.join("repos/repo-dirty");
    fs::create_dir_all(&remote).unwrap();
    fs::create_dir_all(&clean).unwrap();
    fs::create_dir_all(&ahead).unwrap();
    fs::create_dir_all(&dirty).unwrap();

    git(&remote, &["init", "--bare"]);

    for (repo, email) in [
        (&clean, "testuser@users.noreply.github.com"),
        (&ahead, "testuser@users.noreply.github.com"),
        (&dirty, "leak-canary@example.com"),
    ] {
        git(repo, &["init", "-b", "main"]);
        git(repo, &["config", "user.name", "Test"]);
        git(repo, &["config", "user.email", email]);
        fs::write(repo.join("README.md"), "# Demo\n").unwrap();
        git(repo, &["add", "-A"]);
        git(repo, &["commit", "-m", "init"]);
    }

    git(
        &clean,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&clean, &["push", "-u", "origin", "main"]);

    git(
        &ahead,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&ahead, &["fetch", "origin"]);
    git(&ahead, &["branch", "--set-upstream-to=origin/main", "main"]);
    fs::write(ahead.join("a.txt"), "ahead\n").unwrap();
    git(&ahead, &["add", "-A"]);
    git(&ahead, &["commit", "-m", "feat: unpushed"]);

    fs::write(dirty.join("untracked.txt"), "wip\n").unwrap();

    let report = watch_repos(&WatchOptions {
        roots: vec![root.join("repos")],
        library_json: None,
        use_default_roots: false,
        with_sizes: false,
    });
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("leak-canary@example.com"));

    assert_eq!(report.total_repos, 3);
    assert_eq!(report.attention_count, 2);

    let r_clean = report
        .repos
        .iter()
        .find(|r| r.name == "repo-clean")
        .unwrap();
    assert!(!r_clean.attention);

    let r_ahead = report
        .repos
        .iter()
        .find(|r| r.name == "repo-ahead")
        .unwrap();
    assert!(r_ahead.attention);
    assert!(r_ahead.ahead >= 1);

    let r_dirty = report
        .repos
        .iter()
        .find(|r| r.name == "repo-dirty")
        .unwrap();
    assert!(r_dirty.attention);
    assert_eq!(r_dirty.untracked_count, 1);
    assert!(!r_dirty.email_noreply_ok);
}

#[test]
fn trail_gathers_todo_markers_and_triages_tier_a_and_tier_b() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.name", "Test"]);
    git(
        root,
        &["config", "user.email", "testuser@users.noreply.github.com"],
    );

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "chore: init"]);

    fs::write(
        root.join("src/main.rs"),
        "fn main() {\n    // TODO: wire CLI\n}\n",
    )
    .unwrap();
    fs::write(root.join("tmp_probe.log"), "temp log\n").unwrap();
    fs::write(root.join("config.bak"), "old config\n").unwrap();

    let trail = collect_trail(root, false).unwrap();
    assert!(trail.is_git_repo);
    assert_eq!(trail.markers.len(), 1);
    assert_eq!(trail.markers[0].tag, "TODO");
    assert_eq!(trail.markers[0].path, "src/main.rs");
    assert!(
        trail
            .triage
            .safe_temp
            .iter()
            .any(|e| e.path == "tmp_probe.log")
    );
    assert!(
        trail
            .triage
            .delete_request
            .iter()
            .any(|e| e.path == "config.bak")
    );

    let md = render_handoff_markdown(&trail);
    assert!(md.contains("## Open Breadcrumbs"));
    assert!(md.contains("## Delete-Request"));
    assert!(md.contains("config.bak"));
}
