# Agent-Instructions Maintenance Rules

This folder (`Agent-Instructions/`) is the single source of truth for global Antigravity rules, skills, hooks, and push scripts.

## Workflow Rules

1. **Edit here, then sync**: Edit `rules/AGENTS.md`, `skills/*/`, `hooks/*`, `scripts/finish-push.mjs`, or `../actions/*` in this repo and run `ant .\scripts\sync.mjs` (or `sync.ps1`) to deploy into `%USERPROFILE%\.gemini\`.
2. **Watch token budgets**: Keep `rules/AGENTS.md` well under `19,000` B warn / `24,000` B hard cap (target `< 10 KB`) and keep each skill's idle frontmatter description `< 260` B (`pharos tokens .`). Move detailed manuals into `skills/*/SKILL.md`, `references/`, or `docs/`.
3. **Keep hooks fast & stdout-clean**: `hooks/safety-guard.mjs` and `hooks/long-work-ping.mjs` run via `%USERPROFILE%\.ant\bin\ant.exe`. Emit strictly one JSON object to `stdout`, never block `Stop` if offline, and test against synthetic JSON payloads after edits.
4. **Portable paths**: Always use `%USERPROFILE%`, `~`, or `os.homedir()` — never hardcode personal usernames.
5. **Verify after edits**:
   - `ant .\scripts\sync.mjs --dry-run` then `ant .\scripts\sync.mjs`
   - `ant .\tests\hooks_test.mjs`, `ant .\tests\finish_push_test.mjs`, `ant .\tests\installer_test.mjs`
   - `pharos sync-status --json` & `pharos tokens .` (or `cargo run --quiet --manifest-path ..\utils\pharos\Cargo.toml -- ...`)

## Current Status

- Token-optimized and synced to `%USERPROFILE%\.gemini\`: 16 rules in `rules/AGENTS.md` (~8.5 KB), 11 skills (`10` stable routed to `tesla`/`radiant`/`pharos`/`magnetar` + `1` WIP `ssh-remote-ops`) with tight idle headers, 5 synced files under `config/actions/`, `config/scripts/finish-push.mjs` (Tesla-wired), `PreToolUse` safety guard, `PreInvocation`/`Stop` long-work ping hook, and 3 ANT test suites (`hooks_test.mjs`, `finish_push_test.mjs`, `installer_test.mjs`).
