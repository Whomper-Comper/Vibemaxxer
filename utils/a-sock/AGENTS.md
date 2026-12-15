# A SOCK — Agent Guidance

- **Crate**: `utils/a-sock/` (binary: `a-sock`, Rust edition `2024`).
- **Purpose**: High-speed parallel replacement for slow PowerShell cleanup loops (`a-sock audit --json` / `a-sock clean ...`), pairing with `disk-cleanup` and `actions/clean-computer-and-antigravity.md`.
- **Hard invariants**: Never delete `target/release/*.exe`/`*.dll`, tracked Git files, NTFS junctions (`ReparsePoint`), active chat folders, `.md`/`.jsonl` files, or `~/.gemini/config/`.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
