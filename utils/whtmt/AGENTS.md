# WHTMT? — Agent Guidance

- **Crate**: `utils/whtmt/` (binary: `whtmt`, Rust edition `2024`).
- **Purpose**: Measures per-turn token overhead across global/workspace `AGENTS.md`, idle skill headers, MCP tool schemas, on-demand docs, and `~/.gemini/antigravity/brain/`. Never inspects or outputs `mcp_config.json` `env` maps.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
