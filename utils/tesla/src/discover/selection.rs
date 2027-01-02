//! What `--only` and `--filter` pick.

use super::*;
use crate::config::CustomCheckConfig;
use crate::safety::normalize_cmd_name;
use std::collections::BTreeSet;

/// The stacks and folders picked with `--only` and `--filter`. The default picks everything.
#[derive(Debug, Default)]
pub(super) struct Selection {
    only: Vec<StackKind>,
    filter: String,
    /// The options as they were typed, for messages.
    pub(super) asked: String,
}

impl Selection {
    /// Fails with the names that are not a stack.
    pub(super) fn parse(opts: &DiscoverOptions) -> Result<Self, String> {
        let mut asked = Vec::new();
        let mut only = Vec::new();
        let mut unknown = Vec::new();
        let names: Vec<&str> = opts
            .only_stacks
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        for name in &names {
            match StackKind::from_name(name) {
                Some(stack) => only.push(stack),
                None => unknown.push(format!("\"{name}\"")),
            }
        }
        if !unknown.is_empty() {
            return Err(unknown.join(", "));
        }
        if !names.is_empty() {
            asked.push(format!("--only {}", names.join(",")));
        }

        // Folders are written `utils/tesla`, but a Windows shell completes `.\utils\tesla\`.
        let raw = opts.path_filter.as_deref().unwrap_or_default().trim();
        let filter = comparable(raw);
        let filter = filter.trim_start_matches("./").trim_end_matches('/');
        if !filter.is_empty() {
            asked.push(format!("--filter \"{raw}\""));
        }
        Ok(Self {
            only,
            filter: filter.to_string(),
            asked: asked.join(" "),
        })
    }

    pub(super) fn has_stack(&self, stack: StackKind) -> bool {
        self.only.is_empty() || self.only.contains(&stack)
    }

    /// `--only ant` also means a custom check that ANT runs.
    pub(super) fn has_program(&self, program: &str) -> bool {
        stack_of_program(program).is_some_and(|stack| self.has_stack(stack))
    }

    /// Whether a folder or the name of a custom check contains the `--filter` text.
    pub(super) fn has_text(&self, text: &str) -> bool {
        comparable(text).contains(&self.filter)
    }
}

fn comparable(text: &str) -> String {
    text.replace('\\', "/").to_ascii_lowercase()
}

/// The stack that `program` is the tool of.
fn stack_of_program(program: &str) -> Option<StackKind> {
    match normalize_cmd_name(program).as_str() {
        "cargo" => Some(StackKind::Rust),
        "ant" => Some(StackKind::Ant),
        "node" | "npm" | "npx" | "pnpm" => Some(StackKind::Node),
        "python" | "python3" | "py" => Some(StackKind::Python),
        _ => None,
    }
}

/// Names every stack that `--only` can pick here.
pub(super) fn describe_stacks(targets: &[TargetInfo], custom: &[CustomCheckConfig]) -> String {
    let mut stacks: BTreeSet<StackKind> = targets.iter().map(|t| t.stack).collect();
    if stacks.contains(&StackKind::AgentInstructions) {
        stacks.insert(StackKind::Ant);
    }
    for check in custom {
        stacks.insert(StackKind::Custom);
        stacks.extend(stack_of_program(&check.program));
    }
    if stacks.is_empty() {
        return "No test suite found here.".to_string();
    }
    let names: Vec<&str> = stacks.into_iter().map(StackKind::as_str).collect();
    format!("Stacks found here: {}.", names.join(", "))
}
