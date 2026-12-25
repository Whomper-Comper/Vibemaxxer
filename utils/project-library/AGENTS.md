# Antigravity Library Launcher — Agent Guidance

- **Crate location**: `utils/antigravity-launcher/` (depends optionally on `../local-bot-control-panel` via default feature `bot-panel`).
- **Dual packaging**:
  - Default build (`cargo build --release`) produces the unified `antigravity-library` GUI with `LIBRARY | BOT PANEL` switching (`--view library|bots`, `--bot-config <PATH>`) plus `antigravity-sync`.
  - Standalone decoupled build (`--no-default-features`) compiles `antigravity-library` without the bot control panel.
- **Root discovery**: Uses `--root`, `ANTIGRAVITY_ROOT`, nearest `library.json` ancestor, or dynamic `%USERPROFILE%\Downloads\Antigravity` (never hardcode personal usernames in code or docs).
- **Verification**:
  - `cargo clippy --all-targets`, `cargo test` (9 tests: manifest validation, multi-runtime scanner, git worktree branch lookup, Job Object runner, `split_args`, and `antigravity-sync` CLI end-to-end), and `cargo check --no-default-features` (all allowed under Rule 3).
  - `cargo build --release` only when EXE builds are explicitly requested (Rule 3).
  - `antigravity-sync.exe validate` after any manual edit to `library.json`.
- **UI styling**: Maintain the Rule 15 sleek, flat, square pure-black `egui` theme in `src/theme.rs` (zero shadows/glow).
- **Security & scope**: Never register `Vibecode-QOL` inside `library.json` and never store `.env` secrets or tokens in `library.json`.
