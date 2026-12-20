---
title: Local Bot Control Panel
subtitle: Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel.
category: GUIs
icon: server
---

Crate: `utils/local-bot-control-panel/` (Rust 2024 + `egui`). Ships both as standalone `local-bot-panel` binary and as an embeddable library (`local_bot_control_panel`) mounted inside `antigravity-launcher`.

- Manages local Windows bots (Job Object process-tree lifecycle) and remote Oracle Cloud VM bots over non-interactive SSH/PM2.
- Live config (`bot-panel-config.json`) is gitignored and never tracked.
