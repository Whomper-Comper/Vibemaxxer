//! Works out how to start a bot from its folder.

use super::*;

/// Resolves the command and arguments used to launch a local Windows Discord bot.
pub fn resolve_local_start_command(bot: &BotProfile, dir: &Path) -> Result<(String, Vec<String>)> {
    if !bot.start_cmd.trim().is_empty() {
        let cmd = resolve_relative_executable(bot.start_cmd.trim(), dir);
        return Ok((cmd, split_shell_args(&bot.start_args)));
    }

    let detected_rt = match bot.runtime {
        LocalRuntime::Auto => detect_local_runtime(dir),
        other => other,
    };

    if !bot.entry_file.trim().is_empty() {
        let entry = bot.entry_file.trim().to_string();
        return match detected_rt {
            LocalRuntime::Ant => Ok(("ant".to_string(), vec![entry])),
            LocalRuntime::Python => Ok((find_python_exe(dir), vec![entry])),
            _ => Ok(("node".to_string(), vec![entry])),
        };
    }

    match detected_rt {
        LocalRuntime::Ant => {
            let script = pick_package_script(dir, &["start", "dev"]);
            if let Some(s) = script {
                Ok(("ant".to_string(), vec!["run".to_string(), s]))
            } else {
                bail!("No start/dev script in package.json; set Start Command or Entry File.");
            }
        }
        LocalRuntime::NodePnpm => {
            let script = pick_package_script(dir, &["start", "dev"]).unwrap_or("start".to_string());
            Ok(("pnpm.cmd".to_string(), vec!["run".to_string(), script]))
        }
        LocalRuntime::NodeNpm => {
            let script = pick_package_script(dir, &["start", "dev"]).unwrap_or("start".to_string());
            Ok(("npm.cmd".to_string(), vec!["run".to_string(), script]))
        }
        LocalRuntime::Python => {
            let py = find_python_exe(dir);
            for candidate in ["bot.py", "main.py", "app.py", "src/bot.py", "src/main.py"] {
                if dir.join(candidate).is_file() {
                    return Ok((py, vec![candidate.to_string()]));
                }
            }
            if dir.join("start.ps1").is_file() {
                return Ok((
                    "powershell.exe".to_string(),
                    vec![
                        "-NoProfile".into(),
                        "-ExecutionPolicy".into(),
                        "Bypass".into(),
                        "-File".into(),
                        "start.ps1".into(),
                    ],
                ));
            }
            bail!("Could not find Python entry script; set Start Command or Entry File.");
        }
        LocalRuntime::RustCargo => {
            Ok(("cargo".to_string(), vec!["run".into(), "--release".into()]))
        }
        LocalRuntime::Auto | LocalRuntime::Custom => {
            if dir.join("Start-Discord-Bot.cmd").is_file() {
                return Ok((
                    "cmd.exe".to_string(),
                    vec!["/c".into(), "Start-Discord-Bot.cmd".into()],
                ));
            }
            if dir.join("discord-bot").join("Cargo.toml").is_file() {
                return Ok((
                    "cargo".to_string(),
                    vec![
                        "run".into(),
                        "--release".into(),
                        "--manifest-path".into(),
                        "discord-bot/Cargo.toml".into(),
                    ],
                ));
            }
            if dir.join("start.ps1").is_file() {
                return Ok((
                    "powershell.exe".to_string(),
                    vec![
                        "-NoProfile".into(),
                        "-ExecutionPolicy".into(),
                        "Bypass".into(),
                        "-File".into(),
                        "start.ps1".into(),
                    ],
                ));
            }
            bail!("Could not auto-detect how to start this bot. Set Start Command in the sidebar.");
        }
    }
}

pub fn detect_local_runtime(dir: &Path) -> LocalRuntime {
    if dir.join("ant.lock").is_file() {
        LocalRuntime::Ant
    } else if dir.join("pnpm-lock.yaml").is_file() {
        LocalRuntime::NodePnpm
    } else if dir.join("package.json").is_file() {
        LocalRuntime::NodeNpm
    } else if dir.join("Cargo.toml").is_file() {
        LocalRuntime::RustCargo
    } else if dir.join("pyproject.toml").is_file()
        || dir.join("requirements.txt").is_file()
        || dir.join("bot.py").is_file()
        || dir.join("main.py").is_file()
    {
        LocalRuntime::Python
    } else {
        LocalRuntime::Custom
    }
}

pub(super) fn find_python_exe(dir: &Path) -> String {
    let venv = dir.join(".venv").join("Scripts").join("python.exe");
    if venv.is_file() {
        return venv.to_string_lossy().to_string();
    }
    let venv2 = dir.join("venv").join("Scripts").join("python.exe");
    if venv2.is_file() {
        return venv2.to_string_lossy().to_string();
    }
    "python".to_string()
}

pub(super) fn pick_package_script(dir: &Path, candidates: &[&str]) -> Option<String> {
    let raw = fs::read_to_string(dir.join("package.json")).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    let scripts = val.get("scripts")?.as_object()?;
    for c in candidates {
        if scripts.contains_key(*c) {
            return Some((*c).to_string());
        }
    }
    None
}

pub(super) fn resolve_relative_executable(cmd: &str, dir: &Path) -> String {
    let p = Path::new(cmd);
    if p.is_absolute() || (!cmd.contains('\\') && !cmd.contains('/')) {
        return cmd.to_string();
    }
    let candidate = dir.join(p);
    if candidate.exists() {
        candidate.to_string_lossy().to_string()
    } else {
        cmd.to_string()
    }
}
