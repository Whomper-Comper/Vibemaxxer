//! The Agent-Instructions bundle.

use super::*;

pub(super) fn build_agent_instructions_checks(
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
        prepare: None,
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
                prepare: None,
                warn_only: false,
                skip_reason: skip_reason.clone(),
            });
        }
    }

    out
}
