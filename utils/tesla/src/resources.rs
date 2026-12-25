//! Keeps cargo from starting more compilers than free memory can hold.

/// Rough memory needed per parallel compiler process.
const MB_PER_JOB: u64 = 512;
/// Never go below this; fewer jobs costs more time than it saves memory.
const MIN_JOBS: usize = 4;

/// Job count for cargo when memory is tight, or `None` to keep cargo's own default.
pub fn cargo_job_limit() -> Option<usize> {
    if std::env::var_os("CARGO_BUILD_JOBS").is_some() {
        return None;
    }
    let cores = std::thread::available_parallelism().ok()?.get();
    job_limit(cores, available_memory_mb()?)
}

pub fn job_limit(cores: usize, available_mb: u64) -> Option<usize> {
    let jobs = usize::try_from(available_mb / MB_PER_JOB)
        .unwrap_or(usize::MAX)
        .max(MIN_JOBS);
    (jobs < cores).then_some(jobs)
}

#[cfg(windows)]
fn available_memory_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = u32::try_from(std::mem::size_of::<MEMORYSTATUSEX>()).ok()?;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.ullAvailPhys / (1024 * 1024))
}

#[cfg(not(windows))]
fn available_memory_mb() -> Option<u64> {
    None
}
