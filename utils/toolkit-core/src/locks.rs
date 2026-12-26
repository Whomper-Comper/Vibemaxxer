//! Finds which programs hold a file or folder open. It changes nothing and closes nothing.
//!
//! Asking Windows who uses a file takes milliseconds, too slow for a whole folder. So each item
//! is first opened exclusively for an instant, which fails when someone else has it open. Only
//! those items, and programs that may be running, are looked up.

use serde::Serialize;
use std::io;
use std::path::{Path, PathBuf};

/// Items listed per program; the rest are only counted.
const MAX_PATHS: usize = 5;

#[derive(Debug, Clone, Serialize)]
pub struct LockReport {
    pub path: PathBuf,
    /// Files and folders looked at.
    pub checked: usize,
    /// Items this user may not open, so their state is unknown.
    pub unreadable: usize,
    pub holders: Vec<Holder>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Holder {
    pub pid: u32,
    pub name: String,
    /// The first few items it holds, starting with the outermost.
    pub paths: Vec<PathBuf>,
    pub total: usize,
}

/// Looks at `path` and, for a folder, everything inside it. Links are not followed.
#[cfg(windows)]
pub fn find_locks(path: &Path) -> io::Result<LockReport> {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let path = std::path::absolute(path)?;
    std::fs::symlink_metadata(&path)?;
    let items = items_under(&path);
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let results: Vec<(usize, Option<Vec<u32>>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            return found;
                        };
                        match win::holders_of(item, i == 0) {
                            Ok(pids) if pids.is_empty() => {}
                            Ok(pids) => found.push((i, Some(pids))),
                            Err(_) => found.push((i, None)),
                        }
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .collect()
    });

    let mut unreadable = 0;
    let mut held: BTreeMap<u32, Vec<&PathBuf>> = BTreeMap::new();
    for (i, pids) in results {
        match pids {
            Some(pids) => {
                for pid in pids {
                    held.entry(pid).or_default().push(&items[i]);
                }
            }
            None => unreadable += 1,
        }
    }
    let holders = held
        .into_iter()
        .map(|(pid, mut paths)| {
            paths.sort_by_key(|p| (p.components().count(), p.as_path()));
            Holder {
                pid,
                name: win::process_name(pid),
                total: paths.len(),
                paths: paths.into_iter().take(MAX_PATHS).cloned().collect(),
            }
        })
        .collect();
    Ok(LockReport {
        checked: items.len(),
        path,
        unreadable,
        holders,
    })
}

#[cfg(not(windows))]
pub fn find_locks(_path: &Path) -> io::Result<LockReport> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "finding locks needs Windows",
    ))
}

#[cfg(windows)]
fn items_under(root: &Path) -> Vec<PathBuf> {
    let is_folder = |m: &std::fs::Metadata| m.is_dir() && !crate::paths::is_reparse_or_symlink(m);
    let mut items = vec![root.to_path_buf()];
    let mut folders: Vec<PathBuf> = std::fs::symlink_metadata(root)
        .is_ok_and(|m| is_folder(&m))
        .then(|| root.to_path_buf())
        .into_iter()
        .collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            // Windows returns this with the listing, so it costs no extra call.
            if entry.metadata().is_ok_and(|m| is_folder(&m)) {
                folders.push(entry.path());
            }
            items.push(entry.path());
        }
    }
    items
}

#[cfg(windows)]
mod win {
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use windows_sys::Wdk::Storage::FileSystem::{
        FileProcessIdsUsingFileInformation, NtQueryInformationFile,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_SHARING_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_INFO_LENGTH_MISMATCH,
    };
    use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    const DELETE: u32 = 0x1_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const SHARE_ALL: u32 = 0x7;
    const OPEN_FOLDERS_AND_LINKS: u32 = 0x0220_0000;

    pub fn holders_of(path: &Path, is_root: bool) -> io::Result<Vec<u32>> {
        // A running program's file is not open, so the quick test misses it.
        let is_program = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if is_root || is_program || in_use(path)? {
            pids_using(path)
        } else {
            Ok(Vec::new())
        }
    }

    fn in_use(path: &Path) -> io::Result<bool> {
        // Asking for DELETE instead of reading keeps antivirus scans out of it.
        let result = std::fs::OpenOptions::new()
            .access_mode(DELETE)
            .share_mode(0)
            .custom_flags(OPEN_FOLDERS_AND_LINKS)
            .open(path);
        match result {
            Ok(_) => Ok(false),
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => Ok(true),
            Err(e) => Err(e),
        }
    }

    /// Asks only for attributes and shares everything, so it works on files in use.
    fn pids_using(path: &Path) -> io::Result<Vec<u32>> {
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(SHARE_ALL)
            .custom_flags(OPEN_FOLDERS_AND_LINKS)
            .open(path)?;
        // A count followed by that many pointer-sized process ids.
        let mut buf = vec![0usize; 64];
        loop {
            let mut status: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
            let code = unsafe {
                NtQueryInformationFile(
                    file.as_raw_handle(),
                    &mut status,
                    buf.as_mut_ptr().cast(),
                    size_of_val(buf.as_slice()) as u32,
                    FileProcessIdsUsingFileInformation,
                )
            };
            let too_small = code == STATUS_INFO_LENGTH_MISMATCH || code == STATUS_BUFFER_OVERFLOW;
            if too_small && buf.len() < 1 << 16 {
                buf.resize(buf.len() * 4, 0);
                continue;
            }
            if code < 0 {
                return Err(io::Error::other(format!("NTSTATUS {code:#x}")));
            }
            let count = (buf[0] as u32) as usize;
            let own = std::process::id();
            return Ok(buf[1..]
                .iter()
                .take(count)
                .map(|&pid| pid as u32)
                .filter(|&pid| pid != own)
                .collect());
        }
    }

    pub fn process_name(pid: u32) -> String {
        if pid == 4 {
            return "Windows (System)".to_string();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return "unknown program".to_string();
            }
            let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(process);
            ok
        };
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        match Path::new(&full).file_name() {
            Some(name) if ok != 0 => name.to_string_lossy().into_owned(),
            _ => "unknown program".to_string(),
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    /// A program that keeps `file` open and has `dir` as its working folder.
    fn hold(file: &Path, dir: &Path) -> Child {
        let script = format!(
            "$f=[IO.File]::Open('{}','Open','Read','ReadWrite'); 'ready'; Start-Sleep 60",
            file.display()
        );
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .current_dir(dir)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = [0u8; 5];
        io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut ready).unwrap();
        child
    }

    #[test]
    fn names_the_program_that_holds_a_file_and_a_folder_inside() {
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path())
            .map(crate::paths::strip_verbatim)
            .unwrap();
        let sub = root.join("a").join("work");
        std::fs::create_dir_all(&sub).unwrap();
        let file = root.join("open.txt");
        std::fs::write(&file, "x").unwrap();
        std::fs::write(root.join("free.txt"), "x").unwrap();

        let free = find_locks(&root).unwrap();
        assert_eq!((free.checked, free.unreadable), (5, 0));
        assert!(free.holders.is_empty(), "{free:?}");

        let mut child = hold(&file, &sub);
        let (whole, single) = (find_locks(&root), find_locks(&file));
        child.kill().unwrap();
        child.wait().unwrap();

        let whole = whole.unwrap().holders;
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert_eq!((whole[0].pid, whole[0].total), (child.id(), 2));
        assert_eq!(whole[0].name.to_ascii_lowercase(), "powershell.exe");
        assert_eq!(whole[0].paths, [file.clone(), sub]);
        assert_eq!(single.unwrap().holders[0].paths, [file]);

        assert!(find_locks(&root).unwrap().holders.is_empty());
        assert!(find_locks(&root.join("missing")).is_err());
    }
}
