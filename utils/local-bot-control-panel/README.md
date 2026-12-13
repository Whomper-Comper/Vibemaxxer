# Local Bot Control Panel (`utils/local-bot-control-panel`)

Pure-Rust native Windows Discord bot dashboard (`egui`/`eframe 0.38`) supporting **both** local Windows bots and remote Oracle Cloud Linux VM bots (SSH/SCP/PM2) in one sleek, flat, pure-black zero-glow UI.

It can be run **standalone** (`local-bot-panel.exe`) or embedded directly inside **Antigravity Library** (`utils/antigravity-launcher`) as a unified `LIBRARY | BOT PANEL` workspace.

## Features

- **Dual-Mode Fleet Management**
  - **Local Windows Bots (`local_windows`)**: Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) process-tree lifecycle (`Start`, `Stop`, `Restart`, `Stop Others & Start`), live PID/RAM/uptime metrics, runtime auto-detection (`ant`, `pnpm`, `npm`, `python`, `cargo`, PowerShell scripts), Git clone/pull/status/reset, dependency install + build + slash-command sync, `.env` redacted key view, local SQLite/DB backup, and streamed live stdout/stderr console.
  - **Remote Oracle Cloud VM Bots (`remote_oracle`)**: Full SSH/SCP/PM2 orchestration using Windows built-in OpenSSH (`ssh`, `scp`, `tar`, `icacls`), ARM64 & x64 architecture verification (`panel_check_arch` / `panel_check_node`), 2 GiB low-memory swap prep, managed `~/.bot-panel/<id>/ecosystem.config.cjs`, periodic 30s status polling (`pm2 jlist`), remote PM2 log fetching/following/flushing, and safe 3-mode removal with symlink/home-dir/overlap guards.
- **Dual-Mode File Explorer**: Browse local Windows folders (`std::fs`) or remote Linux VM folders (SSH/SCP base64), search/filter, show/hide dotfiles, inspect/edit UTF-8 files inline (up to 512 KB read / 2 MB write), create folders/files, rename, delete, upload, and download.
- **One-Click Local ↔ Oracle SSH Switching**:
  - Filter the sidebar fleet by **`ALL | LOCAL | ORACLE SSH`**, or click **`⇄ SWITCH TO ORACLE SSH`** / **`⇄ SWITCH TO LOCAL`** in the header/sidebar to flip any bot between Windows local execution and Oracle VM SSH/PM2 management.
- **One-Click Imports & Migration**:
  - Automatically migrates legacy `OracleDiscordBotControlPanel` v1/v2 `config.json` to v3 (creating a one-time `.pre-v3.bak` backup).
  - One-click **Import from `library.json`** discovers Discord bots from `%USERPROFILE%\Downloads\Antigravity\library.json` (skipping browser extensions and archived items).
  - One-click **Import from Oracle `config.json`** (or CLI `--import-oracle <PATH> --headless`) merges existing remote Oracle VM profiles and SSH/GitHub settings non-destructively.
- **Embeddable Library Crate**: Exposes `BotPanelState` (`show_embedded`, `poll`, `select_or_import_library_bot`, `running_local_count`, `stop_all_local`) so `antigravity-launcher` integrates it natively while keeping both apps independently runnable.

## Configuration Resolution Order

`bot-panel-config.json` (gitignored, local secrets only) is resolved in this order:
1. `--config <PATH>` CLI flag
2. `BOT_PANEL_CONFIG` environment variable
3. `<AntigravityRoot>\bot-panel-config.json` (when running inside or near an Antigravity Library root containing `library.json`)
4. `bot-panel-config.json` beside the executable

See [`config.example.json`](./config.example.json) for the sanitized v3 schema.

## Build & Commands

```powershell
# Type-check without emitting binaries
cargo check --all-targets

# Run unit tests (config migration, library import, local runner/Job Objects, remote scripts, explorer)
cargo test

# Build standalone release binary
cargo build --release

# Launch standalone GUI
.\target\release\local-bot-panel.exe
.\target\release\local-bot-panel.exe --config "%USERPROFILE%\Downloads\Antigravity\bot-panel-config.json"
```

## Security & Privacy

- `bot-panel-config.json`, `config.json`, `.env`, `*.key`, and `*.pem` are excluded by `.gitignore`.
- GitHub tokens configured for private HTTPS cloning are masked (`***`) in console output.
- Remote `.env` uploads and new remote `.env` creations enforce `chmod 600`.
