use crate::config::TeslaConfig;
use crate::model::{CheckKind, CheckSpec, RunMode, StackKind, TargetInfo};
use crate::safety::{forbidden_exe_builder_reason, script_body_has_exe_builder};
use anyhow::Result;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const DEFAULT_IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".backups",
    ".worktrees",
    "out",
    "coverage",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
];

#[derive(Debug, Clone)]
pub struct ToolAvailability {
    pub cargo: bool,
    pub clippy: bool,
    pub rustfmt: bool,
    pub ant: Option<String>,
    pub pnpm: bool,
    pub npm: bool,
    pub python: bool,
    pub ruff: bool,
}

impl ToolAvailability {
    pub fn detect() -> Self {
        let cargo = probe_cmd("cargo", &["--version"]);
        let clippy = cargo && probe_cmd("cargo", &["clippy", "--version"]);
        let rustfmt = probe_cmd("rustfmt", &["--version"]);
        let ant = resolve_ant_executable();
        let pnpm = probe_cmd(pnpm_cmd(), &["--version"]);
        let npm = probe_cmd(npm_cmd(), &["--version"]);
        let python = probe_cmd("python", &["--version"]);
        let ruff = probe_cmd("ruff", &["--version"]);

        Self {
            cargo,
            clippy,
            rustfmt,
            ant,
            pnpm,
            npm,
            python,
            ruff,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiscoverOptions {
    pub mode: RunMode,
    pub only_stacks: Vec<String>,
    pub skip_kinds: Vec<String>,
    pub path_filter: Option<String>,
    pub changed_only: bool,
    pub timeout_override: Option<u64>,
    pub strict: bool,
}

#[derive(Debug, Clone)]
pub struct DiscoveryPlan {
    pub targets: Vec<TargetInfo>,
    pub checks: Vec<CheckSpec>,
    pub changed_mode_applied: bool,
}

pub fn discover_workspace(
    root: &Path,
    config: &TeslaConfig,
    opts: &DiscoverOptions,
    tools: &ToolAvailability,
) -> Result<DiscoveryPlan> {
    let abs_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let abs_root = strip_verbatim_prefix(abs_root);

    let extra_ignored: HashSet<String> = config
        .exclude_dirs
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut dirs_to_scan = Vec::new();
    collect_dirs(
        &abs_root,
        &abs_root,
        0,
        config.max_depth,
        &extra_ignored,
        &mut dirs_to_scan,
    );

    let changed_paths = if opts.changed_only {
        detect_changed_paths(&abs_root)
    } else {
        None
    };

    let mut cargo_workspace_members: HashSet<PathBuf> = HashSet::new();
    let mut targets: Vec<TargetInfo> = Vec::new();
    let mut checks: Vec<CheckSpec> = Vec::new();
    let timeout = opts.timeout_override.unwrap_or(config.timeout_secs);

    for dir in &dirs_to_scan {
        let rel = rel_display(&abs_root, dir);

        if let Some(filter) = &opts.path_filter
            && !filter.trim().is_empty()
            && !rel
                .to_ascii_lowercase()
                .contains(&filter.trim().to_ascii_lowercase())
        {
            continue;
        }

        if let Some(changed) = &changed_paths
            && !target_matches_changed(&rel, changed)
        {
            continue;
        }

        // 1. Rust crate or Cargo workspace
        let cargo_toml = dir.join("Cargo.toml");
        if cargo_toml.is_file() && !cargo_workspace_members.contains(dir) {
            let meta = inspect_cargo_toml(&cargo_toml, dir);
            for member in &meta.workspace_member_dirs {
                cargo_workspace_members.insert(member.clone());
            }
            if stack_allowed(StackKind::Rust, &opts.only_stacks) {
                let mut planned =
                    build_rust_checks(&rel, dir, &meta, opts.mode, timeout, opts.strict, tools);
                planned.retain(|c| !is_check_skipped(c, &opts.skip_kinds, &config.skip_checks));
                targets.push(TargetInfo {
                    rel_path: rel.clone(),
                    stack: StackKind::Rust,
                    details: meta.summary(),
                    checks_planned: planned.len(),
                });
                checks.extend(planned);
            }
        }

        // 2. Agent-Instructions bundle (rules/AGENTS.md + scripts/sync.mjs)
        if dir.join("rules").join("AGENTS.md").is_file()
            && dir.join("scripts").join("sync.mjs").is_file()
            && stack_allowed(StackKind::AgentInstructions, &opts.only_stacks)
        {
            let mut planned = build_agent_instructions_checks(&rel, dir, opts.mode, timeout, tools);
            planned.retain(|c| !is_check_skipped(c, &opts.skip_kinds, &config.skip_checks));
            targets.push(TargetInfo {
                rel_path: rel.clone(),
                stack: StackKind::AgentInstructions,
                details: "rules/AGENTS.md + sync.mjs + hooks".to_string(),
                checks_planned: planned.len(),
            });
            checks.extend(planned);
        }

        // 3. ANT JS/TS or Node/pnpm package
        let pkg_json = dir.join("package.json");
        let ant_lock = dir.join("ant.lock");
        if pkg_json.is_file() || ant_lock.is_file() {
            let pkg_val = pkg_json
                .is_file()
                .then(|| fs::read_to_string(&pkg_json).ok())
                .flatten()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let is_ant = ant_lock.is_file() || package_uses_ant(pkg_val.as_ref());
            let stack = if is_ant {
                StackKind::Ant
            } else {
                StackKind::Node
            };
            if stack_allowed(stack, &opts.only_stacks) {
                let mut planned = if is_ant {
                    build_ant_checks(&rel, dir, pkg_val.as_ref(), opts.mode, timeout, tools)
                } else {
                    build_node_checks(&rel, dir, pkg_val.as_ref(), opts.mode, timeout, tools)
                };
                planned.retain(|c| !is_check_skipped(c, &opts.skip_kinds, &config.skip_checks));
                if !planned.is_empty() || pkg_json.is_file() || ant_lock.is_file() {
                    let details = if is_ant {
                        "ANT JS/TS".to_string()
                    } else if dir.join("pnpm-lock.yaml").is_file() {
                        "Node / pnpm".to_string()
                    } else {
                        "Node / npm".to_string()
                    };
                    targets.push(TargetInfo {
                        rel_path: rel.clone(),
                        stack,
                        details,
                        checks_planned: planned.len(),
                    });
                    checks.extend(planned);
                }
            }
        }

        // 4. Python project
        let is_python = dir.join("pyproject.toml").is_file()
            || dir.join("pytest.ini").is_file()
            || dir.join("requirements.txt").is_file();
        if is_python && stack_allowed(StackKind::Python, &opts.only_stacks) {
            let mut planned = build_python_checks(&rel, dir, opts.mode, timeout, tools);
            planned.retain(|c| !is_check_skipped(c, &opts.skip_kinds, &config.skip_checks));
            targets.push(TargetInfo {
                rel_path: rel.clone(),
                stack: StackKind::Python,
                details: "Python".to_string(),
                checks_planned: planned.len(),
            });
            checks.extend(planned);
        }
    }

    // 5. Custom checks from .tesla.toml / .vibetest.toml
    if !config.custom.is_empty() && stack_allowed(StackKind::Custom, &opts.only_stacks) {
        let mut custom_planned = 0usize;
        for (idx, custom) in config.custom.iter().enumerate() {
            if !custom.modes.contains(&opts.mode) {
                continue;
            }
            let cwd = match &custom.cwd {
                Some(sub) if !sub.trim().is_empty() && sub.trim() != "." => abs_root.join(sub),
                _ => abs_root.clone(),
            };
            let rel_cwd = rel_display(&abs_root, &cwd);
            if let Some(filter) = &opts.path_filter
                && !filter.trim().is_empty()
                && !rel_cwd
                    .to_ascii_lowercase()
                    .contains(&filter.trim().to_ascii_lowercase())
                && !custom
                    .name
                    .to_ascii_lowercase()
                    .contains(&filter.trim().to_ascii_lowercase())
            {
                continue;
            }
            let spec = CheckSpec {
                id: format!("custom:{idx}:{}", slug(&custom.name)),
                name: custom.name.clone(),
                target_rel: rel_cwd,
                stack: StackKind::Custom,
                kind: CheckKind::Custom,
                program: custom.program.clone(),
                args: custom.args.clone(),
                cwd,
                env: BTreeMap::new(),
                timeout_secs: custom.timeout_secs.unwrap_or(timeout),
                warn_only: custom.warn_only,
                skip_reason: None,
            };
            if !is_check_skipped(&spec, &opts.skip_kinds, &config.skip_checks) {
                custom_planned += 1;
                checks.push(spec);
            }
        }
        if custom_planned > 0 {
            targets.push(TargetInfo {
                rel_path: ".".to_string(),
                stack: StackKind::Custom,
                details: ".tesla.toml custom checks".to_string(),
                checks_planned: custom_planned,
            });
        }
    }

    Ok(DiscoveryPlan {
        targets,
        checks,
        changed_mode_applied: changed_paths.is_some(),
    })
}

#[derive(Debug, Default)]
struct CargoMeta {
    is_workspace: bool,
    has_package: bool,
    has_default_features: bool,
    workspace_member_dirs: Vec<PathBuf>,
}

impl CargoMeta {
    fn summary(&self) -> String {
        match (self.is_workspace, self.has_default_features) {
            (true, _) => "Cargo workspace".to_string(),
            (false, true) => "Rust crate (with default features)".to_string(),
            (false, false) => "Rust crate".to_string(),
        }
    }
}

fn inspect_cargo_toml(path: &Path, dir: &Path) -> CargoMeta {
    let Ok(raw) = fs::read_to_string(path) else {
        return CargoMeta::default();
    };
    let Ok(val) = toml::from_str::<toml::Value>(&raw) else {
        return CargoMeta::default();
    };

    let has_package = val.get("package").is_some();
    let is_workspace = val.get("workspace").is_some();
    let has_default_features = val
        .get("features")
        .and_then(|f| f.get("default"))
        .and_then(|d| d.as_array())
        .map(|arr| !arr.is_empty())
        .unwrap_or(false);

    let mut member_dirs = Vec::new();
    if let Some(members) = val
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
    {
        for m in members {
            if let Some(m_str) = m.as_str() {
                if let Some(prefix) = m_str.strip_suffix("/*") {
                    let base = dir.join(prefix);
                    if let Ok(rd) = fs::read_dir(&base) {
                        for entry in rd.flatten() {
                            if entry.path().is_dir() {
                                member_dirs.push(strip_verbatim_prefix(
                                    fs::canonicalize(entry.path()).unwrap_or_else(|_| entry.path()),
                                ));
                            }
                        }
                    }
                } else {
                    let p = dir.join(m_str);
                    if p.is_dir() {
                        member_dirs.push(strip_verbatim_prefix(fs::canonicalize(&p).unwrap_or(p)));
                    }
                }
            }
        }
    }

    CargoMeta {
        is_workspace,
        has_package,
        has_default_features,
        workspace_member_dirs: member_dirs,
    }
}

fn build_rust_checks(
    rel: &str,
    dir: &Path,
    meta: &CargoMeta,
    mode: RunMode,
    timeout: u64,
    strict: bool,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    if !meta.has_package && !meta.is_workspace {
        return out;
    }

    let cargo_missing = (!tools.cargo).then(|| "cargo is not installed on PATH".to_string());
    let ws_args: Vec<String> = if meta.is_workspace {
        vec!["--workspace".to_string()]
    } else {
        Vec::new()
    };

    match mode {
        RunMode::Quick => {
            let mut args = vec!["check".to_string()];
            args.extend(ws_args.clone());
            args.push("--all-targets".to_string());
            out.push(CheckSpec {
                id: format!("rust:{rel}:check"),
                name: "cargo check --all-targets".to_string(),
                target_rel: rel.to_string(),
                stack: StackKind::Rust,
                kind: CheckKind::Typecheck,
                program: "cargo".to_string(),
                args,
                cwd: dir.to_path_buf(),
                env: BTreeMap::new(),
                timeout_secs: timeout,
                warn_only: false,
                skip_reason: cargo_missing,
            });
        }
        RunMode::Standard | RunMode::Full => {
            if tools.clippy {
                let mut args = vec!["clippy".to_string()];
                args.extend(ws_args.clone());
                args.push("--all-targets".to_string());
                if strict {
                    args.push("--".to_string());
                    args.push("-D".to_string());
                    args.push("warnings".to_string());
                }
                out.push(CheckSpec {
                    id: format!("rust:{rel}:clippy"),
                    name: if strict {
                        "cargo clippy --all-targets (-D warnings)".to_string()
                    } else {
                        "cargo clippy --all-targets".to_string()
                    },
                    target_rel: rel.to_string(),
                    stack: StackKind::Rust,
                    kind: CheckKind::Lint,
                    program: "cargo".to_string(),
                    args,
                    cwd: dir.to_path_buf(),
                    env: BTreeMap::new(),
                    timeout_secs: timeout,
                    warn_only: false,
                    skip_reason: cargo_missing.clone(),
                });
            } else {
                let mut args = vec!["check".to_string()];
                args.extend(ws_args.clone());
                args.push("--all-targets".to_string());
                out.push(CheckSpec {
                    id: format!("rust:{rel}:check"),
                    name: "cargo check --all-targets".to_string(),
                    target_rel: rel.to_string(),
                    stack: StackKind::Rust,
                    kind: CheckKind::Typecheck,
                    program: "cargo".to_string(),
                    args,
                    cwd: dir.to_path_buf(),
                    env: BTreeMap::new(),
                    timeout_secs: timeout,
                    warn_only: false,
                    skip_reason: cargo_missing.clone(),
                });
            }

            let mut test_args = vec!["test".to_string()];
            test_args.extend(ws_args.clone());
            out.push(CheckSpec {
                id: format!("rust:{rel}:test"),
                name: "cargo test".to_string(),
                target_rel: rel.to_string(),
                stack: StackKind::Rust,
                kind: CheckKind::Test,
                program: "cargo".to_string(),
                args: test_args,
                cwd: dir.to_path_buf(),
                env: BTreeMap::new(),
                timeout_secs: timeout,
                warn_only: false,
                skip_reason: cargo_missing.clone(),
            });

            if mode == RunMode::Full {
                if meta.has_default_features {
                    let mut no_def = vec!["check".to_string()];
                    no_def.extend(ws_args.clone());
                    no_def.push("--no-default-features".to_string());
                    out.push(CheckSpec {
                        id: format!("rust:{rel}:no-default-features"),
                        name: "cargo check --no-default-features".to_string(),
                        target_rel: rel.to_string(),
                        stack: StackKind::Rust,
                        kind: CheckKind::Typecheck,
                        program: "cargo".to_string(),
                        args: no_def,
                        cwd: dir.to_path_buf(),
                        env: BTreeMap::new(),
                        timeout_secs: timeout,
                        warn_only: false,
                        skip_reason: cargo_missing.clone(),
                    });
                }

                let fmt_skip = if !tools.cargo {
                    cargo_missing
                } else if !tools.rustfmt {
                    Some("rustfmt is not installed".to_string())
                } else {
                    None
                };
                out.push(CheckSpec {
                    id: format!("rust:{rel}:fmt"),
                    name: "cargo fmt --check".to_string(),
                    target_rel: rel.to_string(),
                    stack: StackKind::Rust,
                    kind: CheckKind::Format,
                    program: "cargo".to_string(),
                    args: vec![
                        "fmt".to_string(),
                        "--all".to_string(),
                        "--".to_string(),
                        "--check".to_string(),
                    ],
                    cwd: dir.to_path_buf(),
                    env: BTreeMap::new(),
                    timeout_secs: timeout,
                    warn_only: true,
                    skip_reason: fmt_skip,
                });
            }
        }
    }

    out
}

fn build_agent_instructions_checks(
    rel: &str,
    dir: &Path,
    mode: RunMode,
    timeout: u64,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    let (ant_prog, skip_reason) = match &tools.ant {
        Some(p) => (p.clone(), None),
        None => (
            "ant".to_string(),
            Some("ANT runtime (ant) not found on PATH or %USERPROFILE%\\.ant\\bin".to_string()),
        ),
    };

    out.push(CheckSpec {
        id: format!("agent:{rel}:sync-dry-run"),
        name: "ant scripts/sync.mjs --dry-run".to_string(),
        target_rel: rel.to_string(),
        stack: StackKind::AgentInstructions,
        kind: CheckKind::Typecheck,
        program: ant_prog.clone(),
        args: vec!["scripts/sync.mjs".to_string(), "--dry-run".to_string()],
        cwd: dir.to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: timeout,
        warn_only: false,
        skip_reason: skip_reason.clone(),
    });

    if matches!(mode, RunMode::Standard | RunMode::Full) {
        for test_file in find_js_test_files(dir) {
            let rel_file = test_file
                .strip_prefix(dir)
                .unwrap_or(&test_file)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(CheckSpec {
                id: format!("agent:{rel}:{}", slug(&rel_file)),
                name: format!("ant {rel_file}"),
                target_rel: rel.to_string(),
                stack: StackKind::AgentInstructions,
                kind: CheckKind::Test,
                program: ant_prog.clone(),
                args: vec![rel_file],
                cwd: dir.to_path_buf(),
                env: BTreeMap::new(),
                timeout_secs: timeout,
                warn_only: false,
                skip_reason: skip_reason.clone(),
            });
        }
    }

    out
}

fn build_ant_checks(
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
                warn_only: false,
                skip_reason: ant_skip.clone(),
            });
        }
    }

    out
}

fn build_node_checks(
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

fn build_python_checks(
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
                    warn_only: false,
                    skip_reason: py_skip,
                });
            }
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn make_script_check(
    id: String,
    name: String,
    rel: &str,
    stack: StackKind,
    kind: CheckKind,
    program: &str,
    args: Vec<String>,
    dir: &Path,
    timeout: u64,
    script_body: &str,
    existing_skip: Option<String>,
) -> CheckSpec {
    let skip_reason = existing_skip
        .or_else(|| script_body_has_exe_builder(script_body))
        .or_else(|| forbidden_exe_builder_reason(program, &args));
    CheckSpec {
        id,
        name,
        target_rel: rel.to_string(),
        stack,
        kind,
        program: program.to_string(),
        args,
        cwd: dir.to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: timeout,
        warn_only: false,
        skip_reason,
    }
}

fn package_uses_ant(pkg_val: Option<&Value>) -> bool {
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

fn is_placeholder_npm_test(body: &str) -> bool {
    body.to_ascii_lowercase().contains("no test specified")
}

fn find_js_test_files(dir: &Path) -> Vec<PathBuf> {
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

fn collect_top_level_python_targets(dir: &Path) -> Vec<String> {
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

fn dir_contains_py(dir: &Path, depth: usize) -> bool {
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

fn has_python_tests(dir: &Path) -> bool {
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

fn resolve_python_exe(dir: &Path, global_python: bool) -> (String, bool) {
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

fn probe_cmd(program: &str, args: &[&str]) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn pnpm_cmd() -> &'static str {
    if cfg!(windows) { "pnpm.cmd" } else { "pnpm" }
}

fn npm_cmd() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}

fn collect_dirs(
    root: &Path,
    current: &Path,
    depth: usize,
    max_depth: usize,
    extra_ignored: &HashSet<String>,
    out: &mut Vec<PathBuf>,
) {
    out.push(current.to_path_buf());
    if depth >= max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(current) else {
        return;
    };
    let mut children: Vec<PathBuf> = rd
        .flatten()
        .filter_map(|e| {
            let meta = fs::symlink_metadata(e.path()).ok()?;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if DEFAULT_IGNORED_DIRS.contains(&name.as_str()) || extra_ignored.contains(&name) {
                return None;
            }
            if name.starts_with('.') {
                return None;
            }
            Some(e.path())
        })
        .collect();
    children.sort();
    for child in children {
        if child.starts_with(root) {
            collect_dirs(root, &child, depth + 1, max_depth, extra_ignored, out);
        }
    }
}

fn detect_changed_paths(root: &Path) -> Option<Vec<String>> {
    let mut cmd = Command::new("git");
    cmd.args(["status", "--porcelain"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let mut paths = Vec::new();
    for line in raw.lines() {
        if line.len() < 4 {
            continue;
        }
        let p = line[3..].trim();
        let clean = p.split(" -> ").last().unwrap_or(p).trim_matches('"');
        if !clean.is_empty() {
            paths.push(clean.replace('\\', "/"));
        }
    }
    Some(paths)
}

fn target_matches_changed(target_rel: &str, changed_paths: &[String]) -> bool {
    if changed_paths.is_empty() {
        return false;
    }
    if target_rel == "." {
        return true;
    }
    let prefix = format!("{}/", target_rel.trim_end_matches('/'));
    changed_paths
        .iter()
        .any(|p| p == target_rel || p.starts_with(&prefix) || !p.contains('/'))
}

fn stack_allowed(stack: StackKind, only_stacks: &[String]) -> bool {
    if only_stacks.is_empty() {
        return true;
    }
    let name = stack.as_str();
    only_stacks.iter().any(|s| {
        let lower = s.trim().to_ascii_lowercase();
        lower == name
            || (stack == StackKind::AgentInstructions
                && matches!(lower.as_str(), "agent" | "agents" | "hooks"))
    })
}

fn is_check_skipped(spec: &CheckSpec, cli_skips: &[String], cfg_skips: &[String]) -> bool {
    let kind_name = spec.kind.as_str();
    let stack_name = spec.stack.as_str();
    cli_skips.iter().chain(cfg_skips.iter()).any(|s| {
        let lower = s.trim().to_ascii_lowercase();
        !lower.is_empty()
            && (lower == kind_name
                || lower == stack_name
                || lower == spec.id.to_ascii_lowercase()
                || (lower == "fmt" && spec.kind == CheckKind::Format)
                || (lower == "clippy" && spec.id.ends_with(":clippy")))
    })
}

pub fn rel_display(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_string(),
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

pub fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str() {
            if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
                return PathBuf::from(format!(r"\\{rest}"));
            }
            if let Some(rest) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(rest);
            }
        }
    }
    path
}

fn slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}
