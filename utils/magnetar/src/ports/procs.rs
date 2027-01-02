use crate::ports::model::{KillReport, KillTargetResult, ProcessInfo};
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
    "magnetar.exe",
];

/// More programs of Windows itself. Their folder is often hidden from normal users, so names
/// have to do.
const WINDOWS_SERVICES: &[&str] = &[
    "alg.exe",
    "dashost.exe",
    "msdtc.exe",
    "msmpeng.exe",
    "searchindexer.exe",
    "secure system",
    "sihost.exe",
    "spoolsv.exe",
    "taskhostw.exe",
    "vmcompute.exe",
    "vmms.exe",
    "wmiprvse.exe",
];

/// They come with Windows, but people and agents use them to run their own things.
const SHIPPED_TOOLS: &[&str] = &[
    "cmd.exe",
    "cscript.exe",
    "curl.exe",
    "powershell.exe",
    "ssh.exe",
    "sshd.exe",
    "wscript.exe",
    "wsl.exe",
    "wslhost.exe",
    "wslrelay.exe",
];

const DRY_RUN: &str = "dry-run";

pub fn is_protected_process(pid: u32, name: &str) -> Option<&'static str> {
    if pid == 0 || pid == 4 {
        return Some("protected Windows kernel/system PID");
    }
    if pid == std::process::id() {
        return Some("refusing to terminate current Magnetar process");
    }
    let lc = name.trim().to_ascii_lowercase();
    if PROTECTED_PROCESS_NAMES.contains(&lc.as_str()) {
        return Some("protected Windows system process");
    }
    None
}

/// True for the programs Windows itself consists of, such as its services.
pub fn belongs_to_windows(pid: u32, name: &str, exe_path: Option<&str>) -> bool {
    let name = name.trim().to_ascii_lowercase();
    if pid == 0 || pid == 4 || WINDOWS_SERVICES.contains(&name.as_str()) {
        return true;
    }
    if PROTECTED_PROCESS_NAMES.contains(&name.as_str()) {
        return name != "magnetar.exe";
    }
    if SHIPPED_TOOLS.contains(&name.as_str()) {
        return false;
    }
    let Some(exe) = exe_path else {
        return false;
    };
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:/Windows".to_string());
    let tidy = |path: &str| path.replace('\\', "/").to_ascii_lowercase();
    // Drivers in DriverStore belong to their makers.
    tidy(exe)
        .strip_prefix(tidy(&root).trim_end_matches('/'))
        .is_some_and(|rest| {
            ["/system32/", "/syswow64/", "/systemapps/"]
                .iter()
                .any(|dir| rest.starts_with(dir))
                && !rest.starts_with("/system32/driverstore/")
        })
}

/// PID, parent PID and name of every running program.
pub fn list_programs() -> Result<Vec<(u32, u32, String)>> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        let mut programs = Vec::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            bail!("CreateToolhelp32Snapshot failed");
        }

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
        while ok != 0 {
            programs.push((
                entry.th32ProcessID,
                entry.th32ParentProcessID,
                utf16_cstr_to_string(&entry.szExeFile),
            ));
            ok = unsafe { Process32NextW(snap, &mut entry) };
        }
        unsafe { CloseHandle(snap) };
        Ok(programs)
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

pub fn snapshot_processes() -> Result<HashMap<u32, ProcessInfo>> {
    Ok(list_programs()?
        .into_iter()
        .map(|(pid, parent_pid, name)| {
            let (exe_path, started) = query_process(pid);
            let info = ProcessInfo {
                pid,
                parent_pid,
                name,
                exe_path,
                started,
            };
            (pid, info)
        })
        .collect())
}

#[cfg(windows)]
fn utf16_cstr_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Where the program's file is and when it started.
#[cfg(windows)]
fn query_process(pid: u32) -> (Option<String>, Option<u64>) {
    use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

    if pid == 0 || pid == 4 {
        return (None, None);
    }
    match crate::win::open(pid, PROCESS_QUERY_LIMITED_INFORMATION) {
        Ok(process) => (
            crate::win::exe_path(&process),
            crate::win::started(&process),
        ),
        Err(_) => (None, None),
    }
}

#[cfg(not(windows))]
fn query_process(_pid: u32) -> (Option<String>, Option<u64>) {
    (None, None)
}

/// The program that started this one, if it still runs. The PID alone proves nothing, because
/// Windows gives it to another program later. But a parent is never younger than its child.
pub fn parent_of<'a>(
    child: &ProcessInfo,
    procs: &'a HashMap<u32, ProcessInfo>,
) -> Option<&'a ProcessInfo> {
    let parent = procs.get(&child.parent_pid)?;
    (parent.pid != child.pid && parent.started? <= child.started?).then_some(parent)
}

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
        if let Some(parent) = parent_of(info, procs) {
            children_map.entry(parent.pid).or_default().push(info.pid);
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
    let targets: Vec<ProcessInfo> = collect_tree_pids(root_pids, &procs, include_tree)
        .into_iter()
        .map(|pid| {
            procs.get(&pid).cloned().unwrap_or_else(|| ProcessInfo {
                pid,
                parent_pid: 0,
                name: "unknown".to_string(),
                exe_path: None,
                started: None,
            })
        })
        .collect();
    let results = end_programs(&targets, dry_run);
    Ok(KillReport {
        ok: results
            .iter()
            .all(|r| r.terminated || r.skipped_reason.as_deref() == Some(DRY_RUN)),
        dry_run,
        root_pids: root_pids.to_vec(),
        targets: results,
    })
}

/// Ends these programs in this order, except protected ones. One whose PID belongs to another
/// program by now has ended already, and the other program is left alone.
pub fn end_programs(targets: &[ProcessInfo], dry_run: bool) -> Vec<KillTargetResult> {
    targets
        .iter()
        .map(|target| {
            let refused = match is_protected_process(target.pid, &target.name) {
                Some(reason) => Some(reason.to_string()),
                None if dry_run => Some(DRY_RUN.to_string()),
                None => end_program(target).err().map(|e| e.to_string()),
            };
            KillTargetResult {
                pid: target.pid,
                name: target.name.clone(),
                terminated: refused.is_none(),
                skipped_reason: refused,
            }
        })
        .collect()
}

#[cfg(windows)]
fn end_program(target: &ProcessInfo) -> Result<()> {
    use crate::win;
    use std::time::Duration;
    use windows_sys::Win32::System::Threading::{
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    let access = PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let process = match win::open(target.pid, access) {
        Ok(process) => process,
        Err(win::NOT_RUNNING) if target.started.is_some() => return Ok(()),
        Err(win::NOT_RUNNING) => bail!("no program has this PID"),
        Err(_) => bail!("Windows denies access; run as administrator"),
    };
    match (target.started, win::started(&process)) {
        (Some(expected), Some(now)) if expected == now => {}
        (Some(_), Some(_)) => return Ok(()),
        _ => bail!("Windows does not say when it started, so it may be another program"),
    }
    // Windows also refuses when the program is ending on its own.
    let patience = if win::terminate(&process) { 5000 } else { 200 };
    if !win::has_ended(&process, Duration::from_millis(patience)) {
        bail!("it did not end");
    }
    Ok(())
}

#[cfg(not(windows))]
fn end_program(_target: &ProcessInfo) -> Result<()> {
    bail!("Process termination is implemented for Windows targets")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, parent_pid: u32, started: Option<u64>) -> (u32, ProcessInfo) {
        let info = ProcessInfo {
            pid,
            parent_pid,
            name: format!("p{pid}.exe"),
            exe_path: None,
            started,
        };
        (pid, info)
    }

    #[test]
    fn a_reused_parent_pid_does_not_make_a_child() {
        let procs = HashMap::from([
            process(100, 1, Some(50)),
            process(104, 100, Some(60)),
            // Its parent had PID 100 before the program that has it now started.
            process(108, 100, Some(40)),
            process(112, 100, None),
        ]);
        assert_eq!(collect_tree_pids(&[100], &procs, true), [104, 100]);
    }

    #[test]
    fn a_pid_that_another_program_has_now_is_left_alone() {
        let pid = std::process::id();
        let mut me = snapshot_processes().unwrap().remove(&pid).unwrap();
        assert!(me.started.is_some());
        // The name check protects this program only under its own PID, so ask directly.
        me.started = me.started.map(|t| t - 1);
        end_program(&me).unwrap();

        me.started = None;
        assert!(end_program(&me).is_err());
    }

    #[test]
    fn windows_itself_is_told_apart_from_tools_that_come_with_it() {
        let own = |name: &str, exe: Option<&str>| belongs_to_windows(1234, name, exe);
        assert!(belongs_to_windows(4, "System", None));
        for name in ["svchost.exe", "lsass.exe", "spoolsv.exe", "services.exe"] {
            assert!(own(name, None), "{name}");
        }
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:/Windows".to_string());
        let at = |rest: &str| format!("{root}/{rest}");
        assert!(own("foo.exe", Some(&at("System32/foo.exe"))));
        for (name, exe) in [
            ("ssh.exe", at("System32/OpenSSH/ssh.exe")),
            (
                "powershell.exe",
                at("System32/WindowsPowerShell/v1.0/powershell.exe"),
            ),
            (
                "driver.exe",
                at("System32/DriverStore/FileRepository/x/driver.exe"),
            ),
            ("node.exe", "C:/Program Files/nodejs/node.exe".to_string()),
            ("py.exe", at("py.exe")),
        ] {
            assert!(!own(name, Some(&exe)), "{name}");
        }
        assert!(!own("node.exe", None));
    }
}
