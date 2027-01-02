use crate::agents::{Agent, AgentHomes};
use crate::common::{
    AGENTS_MD_MAX_BYTES, AGENTS_MD_WARN_BYTES, is_reparse_or_symlink, strip_verbatim,
};
use crate::model::{SyncScope, SyncStatusReport};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_agent_instructions_source() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        let direct = cwd.join("Agent-Instructions");
        if direct.join("rules").join("AGENTS.md").is_file() {
            return Some(direct);
        }
        if cwd.join("rules").join("AGENTS.md").is_file() {
            return Some(cwd);
        }
    }
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| {
            PathBuf::from(h)
                .join("Downloads")
                .join("Vibecode-QOL")
                .join("Agent-Instructions")
        })
        .filter(|p| p.join("rules").join("AGENTS.md").is_file())
}

/// Compares the repository with what `sync.mjs` installed: the shared files, then each agent.
pub fn check_sync_status(
    source: &Path,
    homes: &AgentHomes,
    agents: &[Agent],
) -> Result<SyncStatusReport> {
    let source = strip_verbatim(
        fs::canonicalize(source)
            .with_context(|| format!("Missing Agent-Instructions source: {}", source.display()))?,
    );
    let rules = source.join("rules").join("AGENTS.md");
    if !rules.is_file() {
        bail!("Expected rules/AGENTS.md inside {}", source.display());
    }
    let agents_md_bytes = fs::metadata(&rules)?.len();
    let repo = source.parent().unwrap_or(&source).to_path_buf();

    let mut scopes = vec![check_shared(&source, &repo, &homes.shared)?];
    for agent in agents {
        match agent {
            Agent::Antigravity => {
                scopes.push(check_antigravity(&source, &repo, &homes.gemini)?);
                scopes.extend(check_antigravity_in_t3(&source, &homes.t3_antigravity)?);
            }
            Agent::Claude => scopes.push(check_claude(&source, &repo, &homes.claude)?),
        }
    }
    Ok(SyncStatusReport {
        source: source.to_string_lossy().replace('\\', "/"),
        in_sync: scopes.iter().all(|s| s.in_sync),
        agents_md_bytes,
        agents_md_warn: agents_md_bytes >= AGENTS_MD_WARN_BYTES,
        agents_md_over_cap: agents_md_bytes >= AGENTS_MD_MAX_BYTES,
        scopes,
    })
}

const HOOKS: [&str; 3] = [
    "user-approval.mjs",
    "safety-guard.mjs",
    "long-work-ping.mjs",
];
const CLAUDE_ADAPTER: &str = "claude-hook-adapter.mjs";
const ADAPTER_PATH: &str = ".vibemaxxer/hooks/claude-hook-adapter.mjs";

struct Checker<'a> {
    target: &'a Path,
    scope: SyncScope,
}

impl<'a> Checker<'a> {
    fn new(name: &str, target: &'a Path) -> Self {
        Self {
            target,
            scope: SyncScope {
                name: name.to_string(),
                target: target.to_string_lossy().replace('\\', "/"),
                in_sync: true,
                checked_files: 0,
                modified: Vec::new(),
                missing_in_target: Vec::new(),
                extra_in_managed: Vec::new(),
            },
        }
    }

    /// The installed file must be identical to `src`.
    fn same(&mut self, src: &Path, rel: String) -> Result<()> {
        let expected = hash_file(src)?;
        self.matches(rel, |bytes| blake3::hash(bytes) == expected);
        Ok(())
    }

    /// The installed file must exist and satisfy `ok` (for generated or merged files).
    fn matches(&mut self, rel: String, ok: impl Fn(&[u8]) -> bool) {
        self.scope.checked_files += 1;
        match fs::read(self.target.join(&rel)) {
            Ok(bytes) if ok(&bytes) => {}
            Ok(_) => self.scope.modified.push(rel),
            Err(_) => self.scope.missing_in_target.push(rel),
        }
    }

    /// The installed folder must hold exactly the files in `src`.
    fn folder(&mut self, src: &Path, prefix: &str) -> Result<()> {
        let files = collect_rel_files(src);
        for rel in &files {
            self.same(&src.join(rel), format!("{prefix}/{rel}"))?;
        }
        for rel in collect_rel_files(&self.target.join(prefix)) {
            if !files.contains(&rel) {
                self.scope.extra_in_managed.push(format!("{prefix}/{rel}"));
            }
        }
        Ok(())
    }

    fn skills(&mut self, source: &Path, prefix: &str) -> Result<()> {
        let skills = source.join("skills");
        for name in sorted_names(&skills, Path::is_dir) {
            self.folder(&skills.join(&name), &format!("{prefix}/{name}"))?;
        }
        Ok(())
    }

    fn hooks(&mut self, source: &Path, prefix: &str) -> Result<()> {
        for hook in HOOKS {
            self.same(&source.join("hooks").join(hook), format!("{prefix}/{hook}"))?;
        }
        Ok(())
    }

    fn claude_adapter(&mut self, repo: &Path, prefix: &str) -> Result<()> {
        let adapter = repo.join("claude/hooks").join(CLAUDE_ADAPTER);
        self.same(&adapter, format!("{prefix}/{CLAUDE_ADAPTER}"))
    }

    /// `<name>.mjs` and the folder `<name>` with its modules.
    fn script(&mut self, source: &Path, name: &str, prefix: &str) -> Result<()> {
        let scripts = source.join("scripts");
        let file = format!("{name}.mjs");
        self.same(&scripts.join(&file), format!("{prefix}/{file}"))?;
        self.folder(&scripts.join(name), &format!("{prefix}/{name}"))
    }

    fn done(mut self) -> SyncScope {
        self.scope.in_sync = self.scope.modified.is_empty()
            && self.scope.missing_in_target.is_empty()
            && self.scope.extra_in_managed.is_empty();
        self.scope
    }
}

fn check_shared(source: &Path, repo: &Path, target: &Path) -> Result<SyncScope> {
    let mut c = Checker::new("shared", target);
    c.hooks(source, "hooks")?;
    c.claude_adapter(repo, "hooks")?;
    c.script(source, "finish-push", "scripts")?;
    // Older checkouts do not have it.
    if source.join("scripts/chompzilla.mjs").is_file() {
        c.script(source, "chompzilla", "scripts")?;
    }
    c.same(
        &source.join("scripts/vibemaxxer.mjs"),
        "scripts/vibemaxxer.mjs".to_string(),
    )?;
    for name in action_files(repo) {
        c.same(&repo.join("actions").join(&name), format!("actions/{name}"))?;
    }
    // Tells the installed `vibemaxxer` command where this repository is.
    c.matches("source.json".to_string(), |bytes| {
        let info: Value = serde_json::from_slice(bytes).unwrap_or_default();
        let named = info["repo"].as_str().map(fs::canonicalize);
        named.is_some_and(|dir| dir.is_ok_and(|d| strip_verbatim(d) == repo))
    });
    Ok(c.done())
}

fn check_antigravity(source: &Path, repo: &Path, target: &Path) -> Result<SyncScope> {
    let mut c = Checker::new(Agent::Antigravity.id(), target);
    c.same(&source.join("rules/AGENTS.md"), "AGENTS.md".to_string())?;
    c.same(
        &source.join("hooks/hooks.json"),
        "config/hooks.json".to_string(),
    )?;
    c.skills(source, "config/skills")?;
    // Copies kept at the locations used before ~/.vibemaxxer.
    c.hooks(source, "config/hooks")?;
    c.script(source, "finish-push", "config/scripts")?;
    for name in action_files(repo) {
        c.same(
            &repo.join("actions").join(&name),
            format!("config/actions/{name}"),
        )?;
    }
    Ok(c.done())
}

/// T3 Code gives its Antigravity profiles the rules and skills, but no hooks. `None` when there
/// is no such profile.
fn check_antigravity_in_t3(source: &Path, target: &Path) -> Result<Option<SyncScope>> {
    let mut c = Checker::new("antigravity-t3", target);
    for id in sorted_names(target, |profile| profile.join("config").is_dir()) {
        c.same(
            &source.join("hooks/hooks.json"),
            format!("{id}/config/hooks.json"),
        )?;
    }
    Ok(Some(c.done()).filter(|scope| scope.checked_files > 0))
}

fn check_claude(source: &Path, repo: &Path, target: &Path) -> Result<SyncScope> {
    let mut c = Checker::new(Agent::Claude.id(), target);
    c.same(
        &source.join("rules/AGENTS.md"),
        "vibemaxxer/AGENTS.md".to_string(),
    )?;
    c.same(
        &repo.join("claude/rules/CLAUDE-OVERLAY.md"),
        "vibemaxxer/CLAUDE-OVERLAY.md".to_string(),
    )?;
    c.skills(source, "skills")?;
    // These files also hold the user's own content, so only our part is checked.
    c.matches("CLAUDE.md".to_string(), |bytes| {
        let text = String::from_utf8_lossy(bytes);
        text.contains("<!-- vibemaxxer:start")
            && text.contains("vibemaxxer/AGENTS.md")
            && text.contains("vibemaxxer/CLAUDE-OVERLAY.md")
    });
    let installer = fs::read_to_string(source.join("scripts/sync.mjs")).unwrap_or_default();
    c.matches("settings.json".to_string(), |bytes| {
        serde_json::from_slice(bytes).is_ok_and(|settings| has_our_settings(&settings, &installer))
    });
    for name in action_files(repo) {
        if !name.eq_ignore_ascii_case("readme.md") {
            let playbook = format!(".vibemaxxer/actions/{name}");
            c.matches(format!("commands/vm-{name}"), |bytes| {
                String::from_utf8_lossy(bytes).contains(&playbook)
            });
        }
    }
    // Sessions that are still open use the hooks at their previous location.
    c.hooks(source, "vibemaxxer/hooks")?;
    c.claude_adapter(repo, "vibemaxxer/hooks")?;
    Ok(c.done())
}

/// Our hooks, and some choice about the credit lines in commits. The list of guarded tools must
/// be the one in `installer`: with an older list, the guard would miss commands.
fn has_our_settings(settings: &Value, installer: &str) -> bool {
    let ours = |event: &str| {
        let mut entries = settings["hooks"][event].as_array()?.iter();
        entries.find(|e| e["hooks"].to_string().contains(ADAPTER_PATH))
    };
    let tools = ours("PreToolUse").and_then(|e| e["matcher"].as_str());
    tools.is_some_and(|tools| installer.contains(&format!("\"{tools}\"")))
        && ours("UserPromptSubmit").is_some()
        && ours("Stop").is_some()
        && settings.get("attribution").is_some()
}

fn action_files(repo: &Path) -> Vec<String> {
    let mut names = sorted_names(&repo.join("actions"), Path::is_file);
    names.retain(|n| n.ends_with(".md"));
    names
}

fn sorted_names(dir: &Path, keep: fn(&Path) -> bool) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| keep(&e.path()))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

fn hash_file(path: &Path) -> Result<blake3::Hash> {
    let bytes = fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(blake3::hash(&bytes))
}

fn collect_rel_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file()
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}
