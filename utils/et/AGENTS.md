# ET — Agent Guidance

- **Crate**: `utils/et/` (binary: `et`, Rust edition `2024`).
- **Purpose**: Secret-safe `.env` key diff (`et env`), BLAKE3 `~/.gemini` sync-drift check (`et sync-status`), and local toolchain/MCP/`.venv` doctor (`et doctor`).
- **Hard invariant**: Never print, store, or serialize `.env` values, raw personal emails, or `mcp_config.json` `env` maps.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
