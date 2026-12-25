use crate::agents::{Agent, AgentHomes};
use crate::common::strip_verbatim;
use crate::model::{DoctorReport, McpCheck, ToolProbe, VenvCheck};
use anyhow::{Context, Result};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn run_doctor(
    root: &Path,
    scan_library: bool,
    homes: &AgentHomes,
    agents: &[Agent],
) -> Result<DoctorReport> {
    let abs_root = strip_verbatim(
        fs::canonicalize(root).with_context(|| format!("Failed to resolve {}", root.display()))?,
    );
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    let tools = vec![
        probe_ant(),
        probe_tool("rustc", &["--version"]),
        probe_tool("cargo", &["--version"]),
        probe_tool("git", &["--version"]),
        probe_tool("python", &["--version"]),
        probe_firefox(),
        probe_tool("gh", &["--version"]),
        probe_tesla(&abs_root),
    ];

    let (git_email_noreply, git_email_status) = check_git_email(&abs_root);
    if !git_email_noreply {
        warnings.push(
            "Repo git user.email is not a @users.noreply.github.com address.".to_string(),
        );
    }

    let mcp_checks: Vec<McpCheck> = agents
        .iter()
        .flat_map(|agent| {
            let config = match agent {
                Agent::Antigravity => homes.gemini.join("config").join("mcp_config.json"),
                Agent::Claude => homes.claude_json.clone(),
            };
            check_mcp_config(agent.id(), &config)
        })
        .collect();
    for m in &mcp_checks {
        if !m.ok {
            errors.push(format!(
                "MCP server '{}' ({}) references missing path(s): {}",
                m.server,
                m.agent,
                m.missing_paths.join(", ")
            ));
        }
    }

    let mut venv_roots = vec![abs_root.clone()];
    if scan_library
        && let Some(lib_paths) = load_library_project_paths()
    {
        venv_roots.extend(lib_paths);
    }
    let mut venv_checks = Vec::new();
    for dir in venv_roots {
        for name in [".venv", "venv"] {
            let vdir = dir.join(name);
            if vdir.is_dir() {
                let vc = check_venv(&vdir);
                if !vc.ok {
                    warnings.push(format!(
                        "Broken venv at {}: {}",
                        vc.path,
                        vc.reason.as_deref().unwrap_or("invalid")
                    ));
                }
                venv_checks.push(vc);
            }
        }
    }

    let ok = errors.is_empty();
    Ok(DoctorReport {
        root: abs_root.to_string_lossy().replace('\\', "/"),
        ok,
        tools,
        git_email_noreply,
        git_email_status,
        mcp_checks,
        venv_checks,
        warnings,
        errors,
    })
}

fn run_capture(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(crate::common::CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        Some(trimmed.to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        (!err.is_empty()).then_some(err)
    }
}

fn probe_tool(name: &str, args: &[&str]) -> ToolProbe {
    match run_capture(name, args) {
        Some(out) => ToolProbe {
            name: name.to_string(),
            available: true,
            version: out.lines().next().map(|l| l.trim().to_string()),
            path: None,
        },
        None => ToolProbe {
            name: name.to_string(),
            available: false,
            version: None,
            path: None,
        },
    }
}

fn probe_ant() -> ToolProbe {
    let fallback = std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join(".ant").join("bin").join("ant.exe"));
    if let Some(out) =
        run_capture("ant", &["--version-raw"]).or_else(|| run_capture("ant", &["--version"]))
    {
        return ToolProbe {
            name: "ant".to_string(),
            available: true,
            version: out
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string()),
            path: fallback
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().replace('\\', "/")),
        };
    }
    if let Some(p) = fallback.filter(|p| p.is_file())
        && let Some(out) = run_capture(&p.to_string_lossy(), &["--version-raw"])
    {
        return ToolProbe {
            name: "ant".to_string(),
            available: true,
            version: out.lines().next().map(|l| l.trim().to_string()),
            path: Some(p.to_string_lossy().replace('\\', "/")),
        };
    }
    ToolProbe {
        name: "ant".to_string(),
        available: false,
        version: None,
        path: None,
    }
}

fn probe_firefox() -> ToolProbe {
    let default_win = PathBuf::from(r"C:\Program Files\Mozilla Firefox\firefox.exe");
    if default_win.is_file() {
        return ToolProbe {
            name: "firefox".to_string(),
            available: true,
            version: None,
            path: Some(default_win.to_string_lossy().replace('\\', "/")),
        };
    }
    ToolProbe {
        name: "firefox".to_string(),
        available: false,
        version: None,
        path: None,
    }
}

fn probe_tesla(repo_root: &Path) -> ToolProbe {
    let home_utils = std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Downloads").join("Vibecode-QOL").join("utils"));
    let mut candidates = Vec::new();
    for utils in std::iter::once(repo_root.join("utils")).chain(home_utils) {
        for profile in ["release", "debug"] {
            candidates.push(utils.join("target").join(profile).join("tesla.exe"));
        }
    }
    for c in candidates {
        if c.is_file() {
            let ok = run_capture(&c.to_string_lossy(), &["--help"]).is_some();
            return ToolProbe {
                name: "tesla".to_string(),
                available: ok,
                version: Some(if c.to_string_lossy().contains("release") {
                    "release binary".to_string()
                } else {
                    "debug binary".to_string()
                }),
                path: Some(c.to_string_lossy().replace('\\', "/")),
            };
        }
    }
    let direct = probe_tool("tesla", &["--help"]);
    if direct.available {
        return direct;
    }
    let mut legacy = probe_tool("vibetest", &["--help"]);
    if legacy.available {
        legacy.name = "tesla".to_string();
        legacy.version = Some("legacy vibetest on PATH".to_string());
        return legacy;
    }
    direct
}

fn check_git_email(repo_root: &Path) -> (bool, String) {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo_root)
        .args(["config", "user.email"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(crate::common::CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return (true, "unavailable".to_string());
    };
    if !out.status.success() {
        return (true, "unset".to_string());
    }
    let email = String::from_utf8_lossy(&out.stdout)
        .trim()
        .to_ascii_lowercase();
    if email.is_empty() {
        (true, "unset".to_string())
    } else if email.ends_with("@users.noreply.github.com") {
        (true, "noreply".to_string())
    } else {
        (false, "non-noreply (redacted)".to_string())
    }
}

/// Checks the paths each MCP server needs. Never returns `env` values.
pub fn check_mcp_config(agent: &str, config_path: &Path) -> Vec<McpCheck> {
    let Ok(raw) = fs::read_to_string(config_path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let mut out = check_mcp_servers(agent, &val);
    // Claude Code also keeps per-project servers; ignore projects that no longer exist.
    if let Some(projects) = val.get("projects").and_then(|v| v.as_object()) {
        for (dir, project) in projects {
            if Path::new(dir).is_dir() {
                out.extend(check_mcp_servers(agent, project));
            }
        }
    }
    out
}

fn check_mcp_servers(agent: &str, config: &Value) -> Vec<McpCheck> {
    let Some(servers) = config.get("mcpServers").and_then(|v| v.as_object()) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (name, cfg) in servers {
        let cmd = cfg
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut missing = Vec::new();
        if looks_like_abs_path(&cmd) && !expand_env_path(&cmd).exists() {
            missing.push(cmd.clone());
        }
        if let Some(args) = cfg.get("args").and_then(|v| v.as_array()) {
            for a in args {
                if let Some(s) = a.as_str()
                    && looks_like_abs_path(s)
                    && !expand_env_path(s).exists()
                {
                    missing.push(s.to_string());
                }
            }
        }
        out.push(McpCheck {
            agent: agent.to_string(),
            server: name.clone(),
            command: cmd,
            ok: missing.is_empty(),
            missing_paths: missing,
        });
    }
    out
}

fn looks_like_abs_path(s: &str) -> bool {
    let t = s.trim();
    if t.starts_with("http://") || t.starts_with("https://") {
        return false;
    }
    let bytes = t.as_bytes();
    (bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/'))
        || t.to_ascii_lowercase().starts_with("%userprofile%")
}

fn expand_env_path(raw: &str) -> PathBuf {
    let user = std::env::var("USERPROFILE").unwrap_or_default();
    let expanded = raw
        .replace("%USERPROFILE%", &user)
        .replace("%userprofile%", &user);
    PathBuf::from(expanded)
}

pub fn check_venv(venv_dir: &Path) -> VenvCheck {
    let path_str = venv_dir.to_string_lossy().replace('\\', "/");
    let py_exe = if cfg!(windows) {
        venv_dir.join("Scripts").join("python.exe")
    } else {
        venv_dir.join("bin").join("python")
    };
    if !py_exe.is_file() {
        return VenvCheck {
            path: path_str,
            ok: false,
            reason: Some("missing python executable inside venv".to_string()),
        };
    }
    let cfg = venv_dir.join("pyvenv.cfg");
    if let Ok(raw) = fs::read_to_string(&cfg) {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=')
                && k.trim().eq_ignore_ascii_case("home")
            {
                let home = PathBuf::from(v.trim());
                if !home.exists() {
                    return VenvCheck {
                        path: path_str,
                        ok: false,
                        reason: Some(format!(
                            "pyvenv.cfg home does not exist: {}",
                            home.display()
                        )),
                    };
                }
            }
        }
    }
    VenvCheck {
        path: path_str,
        ok: true,
        reason: None,
    }
}

fn load_library_project_paths() -> Option<Vec<PathBuf>> {
    let lib_file = projects_dir::library_json()?;
    let raw = fs::read_to_string(&lib_file).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    let root_dir = val
        .get("settings")
        .and_then(|s| s.get("root_dir"))
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .or_else(|| lib_file.parent().map(|p| p.to_path_buf()));
    let items = val
        .get("entries")
        .or_else(|| val.get("projects"))?
        .as_array()?;
    let mut out = Vec::new();
    for p in items {
        if let Some(path_str) = p.get("path").and_then(|v| v.as_str()) {
            let pb = PathBuf::from(path_str);
            if pb.is_dir() {
                out.push(pb);
            }
        } else if let (Some(rd), Some(rel)) = (
            root_dir.as_deref(),
            p.get("relative_path").and_then(|v| v.as_str()),
        ) {
            let pb = rd.join(rel);
            if pb.is_dir() {
                out.push(pb);
            }
        }
    }
    Some(out)
}
