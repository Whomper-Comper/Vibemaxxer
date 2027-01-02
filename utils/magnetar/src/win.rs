//! Calls that need a handle to another program.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    ERROR_INVALID_PARAMETER, FILETIME, GetLastError, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessId, GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_NAME_WIN32, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

/// What `open` returns when no program has the PID.
pub const NOT_RUNNING: u32 = ERROR_INVALID_PARAMETER;

/// Opens a program, or returns the error code of Windows. As long as the handle is open, Windows
/// gives the PID to nobody else.
pub fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Result<OwnedHandle, u32> {
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        return Err(unsafe { GetLastError() });
    }
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    // Windows ignores the last two bits, so 4243 would open program 4240.
    if unsafe { GetProcessId(process.as_raw_handle()) } == pid {
        Ok(process)
    } else {
        Err(NOT_RUNNING)
    }
}

/// When the program started, in the unit of Windows (100 ns since 1601). Together with the PID
/// this names one program for good.
pub fn started(process: &OwnedHandle) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    let ok = unsafe { GetProcessTimes(process.as_raw_handle(), created, exited, kernel, user) };
    (ok != 0).then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

pub fn exe_path(process: &OwnedHandle) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            PROCESS_NAME_WIN32,
            buf.as_mut_ptr(),
            &mut len,
        )
    };
    (ok != 0 && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]).replace('\\', "/"))
}

/// True once the program has ended, waiting for that up to `limit`.
pub fn has_ended(process: &OwnedHandle, limit: Duration) -> bool {
    let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
    unsafe { WaitForSingleObject(process.as_raw_handle(), millis) == WAIT_OBJECT_0 }
}

/// The exit code of a program that has ended.
pub fn exit_code(process: &OwnedHandle) -> Option<i32> {
    let mut code = 0u32;
    let ok = unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) };
    (ok != 0).then_some(code.cast_signed())
}

pub fn terminate(process: &OwnedHandle) -> bool {
    unsafe { TerminateProcess(process.as_raw_handle(), 1) != 0 }
}
