# Agent-Instructions Maintenance Rules

This folder (`Agent-Instructions/`) is the single source of truth for global Antigravity rules, skills, and hooks.

## Workflow Rules

1. **Edit here, then sync**: Always edit `rules/AGENTS.md`, `skills/*/`, `hooks/*`, or top-level `../actions/*` inside this repository and run `ant .\scripts\sync.mjs` (or `powershell -ExecutionPolicy Bypass -File .\scripts\sync.ps1`) to deploy into `%USERPROFILE%\.gemini\`. Do not edit `~/.gemini/` copies without updating this repo first.
2. **Watch Antigravity rule caps**: Keep `rules/AGENTS.md` well under the `24,000`-byte per-file cap (target `< 18 KB`). Move bulky reference tables or playbooks into `skills/<name>/SKILL.md` and `references/`.
3. **Keep hooks fast & stdout-clean**: `hooks/safety-guard.mjs` and `hooks/long-work-ping.mjs` run via `%USERPROFILE%\.ant\bin\ant.exe`. Never write non-JSON output to `stdout`, never block `Stop` if the Discord bridge is offline, and test against synthetic JSON payloads after any edit.
4. **Keep paths portable**: Use `%USERPROFILE%`, `~`, or `os.homedir()` — never hardcode personal usernames.
5. **Verify after edits**:
   - Check `rules/AGENTS.md` size (`< 24,000` bytes).
   - Run `ant .\scripts\sync.mjs --dry-run` then `ant .\scripts\sync.mjs`.
   - Test `hooks/safety-guard.mjs` and `hooks/long-work-ping.mjs` against synthetic JSON payloads.
   - Confirm `ant --version` works.

## Current Status

- Synced to `%USERPROFILE%\.gemini\` (`AGENTS.md` with 16 rules, 9 skills including `antigravity-library`, `disk-cleanup`, and `project-organizer`, 5 synced files under `config/actions/`, `PreToolUse` safety guard, `PreInvocation`/`Stop` long-work ping hook, `sync.mjs`, and `sync.ps1`).
