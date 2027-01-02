//! What Windows knows about a running program besides its name: memory, working folder and
//! command line.

use crate::ports::model::ProcessInfo;

#[derive(Debug, Clone, Default)]
pub struct Details {
    /// Memory only this program uses. Includes what Windows has compressed or moved to disk, which
    /// for an idle server is nearly everything.
    pub memory: u64,
    pub folder: Option<String>,
    pub args: Vec<String>,
    /// Made to have windows of its own instead of a console.
    pub windowed: bool,
}

/// `None` if the program has ended or this user may not look at it.
#[cfg(windows)]
pub fn read(program: &ProcessInfo) -> Option<Details> {
    use crate::win;
    use windows_sys::Win32::System::Threading::{
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    let limited = PROCESS_QUERY_LIMITED_INFORMATION;
    let process = win::open(program.pid, limited | PROCESS_VM_READ)
        .or_else(|_| win::open(program.pid, limited))
        .ok()?;
    if win::started(&process) != program.started {
        return None;
    }
    let start = memory::start_parameters(&process).unwrap_or_default();
    Some(Details {
        memory: memory::private_bytes(&process),
        folder: start.folder,
        args: split_args(&start.command_line),
        windowed: start.windowed,
    })
}

#[cfg(not(windows))]
pub fn read(_program: &ProcessInfo) -> Option<Details> {
    None
}

/// Splits a command line the way programs on Windows do.
pub fn split_args(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut chars = line.trim_start().chars().peekable();
    // The program's own path: quotes only group, backslashes are just backslashes.
    let mut quoted = false;
    let mut first = String::new();
    while let Some(c) = chars.next_if(|c| quoted || !c.is_whitespace()) {
        match c {
            '"' => quoted = !quoted,
            c => first.push(c),
        }
    }
    if !first.is_empty() {
        args.push(first);
    }

    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        if chars.peek().is_none() {
            return args;
        }
        let mut arg = String::new();
        let mut quoted = false;
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() && !quoted {
                break;
            }
            chars.next();
            match c {
                '\\' => {
                    let mut count = 1;
                    while chars.next_if_eq(&'\\').is_some() {
                        count += 1;
                    }
                    // Backslashes are special only before a quote, where two make one.
                    if chars.peek() == Some(&'"') {
                        arg.extend(std::iter::repeat_n('\\', count / 2));
                        if count % 2 == 1 {
                            chars.next();
                            arg.push('"');
                        }
                    } else {
                        arg.extend(std::iter::repeat_n('\\', count));
                    }
                }
                '"' if quoted && chars.next_if_eq(&'"').is_some() => arg.push('"'),
                '"' => quoted = !quoted,
                c => arg.push(c),
            }
        }
        args.push(arg);
    }
}

#[cfg(windows)]
mod memory {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, OwnedHandle};
    use std::ptr::null_mut;
    use windows_sys::Wdk::System::Threading::{
        NtQueryInformationProcess, PROCESSINFOCLASS, ProcessBasicInformation,
        ProcessWow64Information,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };

    const WINDOWED: u32 = 2;

    #[derive(Default)]
    pub struct Start {
        pub folder: Option<String>,
        pub command_line: String,
        pub windowed: bool,
    }

    /// Where a program keeps what it was started with. Windows offers no function for the working
    /// folder; these places have been the same since Vista.
    struct Layout {
        pointer: usize,
        /// In the program's main block.
        parameters: usize,
        subsystem: usize,
        /// In the parameters.
        folder: usize,
        command_line: usize,
    }

    const BITS_64: Layout = Layout {
        pointer: 8,
        parameters: 0x20,
        subsystem: 0x128,
        folder: 0x38,
        command_line: 0x70,
    };

    const BITS_32: Layout = Layout {
        pointer: 4,
        parameters: 0x10,
        subsystem: 0xB4,
        folder: 0x24,
        command_line: 0x40,
    };

    pub fn private_bytes(process: &OwnedHandle) -> u64 {
        let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = unsafe {
            K32GetProcessMemoryInfo(process.as_raw_handle(), (&raw mut counters).cast(), size)
        };
        if ok == 0 {
            0
        } else {
            counters.PrivateUsage as u64
        }
    }

    pub fn start_parameters(process: &OwnedHandle) -> Option<Start> {
        if cfg!(not(target_pointer_width = "64")) {
            return None;
        }
        // A 32-bit program has a second block, and only that one follows its working folder.
        let small: [usize; 1] = query(process, ProcessWow64Information)?;
        let (block, layout) = if small[0] != 0 {
            (small[0], BITS_32)
        } else {
            // The address is the second of six fields of this size.
            let basic: [usize; 6] = query(process, ProcessBasicInformation)?;
            (basic[1], BITS_64)
        };
        let head = read(process, block, layout.subsystem + 4)?;
        let parameters = pointer(&head, layout.parameters, layout.pointer)?;
        let fields = read(
            process,
            parameters,
            layout.command_line + 2 * layout.pointer,
        )?;
        let text = |at| text(process, &fields, at, layout.pointer);
        Some(Start {
            folder: text(layout.folder).filter(|f| !f.is_empty()),
            command_line: text(layout.command_line).unwrap_or_default(),
            windowed: number(&head, layout.subsystem)? == WINDOWED,
        })
    }

    fn query<const N: usize>(process: &OwnedHandle, class: PROCESSINFOCLASS) -> Option<[usize; N]> {
        let mut out = [0usize; N];
        let status = unsafe {
            NtQueryInformationProcess(
                process.as_raw_handle(),
                class,
                out.as_mut_ptr().cast(),
                size_of_val(&out) as u32,
                null_mut(),
            )
        };
        (status >= 0).then_some(out)
    }

    fn read(process: &OwnedHandle, address: usize, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let ok = unsafe {
            ReadProcessMemory(
                process.as_raw_handle(),
                address as *const c_void,
                buf.as_mut_ptr().cast(),
                len,
                null_mut(),
            )
        };
        (ok != 0).then_some(buf)
    }

    fn number(bytes: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    }

    fn pointer(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
        let mut whole = [0u8; 8];
        whole[..size].copy_from_slice(bytes.get(at..at + size)?);
        usize::try_from(u64::from_le_bytes(whole)).ok()
    }

    /// A text field is its length in bytes and, one pointer further on, its address.
    fn text(process: &OwnedHandle, fields: &[u8], at: usize, size: usize) -> Option<String> {
        let len = u16::from_le_bytes(fields.get(at..at + 2)?.try_into().ok()?);
        let bytes = read(process, pointer(fields, at + size, size)?, usize::from(len))?;
        let units = bytes.as_chunks().0.iter().copied().map(u16::from_le_bytes);
        let units: Vec<u16> = units.collect();
        Some(String::from_utf16_lossy(&units))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_are_split_like_windows_does() {
        for (line, args) in [
            ("node server.js", vec!["node", "server.js"]),
            (
                r#""C:\Program Files\nodejs\node.exe"  "C:\My Projects\app\server.js" --port 3000"#,
                vec![
                    r"C:\Program Files\nodejs\node.exe",
                    r"C:\My Projects\app\server.js",
                    "--port",
                    "3000",
                ],
            ),
            (
                r#"a.exe "C:\folder\\" b"#,
                vec!["a.exe", r"C:\folder\", "b"],
            ),
            (
                r#"a.exe --name="two words" \\server\x"#,
                vec!["a.exe", "--name=two words", r"\\server\x"],
            ),
            (
                r#"a.exe \"quoted\" "say ""hi""""#,
                vec!["a.exe", r#""quoted""#, r#"say "hi""#],
            ),
            (r#"a.exe "" end"#, vec!["a.exe", "", "end"]),
            ("", vec![]),
            ("   ", vec![]),
        ] {
            assert_eq!(split_args(line), args, "{line}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn folder_command_line_and_memory_of_a_program_are_read() {
        use crate::ports::procs::snapshot_processes;
        use std::process::{Command, Stdio};

        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("my project");
        std::fs::create_dir(&folder).unwrap();
        let root = std::env::var("SystemRoot").unwrap();
        // A 64-bit program and a 32-bit one. Both wait for input that never comes.
        for cmd in ["System32", "SysWOW64"] {
            let cmd = format!("{root}\\{cmd}\\cmd.exe");
            if !std::path::Path::new(&cmd).exists() {
                continue;
            }
            let mut child = Command::new(&cmd)
                .args(["/d", "/c", "set", "/p", "x=with space"])
                .current_dir(&folder)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let mut details = None;
            for _ in 0..50 {
                let info = snapshot_processes().unwrap().remove(&child.id()).unwrap();
                details = read(&info).filter(|d| d.folder.is_some());
                if details.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            child.kill().unwrap();
            child.wait().unwrap();

            let details = details.expect(&cmd);
            let read_folder = details.folder.unwrap();
            let same = |path: &std::path::Path| std::fs::canonicalize(path).unwrap();
            assert_eq!(same(read_folder.as_ref()), same(&folder), "{cmd}");
            assert_eq!(details.args.last().unwrap(), "x=with space", "{cmd}");
            assert!(details.memory > 100_000, "{cmd}: {}", details.memory);
            assert!(!details.windowed, "{cmd}");
        }
    }

    #[test]
    fn a_pid_with_another_start_time_is_not_read() {
        let mut me = crate::ports::procs::snapshot_processes()
            .unwrap()
            .remove(&std::process::id())
            .unwrap();
        assert!(read(&me).is_some());
        me.started = me.started.map(|t| t + 1);
        assert!(read(&me).is_none());
    }
}
