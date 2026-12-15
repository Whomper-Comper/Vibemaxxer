# PARM — Planned for Agents Repo Mapper

Token-efficient pure-Rust repository mapper, public symbol outliner, and Git diff summarizer designed for AI agents starting a new chat (Rule 1) or creating a handoff (Rule 8).

## Commands

```powershell
# Compact Markdown repo overview (default 120-line budget)
cargo run --quiet --manifest-path .\utils\parm\Cargo.toml -- map . --budget 120

# Machine-readable JSON output
cargo run --quiet --manifest-path .\utils\parm\Cargo.toml -- map . --json

# Compact summary of staged, unstaged, untracked, and unpushed Git changes
cargo run --quiet --manifest-path .\utils\parm\Cargo.toml -- diff .
```

## What It Extracts

- `.gitignore`-respecting directory tree (falls back to a junction-safe directory walk outside Git repos), collapsing dense leaf folders to stay within `--budget`.
- Detected stacks (`rust`, `ant`, `js/ts`, `python`, `agent-instructions`), key docs (`README.md`, `AGENTS.md`, `HANDOFF.md`, `docs/TOOLKIT-GUIDE.md`), and entrypoints.
- Line-numbered public symbol landmarks for Rust (`pub fn`/`struct`/`enum`/`trait`/`type`/`const`), JS/TS (`export ...`), and Python (top-level `def`/`class`).
- Current Git branch, remote, dirty file count, and last 5 commits.

## Verification

```powershell
cargo clippy --manifest-path .\utils\parm\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\parm\Cargo.toml
```
