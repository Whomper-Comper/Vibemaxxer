use crate::model::{KillReport, KillTargetResult, ProcessInfo};
use anyhow::{Result, bail};
use std::collections::{HashMap, HashSet};

const PROTECTED_PROCESS_NAMES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "explorer.exe",
    "dwm.exe",
    "pwp.exe",
];

pub fn is_protected_process(pid: u32, name: &str) -> Option<&'static str> {
    if pid == 0 || pid == 4 {
        return Some("protected Windows kernel/system PID");
    }
    if pid == std::process::id() {
        return Some("refusing to terminate current PwP process");
    }
    let lc = name.trim().to_ascii_lowercase();
    if PROTECTED_PROCESS_NAMES.contains(&lc.as_str()) {
        return Some("protected Windows system process");
    }
    None
}

pub fn snapshot_processes() -> Result<HashMap<u32, ProcessInfo>> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        let mut map = HashMap::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            bail!("CreateToolhelp32Snapshot failed");
        }

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
        while ok != 0 {
            let pid = entry.th32ProcessID;
            let parent_pid = entry.th32ParentProcessID;
            let name = utf16_cstr_to_string(&entry.szExeFile);
            let exe_path = query_process_exe_path(pid);
            map.insert(
                pid,
                ProcessInfo {
                    pid,
                    parent_pid,
                    name,
                    exe_path,
                },
            );
            ok = unsafe { Process32NextW(snap, &mut entry) };
        }
        unsafe { CloseHandle(snap) };
        Ok(map)
    }
    #[cfg(not(windows))]
    {
        Ok(HashMap::new())
    }
}

#[cfg(windows)]
fn utf16_cstr_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(windows)]
fn query_process_exe_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };

    if pid == 0 || pid == 4 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
    };
    unsafe { CloseHandle(handle) };
    if ok != 0 && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]).replace('\\', "/"))
    } else {
        None
    }
}

/// Collects target PIDs plus descendants (leaves-first order so child trees stop cleanly).
pub fn collect_tree_pids(
    root_pids: &[u32],
    procs: &HashMap<u32, ProcessInfo>,
    include_tree: bool,
) -> Vec<u32> {
    if !include_tree {
        let mut unique = Vec::new();
        let mut seen = HashSet::new();
        for &p in root_pids {
            if seen.insert(p) {
                unique.push(p);
            }
        }
        return unique;
    }

    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    for info in procs.values() {
        if info.parent_pid != 0 && info.parent_pid != info.pid {
            children_map.entry(info.parent_pid).or_default().push(info.pid);
        }
    }

    let mut ordered = Vec::new();
    let mut visited = HashSet::new();
    for &root in root_pids {
        dfs_post_order(root, &children_map, &mut visited, &mut ordered);
    }
    ordered
}

fn dfs_post_order(
    pid: u32,
    children_map: &HashMap<u32, Vec<u32>>,
    visited: &mut HashSet<u32>,
    out: &mut Vec<u32>,
) {
    if !visited.insert(pid) {
        return;
    }
    if let Some(children) = children_map.get(&pid) {
        for &child in children {
            dfs_post_order(child, children_map, visited, out);
        }
    }
    out.push(pid);
}

pub fn kill_pids(root_pids: &[u32], include_tree: bool, dry_run: bool) -> Result<KillReport> {
    let procs = snapshot_processes()?;
    let target_pids = collect_tree_pids(root_pids, &procs, include_tree);

    let mut results = Vec::new();
    let mut all_ok = true;

    for pid in target_pids {
        let name = procs
            .get(&pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "unknown".to_string());

        if let Some(reason) = is_protected_process(pid, &name) {
            all_ok = false;
            results.push(KillTargetResult {
                pid,
                name,
                terminated: false,
                skipped_reason: Some(reason.to_string()),
            });
            continue;
        }

        if dry_run {
            results.push(KillTargetResult {
                pid,
                name,
                terminated: false,
                skipped_reason: Some("dry-run".to_string()),
            });
            continue;
        }

        match terminate_pid(pid) {
            Ok(()) => results.push(KillTargetResult {
                pid,
                name,
                terminated: true,
                skipped_reason: None,
            }),
            Err(err) => {
                all_ok = false;
                results.push(KillTargetResult {
                    pid,
                    name,
                    terminated: false,
                    skipped_reason: Some(err.to_string()),
                });
            }
        }
    }

    Ok(KillReport {
        ok: all_ok,
        dry_run,
        root_pids: root_pids.to_vec(),
        targets: results,
    })
}

#[cfg(windows)]
fn terminate_pid(pid: u32) -> Result<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        bail!("OpenProcess(PROCESS_TERMINATE) denied or process exited for PID {pid}");
    }
    let ok = unsafe { TerminateProcess(handle, 1) };
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        bail!("TerminateProcess failed for PID {pid}");
    }
    Ok(())
}

#[cfg(not(windows))]
fn terminate_pid(_pid: u32) -> Result<()> {
    bail!("Process termination is implemented for Windows targets")
}
