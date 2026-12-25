# Agent-Instructions Maintenance Rules

This folder (`Agent-Instructions/`) is the single source of truth for the rules, skills, hooks and scripts of every coding agent.

## Workflow Rules

1. **Edit here, then sync**: Edit `rules/AGENTS.md`, `skills/*/`, `hooks/*`, `scripts/finish-push.mjs`, or `../actions/*` in this repo and run `ant .\scripts\sync.mjs` to install for every agent found (`--agent antigravity|claude|all` to choose).
2. **Watch token budgets**: Keep `rules/AGENTS.md` well under `19,000` B warn / `24,000` B hard cap (target `< 10 KB`) and keep each skill's idle frontmatter description `< 260` B (`pharos tokens .`). Move detailed manuals into `skills/*/SKILL.md`, `references/`, or `docs/`.
3. **Keep hooks fast & stdout-clean**: `hooks/safety-guard.mjs` and `hooks/long-work-ping.mjs` run via `%USERPROFILE%\.ant\bin\ant.exe`. Keep them importable (`decide`, `handle`), because the Claude Code adapter calls them directly. Emit strictly one JSON object to `stdout`, never block `Stop` if offline, and test against synthetic JSON payloads after edits.
4. **Portable paths**: Always use `%USERPROFILE%`, `~`, or `os.homedir()` — never hardcode personal usernames.
5. **Verify after edits**:
   - `ant .\scripts\sync.mjs --dry-run` then `ant .\scripts\sync.mjs`
   - `tesla run .. --only ant --json` (hooks, sync, installer, 3 finish-push files, Claude adapter, website)
   - `pharos sync-status --json` & `pharos tokens .` (or `cargo run --quiet --manifest-path ..\utils\pharos\Cargo.toml -- ...`)

## Current Status

- 16 rules (~9.6 KB), 11 skills (10 stable + WIP `ssh-remote-ops`), 4 playbooks, 2 hooks, `finish-push.mjs` and `vibemaxxer.mjs`. Shared files live in `~/.vibemaxxer`; copies stay in `~/.gemini/config/` for older prompts. Guard cases for both agents are in `tests/guard_cases.mjs`.
