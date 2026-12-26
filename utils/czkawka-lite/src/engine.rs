//! Cut-down pure-Rust duplicate file finder engine adapted from Czkawka 12.0.2
//! (`qarmin/czkawka`, `czkawka_core/src/tools/duplicate`, MIT License).
//!
//! Pipeline:
//! 1. Walk directories (skipping Windows junctions/symlinks + default exclusions)
//! 2. Group by exact file size (`>= min_size_bytes`), drop unique sizes
//! 3. Deduplicate physical NTFS hardlinks (`file-id`) / Unix inodes
//! 4. Parallel 4 KiB head+tail BLAKE3 prehash using a 2 MiB thread-local buffer
//! 5. Parallel full-file BLAKE3 hash (reusing prehash directly for files <= 8 KiB)

use crate::filters::{
    is_reparse_or_symlink, normalize_root_dirs, safe_guard_reason, should_exclude_dir,
    should_exclude_file,
};
use crate::model::{
    DuplicateGroup, FileRecord, ScanConfig, ScanMode, ScanOutput, ScanProgress, ScanStage,
    system_time_to_unix,
};
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::Instant;

/// Matches Czkawka's 4 KiB head + 4 KiB tail partial prehash window.
pub const PREHASHING_BUFFER_SIZE: u64 = 4 * 1024;
/// Matches Czkawka's 2 MiB per-worker thread-local I/O buffer.
pub const THREAD_BUFFER_SIZE: usize = 2 * 1024 * 1024;

thread_local! {
    static THREAD_BUFFER: RefCell<Vec<u8>> = RefCell::new(vec![0u8; THREAD_BUFFER_SIZE]);
}

pub fn find_duplicates(
    config: &ScanConfig,
    cancel: &Arc<AtomicBool>,
    progress: Option<&Sender<ScanProgress>>,
) -> ScanOutput {
    let started = Instant::now();
    let mut output = ScanOutput::empty(ScanMode::Duplicates);
    let roots = normalize_root_dirs(&config.dirs);
    if roots.is_empty() {
        output.stats.duration_ms = started.elapsed().as_millis() as u64;
        emit_progress(
            progress,
            ScanStage::Done,
            0,
            0,
            0,
            0,
            "No valid directories selected.",
        );
        return output;
    }

    // Stage 1: Directory traversal & size bucketing
    let mut by_size: BTreeMap<u64, Vec<FileRecord>> = BTreeMap::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = roots.into_iter().rev().collect();
    let mut last_emit = Instant::now();

    emit_progress(
        progress,
        ScanStage::Walking,
        0,
        0,
        0,
        0,
        "Walking directories...",
    );

    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return cancelled_output(output, started);
        }
        output.stats.dirs_visited += 1;

        let entries = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) => {
                output.stats.errors.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };

        for entry_res in entries {
            if cancel.load(Ordering::Relaxed) {
                return cancelled_output(output, started);
            }
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };

            if config.skip_reparse_points && is_reparse_or_symlink(&meta) {
                output.stats.skipped_excluded += 1;
                continue;
            }

            if meta.is_dir() {
                if should_exclude_dir(&path, config) {
                    output.stats.skipped_excluded += 1;
                    continue;
                }
                stack.push(path);
                continue;
            }

            if !meta.is_file() {
                continue;
            }

            let size = meta.len();
            if size < config.min_size_bytes {
                continue;
            }
            if should_exclude_file(&path, config) {
                output.stats.skipped_excluded += 1;
                continue;
            }
            if config.use_safe_guard && safe_guard_reason(&path, false).is_some() {
                output.stats.skipped_protected += 1;
                continue;
            }

            let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen_paths.insert(canon) {
                continue;
            }

            output.stats.files_visited += 1;
            let modified_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
            by_size.entry(size).or_default().push(FileRecord {
                path,
                size,
                modified_unix,
                hash: String::new(),
            });

            if last_emit.elapsed().as_millis() >= 120 {
                emit_progress(
                    progress,
                    ScanStage::Walking,
                    output.stats.files_visited,
                    0,
                    0,
                    0,
                    format!("Scanned {} files...", output.stats.files_visited),
                );
                last_emit = Instant::now();
            }
        }
    }

    // Retain only sizes with at least 2 candidate files
    by_size.retain(|_, list| list.len() >= 2);
    if by_size.is_empty() {
        output.stats.duration_ms = started.elapsed().as_millis() as u64;
        emit_progress(
            progress,
            ScanStage::Done,
            0,
            0,
            0,
            0,
            "No duplicates found.",
        );
        return output;
    }

    // Stage 2: Hardlink deduplication
    if config.skip_hardlinks {
        emit_progress(
            progress,
            ScanStage::FilteringHardlinks,
            0,
            by_size.len(),
            0,
            0,
            "Filtering NTFS hardlinks...",
        );
        let mut hardlink_skipped = 0usize;
        for list in by_size.values_mut() {
            let before = list.len();
            *list = filter_hard_links(std::mem::take(list));
            hardlink_skipped += before.saturating_sub(list.len());
        }
        output.stats.skipped_hardlinks = hardlink_skipped;
        by_size.retain(|_, list| list.len() >= 2);
    }

    if cancel.load(Ordering::Relaxed) {
        return cancelled_output(output, started);
    }
    if by_size.is_empty() {
        output.stats.duration_ms = started.elapsed().as_millis() as u64;
        emit_progress(
            progress,
            ScanStage::Done,
            0,
            0,
            0,
            0,
            "No duplicates found.",
        );
        return output;
    }

    // Stage 3: Parallel 4 KiB head + 4 KiB tail prehash
    let prehash_candidates: Vec<FileRecord> = by_size.into_values().flatten().collect();
    let total_prehash_files = prehash_candidates.len();
    let total_prehash_bytes: u64 = prehash_candidates
        .iter()
        .map(|f| f.size.min(2 * PREHASHING_BUFFER_SIZE))
        .sum();
    let done_files = Arc::new(AtomicUsize::new(0));
    let done_bytes = Arc::new(AtomicU64::new(0));

    emit_progress(
        progress,
        ScanStage::Prehashing,
        0,
        total_prehash_files,
        0,
        total_prehash_bytes,
        format!("Prehashing {total_prehash_files} candidate files..."),
    );

    let prehash_results: Vec<Result<FileRecord, String>> = prehash_candidates
        .into_par_iter()
        .map(|mut rec| {
            if cancel.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            let digest = THREAD_BUFFER.with(|cell| {
                let mut buf = cell.borrow_mut();
                compute_prehash(&mut buf, &rec, &done_bytes)
            });
            let cur = done_files.fetch_add(1, Ordering::Relaxed) + 1;
            if cur.is_multiple_of(64) {
                emit_progress(
                    progress,
                    ScanStage::Prehashing,
                    cur,
                    total_prehash_files,
                    done_bytes.load(Ordering::Relaxed),
                    total_prehash_bytes,
                    format!("Prehashed {cur}/{total_prehash_files} files..."),
                );
            }
            match digest {
                Ok(h) => {
                    rec.hash = h;
                    Ok(rec)
                }
                Err(e) => Err(e),
            }
        })
        .collect();

    if cancel.load(Ordering::Relaxed) {
        return cancelled_output(output, started);
    }

    let mut by_prehash: BTreeMap<(u64, String), Vec<FileRecord>> = BTreeMap::new();
    for res in prehash_results {
        match res {
            Ok(rec) => {
                by_prehash
                    .entry((rec.size, rec.hash.clone()))
                    .or_default()
                    .push(rec);
            }
            Err(e) if !e.is_empty() => output.stats.errors.push(e),
            Err(_) => {}
        }
    }
    by_prehash.retain(|_, list| list.len() >= 2);

    if by_prehash.is_empty() {
        output.stats.duration_ms = started.elapsed().as_millis() as u64;
        emit_progress(
            progress,
            ScanStage::Done,
            0,
            0,
            0,
            0,
            "No duplicates found.",
        );
        return output;
    }

    // Stage 4: Full BLAKE3 hashing (reuse prehash directly when size <= 8 KiB)
    let mut final_groups_map: BTreeMap<(u64, String), Vec<FileRecord>> = BTreeMap::new();
    let mut full_hash_candidates: Vec<FileRecord> = Vec::new();

    for ((size, prehash), list) in by_prehash {
        if size <= 2 * PREHASHING_BUFFER_SIZE {
            // Single-pass prehash already hashed every byte of the file with BLAKE3
            final_groups_map.insert((size, prehash), list);
        } else {
            full_hash_candidates.extend(list);
        }
    }

    if !full_hash_candidates.is_empty() {
        let total_full_files = full_hash_candidates.len();
        let total_full_bytes: u64 = full_hash_candidates.iter().map(|f| f.size).sum();
        let full_done_files = Arc::new(AtomicUsize::new(0));
        let full_done_bytes = Arc::new(AtomicU64::new(0));

        emit_progress(
            progress,
            ScanStage::Hashing,
            0,
            total_full_files,
            0,
            total_full_bytes,
            format!("Hashing {total_full_files} prehash-matched files..."),
        );

        let full_results: Vec<Result<FileRecord, String>> = full_hash_candidates
            .into_par_iter()
            .map(|mut rec| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(String::new());
                }
                let digest = THREAD_BUFFER.with(|cell| {
                    let mut buf = cell.borrow_mut();
                    compute_full_blake3(&mut buf, &rec, &full_done_bytes, cancel)
                });
                let cur = full_done_files.fetch_add(1, Ordering::Relaxed) + 1;
                if cur.is_multiple_of(16) || cur == total_full_files {
                    emit_progress(
                        progress,
                        ScanStage::Hashing,
                        cur,
                        total_full_files,
                        full_done_bytes.load(Ordering::Relaxed),
                        total_full_bytes,
                        format!("Hashed {cur}/{total_full_files} files..."),
                    );
                }
                match digest {
                    Ok(Some(h)) => {
                        rec.hash = h;
                        Ok(rec)
                    }
                    Ok(None) => Err(String::new()),
                    Err(e) => Err(e),
                }
            })
            .collect();

        if cancel.load(Ordering::Relaxed) {
            return cancelled_output(output, started);
        }

        for res in full_results {
            match res {
                Ok(rec) => {
                    final_groups_map
                        .entry((rec.size, rec.hash.clone()))
                        .or_default()
                        .push(rec);
                }
                Err(e) if !e.is_empty() => output.stats.errors.push(e),
                Err(_) => {}
            }
        }
    }

    let mut groups: Vec<DuplicateGroup> = final_groups_map
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .map(|((size, hash), mut files)| {
            files.sort_by(|a, b| a.path.cmp(&b.path));
            let wasted_bytes = size.saturating_mul(files.len().saturating_sub(1) as u64);
            DuplicateGroup {
                hash,
                size,
                wasted_bytes,
                files,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        b.wasted_bytes
            .cmp(&a.wasted_bytes)
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| a.hash.cmp(&b.hash))
    });

    output.groups = groups;
    output.stats.duration_ms = started.elapsed().as_millis() as u64;
    emit_progress(
        progress,
        ScanStage::Done,
        output.stats.files_visited,
        output.stats.files_visited,
        0,
        0,
        format!("Found {} duplicate groups.", output.groups.len()),
    );
    output
}

fn cancelled_output(mut output: ScanOutput, started: Instant) -> ScanOutput {
    output.stats.duration_ms = started.elapsed().as_millis() as u64;
    output
}

pub(crate) fn emit_progress(
    sender: Option<&Sender<ScanProgress>>,
    stage: ScanStage,
    items_done: usize,
    items_total: usize,
    bytes_done: u64,
    bytes_total: u64,
    message: impl Into<String>,
) {
    if let Some(tx) = sender {
        let _ = tx.send(ScanProgress {
            stage,
            items_done,
            items_total,
            bytes_done,
            bytes_total,
            message: message.into(),
        });
    }
}

#[cfg(target_family = "windows")]
fn filter_hard_links(records: Vec<FileRecord>) -> Vec<FileRecord> {
    let mut seen_ids: HashSet<u128> = HashSet::with_capacity(records.len());
    let mut out = Vec::with_capacity(records.len());
    for rec in records {
        if let Ok(file_id::FileId::HighRes { file_id, .. }) =
            file_id::get_high_res_file_id(&rec.path)
            && !seen_ids.insert(file_id)
        {
            continue;
        }
        out.push(rec);
    }
    out
}

#[cfg(target_family = "unix")]
fn filter_hard_links(records: Vec<FileRecord>) -> Vec<FileRecord> {
    use std::os::unix::fs::MetadataExt;
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::with_capacity(records.len());
    let mut out = Vec::with_capacity(records.len());
    for rec in records {
        if let Ok(meta) = fs::metadata(&rec.path)
            && !seen_inodes.insert((meta.dev(), meta.ino()))
        {
            continue;
        }
        out.push(rec);
    }
    out
}

fn read_filling(reader: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}

fn compute_prehash(
    buffer: &mut [u8],
    rec: &FileRecord,
    bytes_counter: &Arc<AtomicU64>,
) -> Result<String, String> {
    let limit = PREHASHING_BUFFER_SIZE as usize;
    let mut file = match File::open(&rec.path) {
        Ok(f) => f,
        Err(e) => {
            bytes_counter.fetch_add(rec.size.min(2 * PREHASHING_BUFFER_SIZE), Ordering::Relaxed);
            return Err(format!("{}: {e}", rec.path.display()));
        }
    };

    let mut hasher = blake3::Hasher::new();
    if rec.size <= 2 * PREHASHING_BUFFER_SIZE {
        let len = rec.size as usize;
        let n = read_filling(&mut file, &mut buffer[..len])
            .map_err(|e| format!("{}: {e}", rec.path.display()))?;
        hasher.update(&buffer[..n]);
        bytes_counter.fetch_add(n as u64, Ordering::Relaxed);
    } else {
        let n1 = read_filling(&mut file, &mut buffer[..limit])
            .map_err(|e| format!("{}: {e}", rec.path.display()))?;
        hasher.update(&buffer[..n1]);
        bytes_counter.fetch_add(n1 as u64, Ordering::Relaxed);

        let tail_offset = rec.size - PREHASHING_BUFFER_SIZE;
        file.seek(SeekFrom::Start(tail_offset))
            .map_err(|e| format!("{}: {e}", rec.path.display()))?;
        let n2 = read_filling(&mut file, &mut buffer[limit..limit * 2])
            .map_err(|e| format!("{}: {e}", rec.path.display()))?;
        hasher.update(&buffer[limit..limit + n2]);
        bytes_counter.fetch_add(n2 as u64, Ordering::Relaxed);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

fn compute_full_blake3(
    buffer: &mut [u8],
    rec: &FileRecord,
    bytes_counter: &Arc<AtomicU64>,
    cancel: &Arc<AtomicBool>,
) -> Result<Option<String>, String> {
    let mut file = match File::open(&rec.path) {
        Ok(f) => f,
        Err(e) => {
            bytes_counter.fetch_add(rec.size, Ordering::Relaxed);
            return Err(format!("{}: {e}", rec.path.display()));
        }
    };

    let mut hasher = blake3::Hasher::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = match file.read(buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{}: {e}", rec.path.display())),
        };
        hasher.update(&buffer[..n]);
        bytes_counter.fetch_add(n as u64, Ordering::Relaxed);
    }

    Ok(Some(hasher.finalize().to_hex().to_string()))
}
