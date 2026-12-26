use serde_json::Value;
use std::path::{Path, PathBuf};
use toolkit_core::library::read_entries;
use toolkit_core::paths::norm_key;

#[derive(Debug, Clone)]
pub struct LibraryProjectHint {
    pub name: String,
    pub path_norm: String,
    pub ports: Vec<u16>,
}

pub fn default_library_json() -> Option<PathBuf> {
    toolkit_core::projects::library_json()
}

pub fn load_library_hints(library_path: Option<&Path>) -> Vec<LibraryProjectHint> {
    let Some(path) = library_path else {
        return Vec::new();
    };
    read_entries(path)
        .into_iter()
        .filter(|entry| !entry.name.is_empty())
        .map(|entry| {
            let mut ports = Vec::new();
            collect_ports_from_obj(&entry.raw, &mut ports);
            for profile in entry.raw["profiles"].as_array().into_iter().flatten() {
                collect_ports_from_obj(profile, &mut ports);
            }
            ports.sort_unstable();
            ports.dedup();
            LibraryProjectHint {
                name: entry.name,
                path_norm: norm_key(&entry.path),
                ports,
            }
        })
        .collect()
}

fn collect_ports_from_obj(obj: &Value, ports: &mut Vec<u16>) {
    if let Some(p) = obj.get("port").and_then(|v| v.as_u64())
        && let Ok(p16) = u16::try_from(p)
        && p16 > 0
    {
        ports.push(p16);
    }
    if let Some(arr) = obj.get("ports").and_then(|v| v.as_array()) {
        for v in arr {
            if let Some(p) = v.as_u64()
                && let Ok(p16) = u16::try_from(p)
                && p16 > 0
            {
                ports.push(p16);
            }
        }
    }
    for key in ["url", "open_url"] {
        if let Some(u) = obj.get(key).and_then(|v| v.as_str())
            && let Some(port) = extract_port_from_url(u)
        {
            ports.push(port);
        }
    }
}

fn extract_port_from_url(url: &str) -> Option<u16> {
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    let authority = after_scheme.split('/').next()?;
    let (_, port_str) = authority.rsplit_once(':')?;
    port_str.parse::<u16>().ok().filter(|&p| p > 0)
}

pub fn match_project(
    port: u16,
    exe_path: Option<&str>,
    hints: &[LibraryProjectHint],
) -> Option<String> {
    if let Some(exe) = exe_path {
        let exe_norm = exe.replace('\\', "/").to_ascii_lowercase();
        for h in hints {
            if !h.path_norm.is_empty() && exe_norm.starts_with(&format!("{}/", h.path_norm)) {
                return Some(h.name.clone());
            }
        }
    }
    for h in hints {
        if h.ports.contains(&port) {
            return Some(h.name.clone());
        }
    }
    None
}
