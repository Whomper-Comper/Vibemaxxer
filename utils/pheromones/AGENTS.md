# Pheromones — Agent Guidance

- **Crate**: `utils/pheromones/` (binary: `pheromones`, Rust edition `2024`).
- **Purpose**: Single-command Rule 8 handoff & next-step breadcrumb trail (`pheromones trail .`), combining Git diff `TODO`/`FIXME` markers, `pwp` active project ports, and Tier A / Tier B (`Delete-Request`) untracked file triage.
- **Dependency**: Reuses local `../pwp` crate for Win32 port detection.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
