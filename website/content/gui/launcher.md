---
title: Antigravity Launcher
subtitle: Unified pure-black egui project launcher GUI (LIBRARY | BOT PANEL) & antigravity-sync CLI.
category: GUIs
icon: folder-tree
---

Crate: `utils/antigravity-launcher/` (Rust 2024 + `egui`/`eframe`).

- **Unified GUI (`antigravity-library`)**: Pure-black `#070708` launcher managing all projects in `%USERPROFILE%\Downloads\Antigravity\library.json` with hot-reload (~1s), Firefox browser default, and optional embedded `BOT PANEL` tab (behind Cargo feature `bot-panel`, decoupled cleanly via `cargo check --no-default-features`).
- **Manifest CLI (`antigravity-sync`)**:
  - ⚡ `antigravity-sync sync [--prune|--dry-run]`
  - ⚡ `antigravity-sync validate`
  - ⚡ `antigravity-sync list [--group <id>] [--json|--pretty]`
  - ⚡ `antigravity-sync set-profile --id <id> --name <name> --cmd <cmd> ...`
