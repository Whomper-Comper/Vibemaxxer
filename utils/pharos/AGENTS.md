# Pharos — Agent Instructions

`utils/pharos/` is the 100% read-only diagnostics CLI (`env`, `sync-status`, `doctor`, `tokens`).

- **Zero secret leaks**: Never store or print `.env` values, MCP `env` blocks (`mcp_config.json`, `~/.claude.json`), or non-noreply Git `user.email` addresses.
- **Token accuracy**: `tokens` separates per-turn fixed prompt overhead (`AGENTS.md`, workspace rules, skill idle frontmatters, lazy MCP tool-name stubs) from on-disk cached MCP JSON schemas.
- **Sync list**: `src/sync_check.rs` mirrors `Agent-Instructions/scripts/sync.mjs`; change both together.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
