use crate::library::{LibraryProjectHint, match_project};
use crate::model::{CheckReport, ListeningPort, PortCheckEntry};
use crate::procs::snapshot_processes;
use anyhow::{Result, bail};
use std::net::{Ipv4Addr, Ipv6Addr};

pub fn list_listening_ports(hints: &[LibraryProjectHint]) -> Result<Vec<ListeningPort>> {
    let procs = snapshot_processes()?;
    let mut rows = Vec::new();

    #[cfg(windows)]
    {
        rows.extend(query_tcp_v4_listeners()?);
        rows.extend(query_tcp_v6_listeners()?);
    }

    let mut out = Vec::with_capacity(rows.len());
    for (proto, addr, port, pid) in rows {
        let info = procs.get(&pid);
        let process_name = info
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "unknown".to_string());
        let parent_pid = info.map(|p| p.parent_pid);
        let exe_path = info.and_then(|p| p.exe_path.clone());
        let project = match_project(port, exe_path.as_deref(), hints);

        out.push(ListeningPort {
            protocol: proto,
            local_addr: addr,
            port,
            pid,
            parent_pid,
            process_name,
            exe_path,
            project,
        });
    }

    out.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.pid.cmp(&b.pid))
            .then_with(|| a.protocol.cmp(&b.protocol))
    });
    Ok(out)
}

pub fn check_ports(ports: &[u16], hints: &[LibraryProjectHint]) -> Result<CheckReport> {
    let listeners = list_listening_ports(hints)?;
    let mut results = Vec::with_capacity(ports.len());
    for &port in ports {
        let owners: Vec<ListeningPort> = listeners
            .iter()
            .filter(|l| l.port == port)
            .cloned()
            .collect();
        results.push(PortCheckEntry {
            port,
            free: owners.is_empty(),
            owners,
        });
    }
    let all_free = results.iter().all(|r| r.free);
    Ok(CheckReport { all_free, results })
}

#[cfg(windows)]
fn query_tcp_v4_listeners() -> Result<Vec<(String, String, u16, u32)>> {
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP_STATE_LISTEN, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::AF_INET;

    let mut size: u32 = 0;
    let first = unsafe {
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER && first != NO_ERROR {
        bail!("GetExtendedTcpTable(AF_INET) sizing failed with code {first}");
    }
    if size == 0 {
        return Ok(Vec::new());
    }

    // Allocate 8-byte aligned buffer large enough for the table
    let mut buf = vec![0u64; (size as usize).div_ceil(8) + 4];
    let mut actual_size = (buf.len() * 8) as u32;
    let res = unsafe {
        GetExtendedTcpTable(
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut actual_size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if res != NO_ERROR {
        bail!("GetExtendedTcpTable(AF_INET) failed with code {res}");
    }

    let table = unsafe { &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
    let count = table.dwNumEntries as usize;
    let slice: &[MIB_TCPROW_OWNER_PID] =
        unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };

    let mut out = Vec::with_capacity(count);
    for row in slice {
        if row.dwState != MIB_TCP_STATE_LISTEN as u32 {
            continue;
        }
        let addr = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()).to_string();
        let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
        out.push(("tcp4".to_string(), addr, port, row.dwOwningPid));
    }
    Ok(out)
}

#[cfg(windows)]
fn query_tcp_v6_listeners() -> Result<Vec<(String, String, u16, u32)>> {
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP_STATE_LISTEN, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::AF_INET6;

    let mut size: u32 = 0;
    let first = unsafe {
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER && first != NO_ERROR {
        return Ok(Vec::new());
    }
    if size == 0 {
        return Ok(Vec::new());
    }

    let mut buf = vec![0u64; (size as usize).div_ceil(8) + 4];
    let mut actual_size = (buf.len() * 8) as u32;
    let res = unsafe {
        GetExtendedTcpTable(
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut actual_size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if res != NO_ERROR {
        return Ok(Vec::new());
    }

    let table = unsafe { &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID) };
    let count = table.dwNumEntries as usize;
    let slice: &[MIB_TCP6ROW_OWNER_PID] =
        unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };

    let mut out = Vec::with_capacity(count);
    for row in slice {
        if row.dwState != MIB_TCP_STATE_LISTEN as u32 {
            continue;
        }
        let addr = Ipv6Addr::from(row.ucLocalAddr).to_string();
        let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
        out.push(("tcp6".to_string(), addr, port, row.dwOwningPid));
    }
    Ok(out)
}
