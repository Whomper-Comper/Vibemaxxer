# PARM — Agent Guidance

- **Crate**: `utils/parm/` (binary: `parm`, Rust edition `2024`).
- **Purpose**: Single-command cold-start context summary (`parm map . --budget 120` / `parm diff .`) to minimize exploration tool calls and tokens.
- **Modules**: `src/model.rs`, `src/scanner.rs` (Git-aware + junction-safe fallback walk & tree builder), `src/symbols.rs` (zero-dependency Rust/JS/TS/Python symbol outline), `src/git.rs` (`git -C` status/diff/commits), `src/render.rs` (budget-capped Markdown).
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
