use crate::config::TeslaConfig;
use crate::model::{CheckKind, CheckSpec, PrepareStep, RunMode, StackKind, TargetInfo};
use crate::safety::{forbidden_exe_builder_reason, script_body_has_exe_builder};
use anyhow::Result;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use toolkit_core::process::{hide_window, run_git};

pub use toolkit_core::paths::strip_verbatim as strip_verbatim_prefix;

mod agent_instructions;
mod changed;
mod javascript;
mod python;
mod rust;

use agent_instructions::build_agent_instructions_checks;
use changed::{
    affects_every_target, detect_changed_paths, is_doc_file, path_changed, path_contains,
    target_matches_changed,
};
pub use javascript::resolve_ant_executable;
use javascript::{
    build_ant_checks, build_node_checks, find_js_test_files, npm_cmd, package_uses_ant, pnpm_cmd,
};
use python::build_python_checks;
use rust::{
    MemberSelection, RustLimits, build_rust_checks, inspect_cargo_toml, select_changed_members,
};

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
    let build_timeout = opts
        .timeout_override
        .unwrap_or_else(|| config.build_timeout_secs.max(timeout));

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
            for member in &meta.members {
                cargo_workspace_members.insert(member.dir.clone());
            }
            let selection = match &changed_paths {
                Some(changed) if meta.is_workspace => {
                    select_changed_members(&abs_root, &rel, &meta, changed)
                }
                _ => MemberSelection::All,
            };
            if stack_allowed(StackKind::Rust, &opts.only_stacks)
                && !matches!(&selection, MemberSelection::Some(names) if names.is_empty())
            {
                let mut planned = build_rust_checks(
                    &rel,
                    dir,
                    &meta,
                    &selection,
                    opts.mode,
                    RustLimits {
                        run_secs: timeout,
                        build_secs: build_timeout,
                    },
                    opts.strict,
                    tools,
                );
                planned.retain(|c| !is_check_skipped(c, &opts.skip_kinds, &config.skip_checks));
                targets.push(TargetInfo {
                    rel_path: rel.clone(),
                    stack: StackKind::Rust,
                    details: meta.summary(&selection),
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
            if let Some(changed) = &changed_paths
                && !custom.paths.is_empty()
                && !custom.paths.iter().any(|p| path_changed(p, changed))
            {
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
                prepare: None,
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
        prepare: None,
        warn_only: false,
        skip_reason,
    }
}

fn probe_cmd(program: &str, args: &[&str]) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut cmd);
    cmd.status().map(|s| s.success()).unwrap_or(false)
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
