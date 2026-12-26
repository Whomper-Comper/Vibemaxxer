//! ANT, pnpm and npm packages.

use super::*;

pub(super) fn build_ant_checks(
    rel: &str,
    dir: &Path,
    pkg_val: Option<&Value>,
    mode: RunMode,
    timeout: u64,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    let (ant_prog, ant_skip) = match &tools.ant {
        Some(p) => (p.clone(), None),
        None => (
            "ant".to_string(),
            Some("ANT runtime (ant) not found on PATH or %USERPROFILE%\\.ant\\bin".to_string()),
        ),
    };

    let scripts = pkg_val
        .and_then(|v| v.get("scripts"))
        .and_then(|s| s.as_object());

    if let Some(scripts) = scripts {
        if let Some(body) = scripts.get("typecheck").and_then(|v| v.as_str()) {
            out.push(make_script_check(
                format!("ant:{rel}:typecheck"),
                "ant run typecheck".to_string(),
                rel,
                StackKind::Ant,
                CheckKind::Typecheck,
                &ant_prog,
                vec!["run".to_string(), "typecheck".to_string()],
                dir,
                timeout,
                body,
                ant_skip.clone(),
            ));
        }

        if matches!(mode, RunMode::Standard | RunMode::Full) {
            if let Some(body) = scripts.get("lint").and_then(|v| v.as_str()) {
                out.push(make_script_check(
                    format!("ant:{rel}:lint"),
                    "ant run lint".to_string(),
                    rel,
                    StackKind::Ant,
                    CheckKind::Lint,
                    &ant_prog,
                    vec!["run".to_string(), "lint".to_string()],
                    dir,
                    timeout,
                    body,
                    ant_skip.clone(),
                ));
            }
            if let Some(body) = scripts.get("test").and_then(|v| v.as_str())
                && !is_placeholder_npm_test(body)
            {
                let (prog, args, name) = if let Some(rest) = body.trim().strip_prefix("ant ") {
                    let parsed: Vec<String> =
                        rest.split_whitespace().map(|s| s.to_string()).collect();
                    (ant_prog.clone(), parsed, format!("ant {rest}"))
                } else {
                    (
                        ant_prog.clone(),
                        vec!["run".to_string(), "test".to_string()],
                        "ant run test".to_string(),
                    )
                };
                out.push(make_script_check(
                    format!("ant:{rel}:test"),
                    name,
                    rel,
                    StackKind::Ant,
                    CheckKind::Test,
                    &prog,
                    args,
                    dir,
                    timeout,
                    body,
                    ant_skip.clone(),
                ));
            }
        }
    }

    let has_test_check = out.iter().any(|c| c.kind == CheckKind::Test);
    if !has_test_check && matches!(mode, RunMode::Standard | RunMode::Full) {
        for test_file in find_js_test_files(dir) {
            let rel_file = test_file
                .strip_prefix(dir)
                .unwrap_or(&test_file)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(CheckSpec {
                id: format!("ant:{rel}:{}", slug(&rel_file)),
                name: format!("ant {rel_file}"),
                target_rel: rel.to_string(),
                stack: StackKind::Ant,
                kind: CheckKind::Test,
                program: ant_prog.clone(),
                args: vec![rel_file],
                cwd: dir.to_path_buf(),
                env: BTreeMap::new(),
                timeout_secs: timeout,
                prepare: None,
                warn_only: false,
                skip_reason: ant_skip.clone(),
            });
        }
    }

    out
}

pub(super) fn build_node_checks(
    rel: &str,
    dir: &Path,
    pkg_val: Option<&Value>,
    mode: RunMode,
    timeout: u64,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    let Some(scripts) = pkg_val
        .and_then(|v| v.get("scripts"))
        .and_then(|s| s.as_object())
    else {
        return out;
    };

    let use_pnpm = dir.join("pnpm-lock.yaml").is_file();
    let (prog, skip) = if use_pnpm {
        (
            pnpm_cmd().to_string(),
            (!tools.pnpm).then(|| "pnpm is not installed on PATH".to_string()),
        )
    } else {
        (
            npm_cmd().to_string(),
            (!tools.npm).then(|| "npm is not installed on PATH".to_string()),
        )
    };

    if let Some(body) = scripts.get("typecheck").and_then(|v| v.as_str()) {
        out.push(make_script_check(
            format!("node:{rel}:typecheck"),
            format!("{prog} run typecheck"),
            rel,
            StackKind::Node,
            CheckKind::Typecheck,
            &prog,
            vec!["run".to_string(), "typecheck".to_string()],
            dir,
            timeout,
            body,
            skip.clone(),
        ));
    }

    if matches!(mode, RunMode::Standard | RunMode::Full) {
        if let Some(body) = scripts.get("lint").and_then(|v| v.as_str()) {
            out.push(make_script_check(
                format!("node:{rel}:lint"),
                format!("{prog} run lint"),
                rel,
                StackKind::Node,
                CheckKind::Lint,
                &prog,
                vec!["run".to_string(), "lint".to_string()],
                dir,
                timeout,
                body,
                skip.clone(),
            ));
        }

        if let Some(body) = scripts.get("test").and_then(|v| v.as_str())
            && !is_placeholder_npm_test(body)
        {
            out.push(make_script_check(
                format!("node:{rel}:test"),
                format!("{prog} test"),
                rel,
                StackKind::Node,
                CheckKind::Test,
                &prog,
                vec!["test".to_string()],
                dir,
                timeout,
                body,
                skip,
            ));
        }
    }

    out
}

pub(super) fn package_uses_ant(pkg_val: Option<&Value>) -> bool {
    let Some(scripts) = pkg_val
        .and_then(|v| v.get("scripts"))
        .and_then(|s| s.as_object())
    else {
        return false;
    };
    scripts.values().any(|v| {
        v.as_str()
            .map(|s| {
                let t = s.trim();
                t == "ant" || t.starts_with("ant ") || t.contains(" ant ")
            })
            .unwrap_or(false)
    })
}

pub(super) fn is_placeholder_npm_test(body: &str) -> bool {
    body.to_ascii_lowercase().contains("no test specified")
}

pub(super) fn find_js_test_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for sub in ["test", "tests"] {
        let test_dir = dir.join(sub);
        let Ok(rd) = fs::read_dir(&test_dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_js = name.ends_with(".mjs") || name.ends_with(".ts") || name.ends_with(".js");
            let is_test = name.contains("_test.") || name.contains(".test.");
            if is_js && is_test {
                found.push(p);
            }
        }
    }
    found.sort();
    found
}

pub fn resolve_ant_executable() -> Option<String> {
    if probe_cmd("ant", &["--version"]) {
        return Some("ant".to_string());
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let candidate = if cfg!(windows) {
            PathBuf::from(home).join(".ant").join("bin").join("ant.exe")
        } else {
            PathBuf::from(home).join(".ant").join("bin").join("ant")
        };
        if candidate.is_file() {
            let s = candidate.to_string_lossy().to_string();
            if probe_cmd(&s, &["--version"]) {
                return Some(s);
            }
        }
    }
    None
}

pub(super) fn pnpm_cmd() -> &'static str {
    if cfg!(windows) { "pnpm.cmd" } else { "pnpm" }
}

pub(super) fn npm_cmd() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}
