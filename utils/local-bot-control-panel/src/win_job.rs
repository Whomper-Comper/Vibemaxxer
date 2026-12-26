//! Process and memory helpers for the local bots.

pub use imp::{host_memory_mb, process_memory_bytes};
pub use toolkit_core::job::{JobHandle, create_kill_on_close_job};

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    /// Reads the working-set memory (bytes) of a local Windows process by PID.
    pub fn process_memory_bytes(pid: u32) -> Option<u64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let ok = K32GetProcessMemoryInfo(handle, &mut counters, counters.cb);
            CloseHandle(handle);
            if ok != 0 {
                Some(counters.WorkingSetSize as u64)
            } else {
                None
            }
        }
    }

    /// Returns `(used_mb, total_mb)` for local Windows physical RAM.
    pub fn host_memory_mb() -> Option<(u64, u64)> {
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 {
                let total = status.ullTotalPhys / (1024 * 1024);
                let avail = status.ullAvailPhys / (1024 * 1024);
                Some((total.saturating_sub(avail), total))
            } else {
                None
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn process_memory_bytes(_pid: u32) -> Option<u64> {
        None
    }

    pub fn host_memory_mb() -> Option<(u64, u64)> {
        None
    }
}
