# Meerkat — Agent Guidance

- **Crate**: `utils/meerkat/` (binary: `meerkat`, Rust edition `2024`).
- **Purpose**: Parallel multi-repo watch (`meerkat watch`) spotting unpushed commits, dirty trees, stashes, secondary worktrees, and non-noreply Git emails without printing personal email addresses.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
