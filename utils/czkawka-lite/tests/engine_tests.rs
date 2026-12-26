use czkawka_lite::delete::{
    DeleteAction, execute_delete, find_all_selected_groups, prune_deleted_from_output,
};
use czkawka_lite::engine::find_duplicates;
use czkawka_lite::filters::{
    is_temp_or_bak_file, normalize_root_dirs, safe_guard_reason, should_exclude_dir,
    should_exclude_file, strip_verbatim_prefix,
};
use czkawka_lite::model::{
    ScanConfig, ScanMode, ScanProgress, ScanStage, format_bytes, format_timestamp,
};
use czkawka_lite::tidiness::run_tidiness_scan;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use tempfile::tempdir;

#[test]
fn detects_small_and_large_duplicates_and_rejects_middle_mismatch() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // 1. Small exact duplicates (<= 8 KiB single-pass fast path)
    let small_a = root.join("small_a.bin");
    let small_b = root.join("sub").join("small_b.bin");
    let small_diff = root.join("small_diff.bin");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(&small_a, vec![0xAA; 1024]).unwrap();
    fs::write(&small_b, vec![0xAA; 1024]).unwrap();
    fs::write(&small_diff, vec![0xBB; 1024]).unwrap();

    // 2. Large duplicates (> 8 KiB: tests 4 KiB head+tail prehash + full BLAKE3)
    // Plus a deceptive file with identical 4 KiB head & tail but 1 byte different in the middle.
    let mut base = vec![0x11u8; 32 * 1024];
    base[16 * 1024] = 0x22;
    let mut middle_mismatch = base.clone();
    middle_mismatch[16 * 1024] = 0x99;

    let large_a = root.join("large_a.bin");
    let large_b = root.join("sub").join("large_b.bin");
    let large_trap = root.join("large_trap.bin");
    fs::write(&large_a, &base).unwrap();
    fs::write(&large_b, &base).unwrap();
    fs::write(&large_trap, &middle_mismatch).unwrap();

    let cfg = ScanConfig {
        dirs: vec![root.to_path_buf(), root.join("sub")], // nested root test
        min_size_bytes: 512,
        ..ScanConfig::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let out = find_duplicates(&cfg, &cancel, None);

    assert_eq!(
        out.groups.len(),
        2,
        "expected small and large duplicate groups"
    );
    assert_eq!(out.total_duplicate_extra_files(), 2);
    assert_eq!(out.total_wasted_bytes(), 32 * 1024 + 1024);

    // Sorted by wasted_bytes desc -> large group first
    assert_eq!(out.groups[0].size, 32 * 1024);
    assert_eq!(out.groups[0].files.len(), 2);
    assert!(out.groups[0].files.iter().all(|f| f.path != large_trap));

    assert_eq!(out.groups[1].size, 1024);
    assert_eq!(out.groups[1].files.len(), 2);
    assert!(out.groups[1].files.iter().all(|f| f.path != small_diff));
}

#[test]
fn deduplicates_hardlinks_and_respects_excludes_and_safe_guard() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Hardlink pair should NOT be flagged when skip_hardlinks = true
    let orig = root.join("hard_orig.bin");
    let link = root.join("hard_link.bin");
    fs::write(&orig, vec![0x55; 16 * 1024]).unwrap();
    fs::hard_link(&orig, &link).unwrap();

    // Excluded node_modules duplicate pair should be ignored
    let nm = root.join("node_modules");
    fs::create_dir_all(&nm).unwrap();
    fs::write(nm.join("dup1.bin"), vec![0x77; 16 * 1024]).unwrap();
    fs::write(nm.join("dup2.bin"), vec![0x77; 16 * 1024]).unwrap();

    // Safe-guarded Unity _Data/*.resS pair should be protected
    let unity = root.join("Game_Data");
    fs::create_dir_all(&unity).unwrap();
    fs::write(unity.join("level0.resS"), vec![0x88; 16 * 1024]).unwrap();
    fs::write(unity.join("level1.resS"), vec![0x88; 16 * 1024]).unwrap();

    let cfg = ScanConfig {
        dirs: vec![root.to_path_buf()],
        min_size_bytes: 1024,
        ..ScanConfig::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let out = find_duplicates(&cfg, &cancel, None);

    assert!(out.groups.is_empty());
    assert_eq!(out.stats.skipped_hardlinks, 1);
    assert!(out.stats.skipped_excluded >= 1);
    assert_eq!(out.stats.skipped_protected, 2);

    // When skip_hardlinks = false, hardlink pair IS reported
    let cfg_inc = ScanConfig {
        dirs: vec![root.to_path_buf()],
        min_size_bytes: 1024,
        skip_hardlinks: false,
        ..ScanConfig::default()
    };
    let out_inc = find_duplicates(&cfg_inc, &cancel, None);
    assert_eq!(out_inc.groups.len(), 1);
    assert_eq!(out_inc.groups[0].files.len(), 2);
}

#[test]
fn tidiness_scans_and_keep_one_guard_work() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Empty folders (including nested empty chain)
    let empty_chain = root.join("empty_parent").join("empty_child");
    fs::create_dir_all(&empty_chain).unwrap();

    // Partially non-empty parent with one real file and one empty child -> only child reported
    let mixed = root.join("mixed_parent");
    fs::create_dir_all(mixed.join("only_empty_sub")).unwrap();
    fs::write(mixed.join("real.txt"), b"data").unwrap();

    // Non-empty folder with a sentinel .libraryignore (safe-guarded from EmptyFiles)
    let proj = root.join("proj");
    fs::create_dir_all(&proj).unwrap();
    fs::write(proj.join(".libraryignore"), b"").unwrap();
    let zero_stub = root.join("stray_zero.txt");
    fs::write(&zero_stub, b"").unwrap();

    // Temp .bak vs protected My Games/*.bak
    let stale_bak = root.join("config.json.pre-v3.bak");
    fs::write(&stale_bak, b"{}").unwrap();
    let my_games = root.join("My Games").join("Terraria");
    fs::create_dir_all(&my_games).unwrap();
    fs::write(my_games.join("world.wld.bak"), b"savebackup").unwrap();

    let cfg = ScanConfig {
        dirs: vec![root.to_path_buf()],
        ..ScanConfig::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));

    let ef_out = run_tidiness_scan(ScanMode::EmptyFolders, &cfg, &cancel, None);
    assert_eq!(
        ef_out.empty_folders,
        vec![root.join("empty_parent"), mixed.join("only_empty_sub")]
    );

    let z_out = run_tidiness_scan(ScanMode::EmptyFiles, &cfg, &cancel, None);
    assert_eq!(z_out.empty_files.len(), 1);
    assert_eq!(z_out.empty_files[0].path, zero_stub);

    let t_out = run_tidiness_scan(ScanMode::TempFiles, &cfg, &cancel, None);
    assert_eq!(t_out.temp_files.len(), 1);
    assert_eq!(t_out.temp_files[0].path, stale_bak);

    // Keep-One guard check on duplicate groups
    let d1 = root.join("d1.bin");
    let d2 = root.join("d2.bin");
    fs::write(&d1, vec![0x33; 10 * 1024]).unwrap();
    fs::write(&d2, vec![0x33; 10 * 1024]).unwrap();
    let mut dup_out = find_duplicates(&cfg, &cancel, None);
    assert_eq!(dup_out.groups.len(), 1);

    let mut sel: HashSet<PathBuf> = [d1.clone(), d2.clone()].into_iter().collect();
    assert_eq!(find_all_selected_groups(&dup_out.groups, &sel).len(), 1);

    sel.remove(&d1);
    assert!(find_all_selected_groups(&dup_out.groups, &sel).is_empty());
    prune_deleted_from_output(&mut dup_out, &sel);
    assert!(dup_out.groups.is_empty());
}

#[test]
fn filters_wildcards_safe_guard_temp_and_root_normalization() {
    let cfg = ScanConfig {
        exclude_patterns: vec![
            "*.log".to_string(),
            "cache_?".to_string(),
            "sub/ignore_me".to_string(),
            "vendor".to_string(),
        ],
        use_default_excludes: true,
        ..ScanConfig::default()
    };

    assert!(should_exclude_dir(Path::new(r"C:\repo\node_modules"), &cfg));
    assert!(should_exclude_dir(Path::new(r"C:\repo\vendor"), &cfg));
    assert!(should_exclude_dir(
        Path::new(r"C:\repo\sub\ignore_me"),
        &cfg
    ));
    assert!(should_exclude_dir(Path::new(r"C:\repo\cache_1"), &cfg));
    assert!(!should_exclude_dir(Path::new(r"C:\repo\cache_10"), &cfg));
    assert!(should_exclude_file(Path::new(r"C:\repo\debug.LOG"), &cfg));
    assert!(!should_exclude_file(Path::new(r"C:\repo\main.rs"), &cfg));

    // Safe guards
    assert!(safe_guard_reason(Path::new(".gitkeep"), false).is_some());
    assert!(safe_guard_reason(Path::new("__init__.py"), false).is_some());
    assert!(safe_guard_reason(Path::new("mscordaccore_amd64.dll"), false).is_some());
    assert!(safe_guard_reason(Path::new(r"C:\Game_Data\shared.resS"), false).is_some());
    assert!(safe_guard_reason(Path::new(r"C:\Docs\My Games\App\slot.bak"), false).is_some());
    assert!(safe_guard_reason(Path::new(".gitkeep"), true).is_none());
    assert!(safe_guard_reason(Path::new(r"C:\tmp\regular.txt"), false).is_none());

    // Temp / .bak matching
    assert!(is_temp_or_bak_file(Path::new("~$WordDoc.docx")));
    assert!(is_temp_or_bak_file(Path::new(".lock_99")));
    assert!(is_temp_or_bak_file(Path::new("crash.dmp")));
    assert!(is_temp_or_bak_file(Path::new("scratch.TMP")));
    assert!(is_temp_or_bak_file(Path::new("scratch.temp")));
    assert!(!is_temp_or_bak_file(Path::new("readme.md")));

    // Windows verbatim prefix stripping
    #[cfg(windows)]
    {
        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(r"\\?\C:\Temp\demo")),
            PathBuf::from(r"C:\Temp\demo")
        );
        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(r"\\?\UNC\server\share\file")),
            PathBuf::from(r"\\server\share\file")
        );
    }

    // Root normalization collapses nested/duplicate dirs and skips non-existent dirs
    let dir = tempdir().unwrap();
    let sub = dir.path().join("child");
    fs::create_dir_all(&sub).unwrap();
    let roots = normalize_root_dirs(&[
        sub.clone(),
        dir.path().to_path_buf(),
        dir.path().to_path_buf(),
        dir.path().join("missing"),
    ]);
    assert_eq!(roots.len(), 1);
}

#[test]
fn engine_boundary_8kib_progress_cancellation_and_formatting() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Exact 8192-byte duplicates (single-pass prehash boundary)
    let b8k = vec![0x42u8; 8192];
    fs::write(root.join("exact_8k_a.bin"), &b8k).unwrap();
    fs::write(root.join("exact_8k_b.bin"), &b8k).unwrap();

    // 8193-byte pair with identical first 4096 and last 4096 bytes, differing at byte 4096!
    let mut b8k1_a = vec![0x55u8; 8193];
    let mut b8k1_b = vec![0x55u8; 8193];
    b8k1_a[4096] = 0x01;
    b8k1_b[4096] = 0x02;
    fs::write(root.join("edge_8k1_a.bin"), &b8k1_a).unwrap();
    fs::write(root.join("edge_8k1_b.bin"), &b8k1_b).unwrap();

    let cfg = ScanConfig {
        dirs: vec![root.to_path_buf()],
        min_size_bytes: 8192,
        ..ScanConfig::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<ScanProgress>();
    let out = find_duplicates(&cfg, &cancel, Some(&tx));
    drop(tx);

    // Only the exact 8192-byte pair should match; the 8193-byte single-middle-byte pair must NOT match
    assert_eq!(out.groups.len(), 1);
    assert_eq!(out.groups[0].size, 8192);

    let events: Vec<ScanProgress> = rx.iter().collect();
    assert!(events.iter().any(|e| e.stage == ScanStage::Done));
    for ev in &events {
        let f = ev.fraction();
        assert!((0.0..=1.0).contains(&f));
    }

    // Pre-cancelled scan exits cleanly with no groups
    let pre_cancel = Arc::new(AtomicBool::new(true));
    let cancelled = find_duplicates(&cfg, &pre_cancel, None);
    assert!(cancelled.groups.is_empty());

    // Model format helpers
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(2048), "2.0 KiB");
    assert_eq!(format_bytes(2 * 1024 * 1024), "2.00 MiB");
    assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GiB");
    assert!(!format_timestamp(1_700_000_000).is_empty());
}

#[test]
fn permanent_delete_handles_files_dirs_missing_and_pruning_3_file_group() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // 3 identical files
    let f1 = root.join("a.bin");
    let f2 = root.join("b.bin");
    let f3 = root.join("c.bin");
    for f in [&f1, &f2, &f3] {
        fs::write(f, vec![0xCC; 10 * 1024]).unwrap();
    }
    let empty_dir = root.join("empty_to_remove");
    fs::create_dir_all(&empty_dir).unwrap();

    // Empty slice is a no-op
    let noop = execute_delete(&[], ScanMode::Duplicates, DeleteAction::Permanent);
    assert!(noop.deleted.is_empty() && noop.failed.is_empty());

    let cfg = ScanConfig {
        dirs: vec![root.to_path_buf()],
        ..ScanConfig::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let mut out = find_duplicates(&cfg, &cancel, None);
    assert_eq!(out.groups.len(), 1);
    assert_eq!(out.groups[0].files.len(), 3);
    assert_eq!(out.groups[0].wasted_bytes, 20 * 1024);

    // Delete 1 file + 1 missing file
    let missing = root.join("missing.bin");
    let del_res = execute_delete(
        &[f1.clone(), missing.clone()],
        ScanMode::Duplicates,
        DeleteAction::Permanent,
    );
    assert_eq!(del_res.deleted, vec![f1.clone()]);
    assert_eq!(del_res.failed.len(), 1);
    assert_eq!(del_res.failed[0].0, missing);
    assert_eq!(del_res.bytes_reclaimed, 10 * 1024);
    assert!(!f1.exists());

    // Prune deleted file from output -> 2 files remain, wasted_bytes updates to 10 KiB
    let deleted_set: HashSet<PathBuf> = del_res.deleted.into_iter().collect();
    prune_deleted_from_output(&mut out, &deleted_set);
    assert_eq!(out.groups.len(), 1);
    assert_eq!(out.groups[0].files.len(), 2);
    assert_eq!(out.groups[0].wasted_bytes, 10 * 1024);

    // Permanently delete empty directory
    let dir_res = execute_delete(
        std::slice::from_ref(&empty_dir),
        ScanMode::EmptyFolders,
        DeleteAction::Permanent,
    );
    assert_eq!(dir_res.deleted, vec![empty_dir.clone()]);
    assert!(!empty_dir.exists());
}

#[test]
fn czkawka_lite_cli_scans_read_only_json_and_human_reports() {
    let exe = env!("CARGO_BIN_EXE_czkawka-lite-cli");
    let dir = tempdir().unwrap();
    let root = dir.path();

    let d1 = root.join("copy1.bin");
    let d2 = root.join("copy2.bin");
    fs::write(&d1, vec![0x99; 4096]).unwrap();
    fs::write(&d2, vec![0x99; 4096]).unwrap();
    fs::create_dir_all(root.join("vacant")).unwrap();
    fs::write(root.join("zero.txt"), b"").unwrap();
    fs::write(root.join("old.bak"), b"backup").unwrap();

    // 1. scan dup --json --out
    let out_file = root.join("report.json");
    let dup = Command::new(exe)
        .args([
            "scan",
            "dup",
            "--dir",
            root.to_str().unwrap(),
            "--min-size",
            "1024",
            "--json",
            "--out",
            out_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(dup.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&dup.stdout).unwrap();
    assert_eq!(parsed["groups"].as_array().unwrap().len(), 1);
    assert!(out_file.is_file());
    // Strictly read-only: duplicates still exist on disk
    assert!(d1.is_file() && d2.is_file());

    // 2. scan empty-folders, empty-files, temp (human reports)
    for (mode, expected_hdr) in [
        ("empty-folders", "EMPTY FOLDERS report"),
        ("empty-files", "EMPTY FILES report"),
        ("temp", "TEMP / .BAK report"),
    ] {
        let res = Command::new(exe)
            .args(["scan", mode, "--dir", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(res.status.success(), "mode {mode} failed");
        let txt = String::from_utf8_lossy(&res.stdout);
        assert!(txt.contains(expected_hdr), "missing header in {txt}");
    }
}
