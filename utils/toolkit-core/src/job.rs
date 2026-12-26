//! Windows Job Objects: closing the job ends every process started in it.

use anyhow::Result;

#[cfg(windows)]
mod imp {
    use anyhow::{Context, Result};
    use std::mem::size_of;
    use std::os::windows::io::RawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    /// RAII wrapper around a Windows Job Object configured with
    /// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so a process tree never outlives its owner.
    #[derive(Debug)]
    pub struct JobHandle {
        handle: HANDLE,
    }

    unsafe impl Send for JobHandle {}
    unsafe impl Sync for JobHandle {}

    impl JobHandle {
        pub fn create_kill_on_close() -> Result<Self> {
            let handle = unsafe { CreateJobObjectW(null_mut(), null_mut()) };
            if handle.is_null() {
                return Err(std::io::Error::last_os_error())
                    .context("CreateJobObjectW returned null");
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let ok = unsafe {
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                let err = std::io::Error::last_os_error();
                unsafe {
                    CloseHandle(handle);
                }
                return Err(err).context("SetInformationJobObject failed");
            }

            Ok(Self { handle })
        }

        pub fn assign_process(&self, process_handle: RawHandle) -> Result<()> {
            let ok = unsafe { AssignProcessToJobObject(self.handle, process_handle as HANDLE) };
            if ok == 0 {
                return Err(std::io::Error::last_os_error())
                    .context("AssignProcessToJobObject failed");
            }
            Ok(())
        }

        pub fn terminate(&self, exit_code: u32) -> Result<()> {
            let ok = unsafe { TerminateJobObject(self.handle, exit_code) };
            if ok == 0 {
                return Err(std::io::Error::last_os_error()).context("TerminateJobObject failed");
            }
            Ok(())
        }
    }

    impl Drop for JobHandle {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = null_mut();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use anyhow::Result;

    #[derive(Debug)]
    pub struct JobHandle;

    impl JobHandle {
        pub fn create_kill_on_close() -> Result<Self> {
            Ok(Self)
        }

        pub fn terminate(&self, _exit_code: u32) -> Result<()> {
            Ok(())
        }
    }
}

pub use imp::JobHandle;

pub fn create_kill_on_close_job() -> Result<JobHandle> {
    JobHandle::create_kill_on_close()
}
