//! The plan while it is put together, and the reason when it stays empty.

use super::*;

#[derive(Debug, Default)]
pub(super) struct Draft {
    pub(super) targets: Vec<TargetInfo>,
    pub(super) checks: Vec<CheckSpec>,
    /// Files that `--changed` found. `None` without it, or when Git cannot tell.
    pub(super) changed_files: Option<usize>,
    /// Custom checks that only run in another mode.
    pub(super) other_mode: usize,
    /// What `--skip` and `skip_checks` name, in lower case.
    skip: Vec<String>,
    skipped: usize,
}

impl Draft {
    pub(super) fn new(opts: &DiscoverOptions, config: &TeslaConfig) -> Self {
        let skip = opts
            .skip_kinds
            .iter()
            .chain(&config.skip_checks)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        Self {
            skip,
            ..Default::default()
        }
    }

    /// Adds a target with those of its checks that are not skipped.
    pub(super) fn add(
        &mut self,
        rel: &str,
        stack: StackKind,
        details: &str,
        mut planned: Vec<CheckSpec>,
    ) {
        let before = planned.len();
        planned.retain(|c| !is_skipped(c, &self.skip));
        self.skipped += before - planned.len();
        self.targets.push(TargetInfo {
            rel_path: rel.to_string(),
            stack,
            details: details.to_string(),
            checks_planned: planned.len(),
        });
        self.checks.extend(planned);
    }

    /// Why no check is left although the selection (`asked`) fits something here.
    pub(super) fn why_empty(&self, mode: RunMode, asked: &str) -> String {
        if self.skipped > 0 {
            return "--skip or skip_checks leaves nothing to run".to_string();
        }
        if self.other_mode > 0 || (mode == RunMode::Quick && !self.targets.is_empty()) {
            return format!("no check runs in {} mode", mode.as_str());
        }
        let no_check = if asked.is_empty() {
            "no check".to_string()
        } else {
            format!("no {asked} check")
        };
        match self.changed_files {
            None => "no test suite found".to_string(),
            Some(0) => "nothing changed since the last commit".to_string(),
            Some(1) => format!("1 changed file but {no_check} covers it"),
            Some(n) => format!("{n} changed files but {no_check} covers them"),
        }
    }
}

fn is_skipped(spec: &CheckSpec, skip: &[String]) -> bool {
    skip.iter().any(|name| {
        name == spec.kind.as_str()
            || name == spec.stack.as_str()
            || *name == spec.id.to_ascii_lowercase()
            || (name == "fmt" && spec.kind == CheckKind::Format)
            || (name == "clippy" && spec.id.ends_with(":clippy"))
    })
}
