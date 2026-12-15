# Pheromones — Agent Handoff & Next-Step Trail CLI

Pure-Rust CLI (`pheromones`) that leaves clear next-step breadcrumbs for agents starting or handing off a session: Git state, newly added `TODO`/`FIXME` lines, active project listening ports (via `pwp`), and automatic Rule 8 Tier A vs Tier B (`Delete-Request`) untracked file triage.

## Commands

```powershell
# Print a Rule 8 HANDOFF.md trail skeleton + Delete-Request candidates
cargo run --quiet --manifest-path .\utils\pheromones\Cargo.toml -- trail .

# Machine-readable JSON (skipping port scan if desired)
cargo run --quiet --manifest-path .\utils\pheromones\Cargo.toml -- trail . --json --no-ports

# Write directly to HANDOFF.md (refuses overwrite unless --force)
cargo run --quiet --manifest-path .\utils\pheromones\Cargo.toml -- trail . --write .\HANDOFF.md
```

## Verification

```powershell
cargo clippy --manifest-path .\utils\pheromones\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\pheromones\Cargo.toml
```
