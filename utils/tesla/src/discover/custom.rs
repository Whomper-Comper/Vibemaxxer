//! The `[[custom]]` checks of `.tesla.toml`.

use super::*;

pub(super) fn add_custom_checks(
    draft: &mut Draft,
    abs_root: &Path,
    config: &TeslaConfig,
    mode: RunMode,
    timeout: u64,
    selection: &Selection,
    changed_paths: Option<&[String]>,
) {
    let mut planned = Vec::new();
    for (idx, custom) in config.custom.iter().enumerate() {
        if !selection.has_stack(StackKind::Custom) && !selection.has_program(&custom.program) {
            continue;
        }
        if let Some(changed) = changed_paths
            && !custom.paths.is_empty()
            && !custom.paths.iter().any(|p| path_changed(p, changed))
        {
            continue;
        }
        let cwd = match &custom.cwd {
            Some(sub) if !sub.trim().is_empty() && sub.trim() != "." => abs_root.join(sub),
            _ => abs_root.to_path_buf(),
        };
        let rel_cwd = rel_display(abs_root, &cwd);
        if !selection.has_text(&rel_cwd) && !selection.has_text(&custom.name) {
            continue;
        }
        if !custom.modes.contains(&mode) {
            draft.other_mode += 1;
            continue;
        }
        planned.push(CheckSpec {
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
        });
    }
    if !planned.is_empty() {
        draft.add(".", StackKind::Custom, ".tesla.toml custom checks", planned);
    }
}
