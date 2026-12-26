//! Cargo crates and workspaces.

use super::*;

#[derive(Debug, Default)]
pub(super) struct CargoMeta {
    pub(super) is_workspace: bool,
    has_package: bool,
    has_default_features: bool,
    pub(super) members: Vec<CargoMember>,
}

#[derive(Debug, Clone)]
pub(super) struct CargoMember {
    name: String,
    pub(super) dir: PathBuf,
    has_default_features: bool,
    path_deps: Vec<PathBuf>,
}

/// Which workspace members a run covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MemberSelection {
    All,
    Some(Vec<String>),
}

impl CargoMeta {
    pub(super) fn summary(&self, selection: &MemberSelection) -> String {
        if self.is_workspace {
            return match selection {
                MemberSelection::All => format!("Cargo workspace ({} crates)", self.members.len()),
                MemberSelection::Some(names) => format!(
                    "Cargo workspace ({} of {} crates: {})",
                    names.len(),
                    self.members.len(),
                    names.join(", ")
                ),
            };
        }
        if self.has_default_features {
            "Rust crate (with default features)".to_string()
        } else {
            "Rust crate".to_string()
        }
    }
}

pub(super) fn read_toml(path: &Path) -> Option<toml::Value> {
    toml::from_str::<toml::Value>(&fs::read_to_string(path).ok()?).ok()
}

pub(super) fn has_default_features(val: &toml::Value) -> bool {
    val.get("features")
        .and_then(|f| f.get("default"))
        .and_then(|d| d.as_array())
        .is_some_and(|arr| !arr.is_empty())
}

pub(super) fn canonical_dir(p: &Path) -> PathBuf {
    strip_verbatim_prefix(fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
}

/// Local `path = "..."` dependencies from every dependency table, including target-specific ones.
pub(super) fn collect_path_deps(val: &toml::Value, dir: &Path, out: &mut Vec<PathBuf>) {
    for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(deps) = val.get(table).and_then(|t| t.as_table()) {
            for dep in deps.values() {
                if let Some(p) = dep.get("path").and_then(|p| p.as_str()) {
                    out.push(canonical_dir(&dir.join(p)));
                }
            }
        }
    }
    if let Some(targets) = val.get("target").and_then(|t| t.as_table()) {
        for t in targets.values() {
            collect_path_deps(t, dir, out);
        }
    }
}

pub(super) fn inspect_member(dir: &Path) -> Option<CargoMember> {
    let val = read_toml(&dir.join("Cargo.toml"))?;
    let name = val.get("package")?.get("name")?.as_str()?.to_string();
    let mut path_deps = Vec::new();
    collect_path_deps(&val, dir, &mut path_deps);
    Some(CargoMember {
        name,
        dir: canonical_dir(dir),
        has_default_features: has_default_features(&val),
        path_deps,
    })
}

pub(super) fn inspect_cargo_toml(path: &Path, dir: &Path) -> CargoMeta {
    let Some(val) = read_toml(path) else {
        return CargoMeta::default();
    };

    let mut members = Vec::new();
    if let Some(patterns) = val
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
    {
        for pattern in patterns.iter().filter_map(|m| m.as_str()) {
            if let Some(prefix) = pattern.strip_suffix("/*") {
                if let Ok(rd) = fs::read_dir(dir.join(prefix)) {
                    members.extend(rd.flatten().filter_map(|e| inspect_member(&e.path())));
                }
            } else {
                members.extend(inspect_member(&dir.join(pattern)));
            }
        }
    }
    members.sort_by(|a, b| a.name.cmp(&b.name));
    members.dedup_by(|a, b| a.name == b.name);

    CargoMeta {
        is_workspace: val.get("workspace").is_some(),
        has_package: val.get("package").is_some(),
        has_default_features: has_default_features(&val),
        members,
    }
}

/// Changed members plus every member that depends on them. A changed workspace-level
/// file that is not documentation (manifest, lockfile, config) selects all members.
pub(super) fn select_changed_members(
    abs_root: &Path,
    workspace_rel: &str,
    meta: &CargoMeta,
    changed: &[String],
) -> MemberSelection {
    let member_rels: Vec<String> = meta
        .members
        .iter()
        .map(|m| rel_display(abs_root, &m.dir))
        .collect();
    let mut selected: Vec<bool> = member_rels
        .iter()
        .map(|rel| path_changed(rel, changed))
        .collect();

    let shared_file_changed = changed.iter().any(|p| {
        affects_every_target(p)
            || (path_contains(workspace_rel, p)
                && !member_rels.iter().any(|rel| path_contains(rel, p))
                && !is_doc_file(p))
    });
    if shared_file_changed || meta.has_package {
        return MemberSelection::All;
    }

    loop {
        let mut grew = false;
        for i in 0..meta.members.len() {
            if selected[i] {
                continue;
            }
            let depends_on_selected = meta.members[i].path_deps.iter().any(|dep| {
                meta.members
                    .iter()
                    .zip(&selected)
                    .any(|(m, sel)| *sel && m.dir == *dep)
            });
            if depends_on_selected {
                selected[i] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }

    if selected.iter().all(|s| *s) {
        return MemberSelection::All;
    }
    MemberSelection::Some(
        meta.members
            .iter()
            .zip(&selected)
            .filter(|(_, sel)| **sel)
            .map(|(m, _)| m.name.clone())
            .collect(),
    )
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RustLimits {
    pub(super) run_secs: u64,
    pub(super) build_secs: u64,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_rust_checks(
    rel: &str,
    dir: &Path,
    meta: &CargoMeta,
    selection: &MemberSelection,
    mode: RunMode,
    limits: RustLimits,
    strict: bool,
    tools: &ToolAvailability,
) -> Vec<CheckSpec> {
    let mut out = Vec::new();
    if !meta.has_package && !meta.is_workspace {
        return out;
    }

    let cargo_missing = (!tools.cargo).then(|| "cargo is not installed on PATH".to_string());
    let scope: Vec<String> = match (meta.is_workspace, selection) {
        (false, _) => Vec::new(),
        (true, MemberSelection::All) => vec!["--workspace".to_string()],
        (true, MemberSelection::Some(names)) => names
            .iter()
            .flat_map(|n| ["-p".to_string(), n.clone()])
            .collect(),
    };
    let cargo = |id: String, name: &str, kind: CheckKind, args: Vec<String>| CheckSpec {
        id: format!("rust:{rel}:{id}"),
        name: name.to_string(),
        target_rel: rel.to_string(),
        stack: StackKind::Rust,
        kind,
        program: "cargo".to_string(),
        args,
        cwd: dir.to_path_buf(),
        env: BTreeMap::new(),
        timeout_secs: limits.build_secs,
        prepare: None,
        warn_only: false,
        skip_reason: cargo_missing.clone(),
    };
    let args_with = |cmd: &str, extra: &[&str]| -> Vec<String> {
        let mut args = vec![cmd.to_string()];
        args.extend(scope.iter().cloned());
        args.extend(extra.iter().map(|s| s.to_string()));
        args
    };

    if mode == RunMode::Quick || !tools.clippy {
        out.push(cargo(
            "check".to_string(),
            "cargo check --all-targets",
            CheckKind::Typecheck,
            args_with("check", &["--all-targets"]),
        ));
    } else if strict {
        out.push(cargo(
            "clippy".to_string(),
            "cargo clippy --all-targets (-D warnings)",
            CheckKind::Lint,
            args_with("clippy", &["--all-targets", "--", "-D", "warnings"]),
        ));
    } else {
        out.push(cargo(
            "clippy".to_string(),
            "cargo clippy --all-targets",
            CheckKind::Lint,
            args_with("clippy", &["--all-targets"]),
        ));
    }
    if mode == RunMode::Quick {
        return out;
    }

    let mut test = cargo(
        "test".to_string(),
        "cargo test",
        CheckKind::Test,
        args_with("test", &["--no-fail-fast"]),
    );
    test.timeout_secs = limits.run_secs;
    test.prepare = Some(PrepareStep {
        args: args_with("test", &["--no-run"]),
        timeout_secs: limits.build_secs,
    });
    out.push(test);

    if mode == RunMode::Full {
        if meta.has_package && meta.has_default_features {
            out.push(cargo(
                "no-default-features".to_string(),
                "cargo check --no-default-features",
                CheckKind::Typecheck,
                vec!["check".to_string(), "--no-default-features".to_string()],
            ));
        }
        for member in meta.members.iter().filter(|m| m.has_default_features) {
            if matches!(selection, MemberSelection::Some(names) if !names.contains(&member.name)) {
                continue;
            }
            out.push(cargo(
                format!("no-default-features:{}", member.name),
                &format!("cargo check -p {} --no-default-features", member.name),
                CheckKind::Typecheck,
                vec![
                    "check".to_string(),
                    "-p".to_string(),
                    member.name.clone(),
                    "--no-default-features".to_string(),
                ],
            ));
        }

        let mut fmt_args = vec!["fmt".to_string()];
        match selection {
            MemberSelection::Some(_) if meta.is_workspace => fmt_args.extend(scope.iter().cloned()),
            _ => fmt_args.push("--all".to_string()),
        }
        fmt_args.extend(["--".to_string(), "--check".to_string()]);
        let mut fmt = cargo(
            "fmt".to_string(),
            "cargo fmt --check",
            CheckKind::Format,
            fmt_args,
        );
        fmt.timeout_secs = limits.run_secs;
        fmt.warn_only = true;
        if fmt.skip_reason.is_none() && !tools.rustfmt {
            fmt.skip_reason = Some("rustfmt is not installed".to_string());
        }
        out.push(fmt);
    }

    out
}
