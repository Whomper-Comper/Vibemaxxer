# Antigravity Library Launcher — Agent Guidance

- **Crate location**: `utils/antigravity-launcher/` (mirrored to `%USERPROFILE%\Downloads\Antigravity\launcher\` when installed locally).
- **Root discovery**: Uses `--root`, `ANTIGRAVITY_ROOT`, nearest `library.json` ancestor, or dynamic `%USERPROFILE%\Downloads\Antigravity` (never hardcode personal usernames in code or docs).
- **Verification**:
  - `cargo check` for fast type-checking without emitting `.exe` binaries.
  - `cargo test` when executable test builds are explicitly authorized (Rule 3).
  - `antigravity-sync.exe validate` after any manual edit to `library.json`.
- **UI styling**: Maintain the Rule 15 sleek, flat, square pure-black `egui` theme in `src/theme.rs` (zero shadows/glow).
- **Security & scope**: Never register `Vibecode-QOL` inside `library.json` and never store `.env` secrets or tokens in `library.json`.
