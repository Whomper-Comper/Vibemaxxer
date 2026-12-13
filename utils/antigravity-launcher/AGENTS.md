# Antigravity Library Launcher — Agent Guidance

- **Crate location**: `utils/antigravity-launcher/` (depends optionally on `../local-bot-control-panel` via default feature `bot-panel`).
- **Dual packaging**:
  - Default build (`cargo build --release`) produces the unified `antigravity-library` GUI with `LIBRARY | BOT PANEL` switching (`--view library|bots`, `--bot-config <PATH>`) plus `antigravity-sync`.
  - Standalone decoupled build (`--no-default-features`) compiles `antigravity-library` without the bot control panel.
- **Root discovery**: Uses `--root`, `ANTIGRAVITY_ROOT`, nearest `library.json` ancestor, or dynamic `%USERPROFILE%\Downloads\Antigravity` (never hardcode personal usernames in code or docs).
- **Verification**:
  - `cargo check` and `cargo check --no-default-features` for fast type-checking without emitting `.exe` binaries.
  - `cargo test` when executable test builds are explicitly authorized (Rule 3).
  - `antigravity-sync.exe validate` after any manual edit to `library.json`.
- **UI styling**: Maintain the Rule 15 sleek, flat, square pure-black `egui` theme in `src/theme.rs` (zero shadows/glow).
- **Security & scope**: Never register `Vibecode-QOL` inside `library.json` and never store `.env` secrets or tokens in `library.json`.
