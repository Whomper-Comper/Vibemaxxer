use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LibraryProjectHint {
    pub name: String,
    pub path_norm: String,
    pub ports: Vec<u16>,
}

pub fn default_library_json() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| {
            PathBuf::from(h)
                .join("Downloads")
                .join("Antigravity")
                .join("library.json")
        })
        .filter(|p| p.is_file())
}

pub fn load_library_hints(library_path: Option<&Path>) -> Vec<LibraryProjectHint> {
    let Some(path) = library_path else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };

    let root_dir = val
        .get("settings")
        .and_then(|s| s.get("root_dir"))
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .or_else(|| path.parent().map(|p| p.to_path_buf()));

    // Support both canonical `entries` (antigravity-launcher schema) and legacy `projects`.
    let items = val
        .get("entries")
        .or_else(|| val.get("projects"))
        .and_then(|v| v.as_array());
    let Some(projects) = items else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for p in projects {
        let name = p
            .get("name")
            .or_else(|| p.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let path_norm = if let Some(abs) = p.get("path").and_then(|v| v.as_str()) {
            abs.replace('\\', "/")
                .trim_end_matches('/')
                .to_ascii_lowercase()
        } else if let (Some(rd), Some(rel)) = (
            root_dir.as_deref(),
            p.get("relative_path").and_then(|v| v.as_str()),
        ) {
            rd.join(rel)
                .to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
                .to_ascii_lowercase()
        } else {
            String::new()
        };

        let mut ports = Vec::new();
        collect_ports_from_obj(p, &mut ports);
        if let Some(profiles) = p.get("profiles").and_then(|v| v.as_array()) {
            for prof in profiles {
                collect_ports_from_obj(prof, &mut ports);
            }
        }
        ports.sort_unstable();
        ports.dedup();

        out.push(LibraryProjectHint {
            name,
            path_norm,
            ports,
        });
    }
    out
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
