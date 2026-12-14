use czkawka_lite::delete::{find_all_selected_groups, prune_deleted_from_output};
use czkawka_lite::engine::find_duplicates;
use czkawka_lite::model::{ScanConfig, ScanMode};
use czkawka_lite::tidiness::run_tidiness_scan;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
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

    assert_eq!(out.groups.len(), 2, "expected small and large duplicate groups");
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
}

#[test]
fn tidiness_scans_and_keep_one_guard_work() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // Empty folders (including nested empty chain)
    let empty_chain = root.join("empty_parent").join("empty_child");
    fs::create_dir_all(&empty_chain).unwrap();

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
    assert_eq!(ef_out.empty_folders, vec![root.join("empty_parent")]);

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
