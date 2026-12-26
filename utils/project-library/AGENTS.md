# Project Library — Agent Guidance

- **Crate location**: `utils/project-library/` (depends optionally on `../local-bot-control-panel` via default feature `bot-panel`).
- **Dual packaging**:
  - Default build (`cargo build --release`) produces the unified `project-library` GUI with `LIBRARY | BOT PANEL` switching (`--view library|bots`, `--bot-config <PATH>`) plus `project-sync`.
  - Standalone decoupled build (`--no-default-features`) compiles `project-library` without the bot control panel.
- **Root discovery**: `--root`, environment, nearest `library.json` ancestor, then `toolkit_core::projects` (never hardcode the folder or personal usernames).
- **`relocate`** (`src/relocate.rs`): keep the order check → rename → link → rewrite → validate, with undo on any failure. It must only ever remove a link, never a real folder. If the rename fails, the error names the programs in the way (`toolkit_core::locks`).
- **Verification**:
  - `cargo clippy --all-targets`, `cargo test` (relocation, manifest validation, multi-runtime scanner, git worktree branch lookup, Job Object runner, `split_args`, and `project-sync` CLI end-to-end), and `cargo check --no-default-features` (all allowed under Rule 3).
  - `cargo build --release` only when EXE builds are explicitly requested (Rule 3).
  - `project-sync.exe validate` after any manual edit to `library.json`.
- **UI styling**: Maintain the Rule 15 sleek, flat, square pure-black `egui` theme from `utils/gui-theme` (accents in `src/theme.rs`; zero shadows/glow).
- **Security & scope**: Never register `Vibecode-QOL` inside `library.json` and never store `.env` secrets or tokens in `library.json`.
