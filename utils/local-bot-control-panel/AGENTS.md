# Local Bot Control Panel — Agent Guidance

- **Crate location**: `utils/local-bot-control-panel/` (standalone binary `local-bot-panel` + embeddable library `local_bot_control_panel`).
- **Dual-mode architecture**:
  - `src/config.rs`: Schema v3 (`LocalWindows` + `RemoteOracle`), automatic v1/v2 migration from `OracleDiscordBotControlPanel`, `library.json` Discord bot import, quoted Windows path normalization.
  - `src/local_ops.rs`: Windows Job Object bot supervisor (`LocalBotManager`), runtime auto-detect (prioritizing `ant` when `ant.lock` exists), streamed local Git/install/build/slash-command/backup/env-keys actions.
  - `src/remote_ops.rs`: Windows OpenSSH (`ssh`, `scp`, `tar`, `icacls`) orchestration for Oracle Cloud Linux VMs (ARM64 + x64), managed `ecosystem.config.cjs`, status polling, and safe 3-mode removal.
  - `src/explorer.rs`: Unified local (`std::fs`) and remote (SSH/SCP base64) file explorer + inline editor.
  - `src/ui.rs`: Rule 15 sleek, flat, square pure-black `egui` UI (`BotPanelState::show_embedded` + `StandaloneBotPanelApp`).
- **Verification**:
  - `cargo check --all-targets` for fast non-EXE checking.
  - `cargo test` when test builds are authorized (12 unit tests covering config, local runner, remote scripts, and explorer).
- **Privacy & secrets**: Never commit `bot-panel-config.json`, `config.json`, `.env`, SSH keys, personal usernames, or tokens. Keep `config.example.json` sanitized.
