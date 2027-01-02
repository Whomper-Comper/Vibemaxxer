# Pharos: Agent Instructions

Read-only checks of the setup: `env`, `sync-status`, `doctor` and `tokens`. No command may ever change a file.

- **Secrets**: never store or print `.env` values, the `env` of MCP servers (`mcp_config.json`, `~/.claude.json`), or a Git `user.email` that is not a noreply address. Names of keys are fine.
- **`sync-status`**: `src/sync_check.rs` has the same file list as `Agent-Instructions/scripts/sync.mjs`; change both together. Then compare `pharos sync-status` with `vibemaxxer sync --dry-run`: they must name the same files.
- **`tokens`**: keep what every conversation loads (rules, skill descriptions, MCP tool names) apart from what only lies on the disk (cached MCP schemas).
- **Output**: agents read the plain text, so it must name everything they need. `--json` is for scripts.
- **Check**: `cargo clippy -p pharos --all-targets -- -D warnings` and `cargo test -p pharos`.
