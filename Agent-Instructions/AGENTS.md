# Maintaining Agent-Instructions

This folder is the only source of the rules, skills, hooks and scripts of every coding agent.

1. **Edit here, then sync.** Change `rules/AGENTS.md`, `skills/`, `hooks/`, `scripts/` or `../actions/`, never the installed copies. Then run `vibemaxxer sync --dry-run` and `vibemaxxer sync`, which covers every agent found (`--agent antigravity|claude|all` to choose) and Antigravity's separate profile in T3 Code.
2. **Keep it small: every chat loads it again.** `rules/AGENTS.md` stays under 10,000 B (Tesla warns at 19,000 B, agents cut it off at 24,000 B), each skill description under 260 B and as short as it can be. Details go into `skills/*/SKILL.md`, `references/` or `docs/`. Measure with `pharos tokens .`.
3. **Hooks** run with `%USERPROFILE%\.ant\bin\ant.exe` around every command, so keep them fast. They print exactly one JSON object and never hold up `Stop` when offline. The Claude Code adapter imports `decide`, `handle`, `noteApprovals` and `notedApprovals`: keep those exports. Try every change with made-up JSON input, and add guard decisions to `tests/guard_cases.mjs`, which covers both agents.
4. **Paths**: `%USERPROFILE%`, `~` or `os.homedir()`, never a real user name.
5. **Check**: `tesla run .. --only ant` (every ANT suite), then `pharos sync-status` and `pharos tokens .`.
