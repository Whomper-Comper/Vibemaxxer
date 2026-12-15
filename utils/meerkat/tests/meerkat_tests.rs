use meerkat::model::WatchOptions;
use meerkat::watch::watch_repos;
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
fn detects_clean_ahead_dirty_and_non_noreply_email_without_leaking_email() {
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

    // Push clean repo so it's 0 ahead and clean
    git(&clean, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&clean, &["push", "-u", "origin", "main"]);

    // Ahead repo gets an unpushed commit
    git(&ahead, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&ahead, &["fetch", "origin"]);
    git(&ahead, &["branch", "--set-upstream-to=origin/main", "main"]);
    fs::write(ahead.join("a.txt"), "ahead\n").unwrap();
    git(&ahead, &["add", "-A"]);
    git(&ahead, &["commit", "-m", "feat: unpushed"]);

    // Dirty repo gets an uncommitted file
    fs::write(dirty.join("untracked.txt"), "wip\n").unwrap();

    let report = watch_repos(&WatchOptions {
        roots: vec![root.join("repos")],
        library_json: None,
        use_default_roots: false,
        with_sizes: false,
    });
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("leak-canary@example.com"), "Meerkat must never leak personal email");

    assert_eq!(report.total_repos, 3);
    assert_eq!(report.attention_count, 2);

    let r_clean = report.repos.iter().find(|r| r.name == "repo-clean").unwrap();
    assert!(!r_clean.attention);

    let r_ahead = report.repos.iter().find(|r| r.name == "repo-ahead").unwrap();
    assert!(r_ahead.attention);
    assert!(r_ahead.ahead >= 1);

    let r_dirty = report.repos.iter().find(|r| r.name == "repo-dirty").unwrap();
    assert!(r_dirty.attention);
    assert_eq!(r_dirty.untracked_count, 1);
    assert!(!r_dirty.email_noreply_ok);
}
