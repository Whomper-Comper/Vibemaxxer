//! Python projects.

use super::*;

pub(super) fn build_python_checks(
    rel: &str,
    dir: &Path,
    mode: RunMode,
    timeout: u64,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    let (py_prog, py_available) = resolve_python_exe(dir, tools.python);
    let py_skip = (!py_available).then(|| "python is not installed on PATH".to_string());

    let py_targets = collect_top_level_python_targets(dir);
    if !py_targets.is_empty() {
        let mut args = vec!["-m".to_string(), "compileall".to_string(), "-q".to_string()];
        args.extend(py_targets);
        out.push(CheckSpec {
            id: format!("python:{rel}:compileall"),
            name: "python -m compileall".to_string(),
            target_rel: rel.to_string(),
            stack: StackKind::Python,
            kind: CheckKind::Typecheck,
            program: py_prog.clone(),
            args,
            cwd: dir.to_path_buf(),
            env: BTreeMap::new(),
            timeout_secs: timeout,
            prepare: None,
            warn_only: false,
            skip_reason: py_skip.clone(),
        });
    }

    if matches!(mode, RunMode::Standard | RunMode::Full) {
        if tools.ruff {
            out.push(CheckSpec {
                id: format!("python:{rel}:ruff"),
                name: "ruff check .".to_string(),
                target_rel: rel.to_string(),
                stack: StackKind::Python,
                kind: CheckKind::Lint,
                program: "ruff".to_string(),
                args: vec!["check".to_string(), ".".to_string()],
                cwd: dir.to_path_buf(),
                env: BTreeMap::new(),
                timeout_secs: timeout,
                prepare: None,
                warn_only: false,
                skip_reason: None,
            });
        }

        if has_python_tests(dir) {
            let has_pytest = py_available && probe_cmd(&py_prog, &["-m", "pytest", "--version"]);
            if has_pytest {
                out.push(CheckSpec {
                    id: format!("python:{rel}:pytest"),
                    name: "python -m pytest -q".to_string(),
                    target_rel: rel.to_string(),
                    stack: StackKind::Python,
                    kind: CheckKind::Test,
                    program: py_prog,
                    args: vec!["-m".to_string(), "pytest".to_string(), "-q".to_string()],
                    cwd: dir.to_path_buf(),
                    env: BTreeMap::new(),
                    timeout_secs: timeout,
                    prepare: None,
                    warn_only: false,
                    skip_reason: py_skip,
                });
            } else {
                out.push(CheckSpec {
                    id: format!("python:{rel}:unittest"),
                    name: "python -m unittest discover".to_string(),
                    target_rel: rel.to_string(),
                    stack: StackKind::Python,
                    kind: CheckKind::Test,
                    program: py_prog,
                    args: vec![
                        "-m".to_string(),
                        "unittest".to_string(),
                        "discover".to_string(),
                    ],
                    cwd: dir.to_path_buf(),
                    env: BTreeMap::new(),
                    timeout_secs: timeout,
                    prepare: None,
                    warn_only: false,
                    skip_reason: py_skip,
                });
            }
        }
    }

    out
}

pub(super) fn collect_top_level_python_targets(dir: &Path) -> Vec<String> {
    let mut targets = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return targets;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if DEFAULT_IGNORED_DIRS.contains(&lower.as_str()) || name.starts_with('.') {
            continue;
        }
        let p = entry.path();
        if (p.is_file() && lower.ends_with(".py")) || (p.is_dir() && dir_contains_py(&p, 0)) {
            targets.push(name);
        }
    }
    targets.sort();
    targets
}

pub(super) fn dir_contains_py(dir: &Path, depth: usize) -> bool {
    if depth > 2 {
        return false;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("py"))
                .unwrap_or(false)
        {
            return true;
        }
        if p.is_dir() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !DEFAULT_IGNORED_DIRS.contains(&name.as_str()) && dir_contains_py(&p, depth + 1) {
                return true;
            }
        }
    }
    false
}

pub(super) fn has_python_tests(dir: &Path) -> bool {
    for sub in ["tests", "test"] {
        if dir.join(sub).is_dir() && dir_contains_py(&dir.join(sub), 0) {
            return true;
        }
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if (name.starts_with("test_") || name.ends_with("_test.py")) && name.ends_with(".py") {
                return true;
            }
        }
    }
    false
}

pub(super) fn resolve_python_exe(dir: &Path, global_python: bool) -> (String, bool) {
    for rel in [
        PathBuf::from(".venv").join("Scripts").join("python.exe"),
        PathBuf::from("venv").join("Scripts").join("python.exe"),
        PathBuf::from(".venv").join("bin").join("python"),
        PathBuf::from("venv").join("bin").join("python"),
    ] {
        let full = dir.join(rel);
        if full.is_file() {
            return (full.to_string_lossy().to_string(), true);
        }
    }
    ("python".to_string(), global_python)
}
