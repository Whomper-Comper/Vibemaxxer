//! One-off actions such as deploy and backup.

use super::*;

/// Runs a local Windows bot action (deploy, git, slash command sync, backup, env keys, custom)
/// streaming output lines via `emit`. Returns process exit code (0 = success).
pub fn run_local_action(
    bot: &BotProfile,
    action: &str,
    custom_cmd: &str,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    mut emit: impl FnMut(String, LogLevel),
) -> i32 {
    let dir = bot.resolved_local_dir();

    match action {
        "envshow" => {
            let env_path = bot.resolved_local_env();
            if !env_path.is_file() {
                emit(
                    format!("✖ .env file not found at {}", env_path.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            match fs::read_to_string(&env_path) {
                Ok(content) => {
                    emit(
                        format!("• Keys in {}:", env_path.display()),
                        LogLevel::Header,
                    );
                    for line in content.lines() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() || trimmed.starts_with('#') {
                            emit(line.to_string(), LogLevel::Normal);
                        } else if let Some((k, _)) = line.split_once('=') {
                            emit(format!("{k}=***"), LogLevel::Normal);
                        } else {
                            emit(line.to_string(), LogLevel::Normal);
                        }
                    }
                    emit("✔ Done".to_string(), LogLevel::Success);
                    0
                }
                Err(e) => {
                    emit(format!("✖ Could not read .env: {e}"), LogLevel::Error);
                    1
                }
            }
        }
        "backup" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            let backup_dir = dir.join("backups");
            if let Err(e) = fs::create_dir_all(&backup_dir) {
                emit(
                    format!("✖ Could not create backups folder: {e}"),
                    LogLevel::Error,
                );
                return 1;
            }
            let ts = Local::now().format("%Y%m%d-%H%M%S").to_string();
            let mut copied = 0usize;
            if let Ok(rd) = fs::read_dir(&dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if !p.is_file() {
                        continue;
                    }
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if matches!(ext.as_str(), "db" | "sqlite" | "sqlite3") {
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("data");
                        let dest = backup_dir.join(format!("{stem}-{ts}.{ext}"));
                        match fs::copy(&p, &dest) {
                            Ok(bytes) => {
                                emit(
                                    format!("• Saved {} ({} bytes)", dest.display(), bytes),
                                    LogLevel::Success,
                                );
                                copied += 1;
                            }
                            Err(e) => {
                                emit(
                                    format!("✖ Failed copying {}: {e}", p.display()),
                                    LogLevel::Error,
                                );
                                return 1;
                            }
                        }
                    }
                }
            }
            if copied == 0 {
                emit(
                    "⚠ No top-level *.db / *.sqlite files found in bot folder.".to_string(),
                    LogLevel::Warn,
                );
            }
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "sysinfo" => {
            emit("• Local Windows Host Info:".to_string(), LogLevel::Header);
            if let Some((used, total)) = host_memory_mb() {
                emit(format!("RAM: {used} / {total} MB"), LogLevel::Normal);
            }
            for (tool, arg) in [
                ("git", "--version"),
                ("ant", "--version"),
                ("node", "-v"),
                ("npm.cmd", "-v"),
                ("python", "--version"),
                ("cargo", "--version"),
            ] {
                let ver = Command::new(tool)
                    .arg(arg)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| {
                        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                        if s.is_empty() {
                            String::from_utf8_lossy(&o.stderr).trim().to_string()
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| "not installed".to_string());
                emit(format!("{tool}: {ver}"), LogLevel::Normal);
            }
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "prepare" => {
            if bot.local_dir.trim().is_empty() {
                emit(
                    "✖ Set the local bot folder in the sidebar first.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            if !bot.repo.is_empty() && !dir.join(".git").exists() {
                if dir.is_dir() && dir.read_dir().ok().and_then(|mut r| r.next()).is_some() {
                    emit(
                        "✖ Folder already contains files. Use Clone / Update Repo or pick an empty folder."
                            .to_string(),
                        LogLevel::Error,
                    );
                    return 1;
                }
                if let Some(parent) = dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let code = run_streamed_cmd(
                    "git",
                    &[
                        "clone",
                        "-b",
                        &bot.branch,
                        &bot.repo,
                        &dir.to_string_lossy(),
                    ],
                    dir.parent().unwrap_or_else(|| Path::new(".")),
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if code != 0 {
                    emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
                    return code;
                }
            } else if let Err(e) = fs::create_dir_all(&dir) {
                emit(format!("✖ Could not create folder: {e}"), LogLevel::Error);
                return 1;
            }
            let env_path = bot.resolved_local_env();
            if !env_path.exists() {
                let example = dir.join(".env.example");
                let res = if example.is_file() {
                    fs::copy(&example, &env_path).map(|_| ())
                } else {
                    fs::write(
                        &env_path,
                        "# Add the environment variables required by this bot.\n",
                    )
                };
                if let Err(e) = res {
                    emit(format!("✖ Could not create .env: {e}"), LogLevel::Error);
                    return 1;
                }
                emit(
                    format!(
                        "• Created {}; fill in bot credentials before starting.",
                        env_path.display()
                    ),
                    LogLevel::Normal,
                );
            }
            let _ = fs::create_dir_all(dir.join("backups"));
            emit(
                format!("✔ Bot folder ready: {}", dir.display()),
                LogLevel::Success,
            );
            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "gitstatus" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            let c1 = run_streamed_cmd(
                "git",
                &["remote", "-v"],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let c2 = run_streamed_cmd(
                "git",
                &["status", "-sb"],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let c3 = run_streamed_cmd(
                "git",
                &["log", "-5", "--format=%h %ar %s"],
                &dir,
                masks,
                cancel,
                &mut emit,
            );
            let code = if c1 != 0 {
                c1
            } else if c2 != 0 {
                c2
            } else {
                c3
            };
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "clone" => {
            if bot.repo.is_empty() {
                emit(
                    "✖ Set Repository URL in the sidebar first.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            let code = if dir.join(".git").exists() {
                emit(
                    "• Repo exists, fetching and fast-forwarding...".to_string(),
                    LogLevel::Normal,
                );
                let c1 = run_streamed_cmd(
                    "git",
                    &["fetch", "origin", &bot.branch],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if c1 != 0 {
                    c1
                } else {
                    let _ = run_streamed_cmd(
                        "git",
                        &["checkout", &bot.branch],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    );
                    run_streamed_cmd(
                        "git",
                        &["pull", "--ff-only", "origin", &bot.branch],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    )
                }
            } else {
                if let Some(parent) = dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                run_streamed_cmd(
                    "git",
                    &[
                        "clone",
                        "-b",
                        &bot.branch,
                        &bot.repo,
                        &dir.to_string_lossy(),
                    ],
                    dir.parent().unwrap_or_else(|| Path::new(".")),
                    masks,
                    cancel.clone(),
                    &mut emit,
                )
            };
            if code == 0 {
                let _ = run_streamed_cmd(
                    "git",
                    &["log", "-3", "--format=%h %ar %s"],
                    &dir,
                    masks,
                    cancel,
                    &mut emit,
                );
                emit("✔ Done".to_string(), LogLevel::Success);
            } else {
                emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
            }
            code
        }
        "resetrepo" => {
            if !dir.join(".git").exists() {
                emit(
                    "✖ No .git repository in local bot folder.".to_string(),
                    LogLevel::Error,
                );
                return 1;
            }
            let remote_ref = format!("origin/{}", bot.branch);
            let code = run_streamed_cmd(
                "git",
                &["fetch", "origin", &bot.branch],
                &dir,
                masks,
                cancel.clone(),
                &mut emit,
            );
            let code = if code == 0 {
                run_streamed_cmd(
                    "git",
                    &["reset", "--hard", &remote_ref],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                )
            } else {
                code
            };
            let code = if code == 0 {
                run_streamed_cmd(
                    "git",
                    &[
                        "clean", "-fd", "-e", ".env", "-e", "*.db*", "-e", "backups/",
                    ],
                    &dir,
                    masks,
                    cancel,
                    &mut emit,
                )
            } else {
                code
            };
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "cmds" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            if bot.cmd_sync_cmd.trim().is_empty() {
                emit(
                    "⚠ No command sync script configured for this bot.".to_string(),
                    LogLevel::Warn,
                );
                emit("✔ Done".to_string(), LogLevel::Success);
                return 0;
            }
            let code = run_powershell_line(&bot.cmd_sync_cmd, &dir, masks, cancel, &mut emit);
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        "deploy" | "redeploy" => {
            if !dir.is_dir() {
                emit(
                    format!("✖ Folder not found: {}", dir.display()),
                    LogLevel::Error,
                );
                return 1;
            }
            if action == "deploy" && dir.join(".git").exists() {
                emit("• Pulling latest branch...".to_string(), LogLevel::Header);
                let code = run_streamed_cmd(
                    "git",
                    &["pull", "--ff-only", "origin", &bot.branch],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                );
                if code != 0 {
                    emit(format!("✖ Failed (exit {code})"), LogLevel::Error);
                    return code;
                }
            }

            let rt = if bot.runtime == LocalRuntime::Auto {
                detect_local_runtime(&dir)
            } else {
                bot.runtime
            };

            emit("• Installing dependencies...".to_string(), LogLevel::Header);
            let dep_code = match rt {
                LocalRuntime::Ant => {
                    run_streamed_cmd("ant", &["install"], &dir, masks, cancel.clone(), &mut emit)
                }
                LocalRuntime::NodePnpm => run_streamed_cmd(
                    "pnpm.cmd",
                    &["install"],
                    &dir,
                    masks,
                    cancel.clone(),
                    &mut emit,
                ),
                LocalRuntime::NodeNpm if dir.join("package.json").is_file() => {
                    if dir.join("package-lock.json").is_file() {
                        run_streamed_cmd(
                            "npm.cmd",
                            &["ci", "--include=dev", "--no-audit", "--no-fund"],
                            &dir,
                            masks,
                            cancel.clone(),
                            &mut emit,
                        )
                    } else {
                        run_streamed_cmd(
                            "npm.cmd",
                            &["install", "--include=dev", "--no-audit", "--no-fund"],
                            &dir,
                            masks,
                            cancel.clone(),
                            &mut emit,
                        )
                    }
                }
                LocalRuntime::Python if dir.join("requirements.txt").is_file() => {
                    let py = find_python_exe(&dir);
                    run_streamed_cmd(
                        &py,
                        &["-m", "pip", "install", "-r", "requirements.txt"],
                        &dir,
                        masks,
                        cancel.clone(),
                        &mut emit,
                    )
                }
                _ => {
                    emit(
                        "• No package install step required for this runtime.".to_string(),
                        LogLevel::Normal,
                    );
                    0
                }
            };
            if dep_code != 0 {
                emit(format!("✖ Failed (exit {dep_code})"), LogLevel::Error);
                return dep_code;
            }

            if !bot.build_cmd.trim().is_empty() {
                emit("• Building...".to_string(), LogLevel::Header);
                let b_code =
                    run_powershell_line(&bot.build_cmd, &dir, masks, cancel.clone(), &mut emit);
                if b_code != 0 {
                    emit(format!("✖ Failed (exit {b_code})"), LogLevel::Error);
                    return b_code;
                }
            }

            if !bot.cmd_sync_cmd.trim().is_empty() {
                emit("• Syncing slash commands...".to_string(), LogLevel::Header);
                let s_code = run_powershell_line(&bot.cmd_sync_cmd, &dir, masks, cancel, &mut emit);
                if s_code != 0 {
                    emit(format!("✖ Failed (exit {s_code})"), LogLevel::Error);
                    return s_code;
                }
            }

            emit("✔ Done".to_string(), LogLevel::Success);
            0
        }
        "custom" => {
            if custom_cmd.trim().is_empty() {
                emit("✖ Type a command first.".to_string(), LogLevel::Error);
                return 1;
            }
            let cwd = if dir.is_dir() {
                dir.as_path()
            } else {
                Path::new(".")
            };
            let code = run_powershell_line(custom_cmd, cwd, masks, cancel, &mut emit);
            emit(
                if code == 0 {
                    "✔ Done".to_string()
                } else {
                    format!("✖ Failed (exit {code})")
                },
                if code == 0 {
                    LogLevel::Success
                } else {
                    LogLevel::Error
                },
            );
            code
        }
        _ => {
            emit(
                format!("✖ Action '{action}' is not supported for Local Windows bots."),
                LogLevel::Error,
            );
            1
        }
    }
}

pub fn run_powershell_line(
    command_line: &str,
    cwd: &Path,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    emit: &mut impl FnMut(String, LogLevel),
) -> i32 {
    run_streamed_cmd(
        "powershell.exe",
        &["-NoProfile", "-Command", command_line],
        cwd,
        masks,
        cancel,
        emit,
    )
}

pub fn run_streamed_cmd(
    program: &str,
    args: &[&str],
    cwd: &Path,
    masks: &[String],
    cancel: Arc<AtomicBool>,
    emit: &mut impl FnMut(String, LogLevel),
) -> i32 {
    if cancel.load(Ordering::Relaxed) {
        emit("■ Cancelled".to_string(), LogLevel::Warn);
        return 1;
    }

    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut cmd);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            emit(format!("✖ Failed to run '{program}': {e}"), LogLevel::Error);
            return 1;
        }
    };

    let job = create_kill_on_close_job().ok();
    #[cfg(windows)]
    if let Some(ref j) = job {
        let _ = j.assign_process(child.as_raw_handle());
    }

    let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
    if let Some(out) = child.stdout.take() {
        let tx_o = tx.clone();
        let m = masks.to_vec();
        thread::spawn(move || read_pipe_to_channel(out, tx_o, m, false));
    }
    if let Some(err) = child.stderr.take() {
        let tx_e = tx.clone();
        let m = masks.to_vec();
        thread::spawn(move || read_pipe_to_channel(err, tx_e, m, true));
    }
    drop(tx);

    loop {
        while let Ok((line, is_err)) = rx.try_recv() {
            let level = classify_line(&line, is_err);
            emit(line, level);
        }
        if cancel.load(Ordering::Relaxed) {
            if let Some(ref j) = job {
                let _ = j.terminate(1);
            }
            let _ = child.kill();
            let _ = child.wait();
            emit("■ Cancelled".to_string(), LogLevel::Warn);
            return 1;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                while let Ok((line, is_err)) = rx.recv() {
                    let level = classify_line(&line, is_err);
                    emit(line, level);
                }
                return status.code().unwrap_or(1);
            }
            Ok(None) => thread::sleep(std::time::Duration::from_millis(30)),
            Err(e) => {
                emit(format!("✖ Process wait failed: {e}"), LogLevel::Error);
                return 1;
            }
        }
    }
}

pub(super) fn read_pipe_to_channel<R: std::io::Read>(
    reader: R,
    tx: std::sync::mpsc::Sender<(String, bool)>,
    masks: Vec<String>,
    is_err: bool,
) {
    let mut br = BufReader::new(reader);
    let mut raw = Vec::with_capacity(256);
    loop {
        raw.clear();
        match br.read_until(b'\n', &mut raw) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&raw)
                    .trim_end_matches(['\r', '\n'])
                    .to_string();
                let masked = mask_secrets(&text, &masks);
                if tx.send((masked, is_err)).is_err() {
                    break;
                }
            }
        }
    }
}
