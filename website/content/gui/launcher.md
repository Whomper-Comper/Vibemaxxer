---
title: Project Library
subtitle: Unified pure-black egui project launcher GUI (LIBRARY | BOT PANEL) & project-sync CLI.
category: GUIs
icon: folder-tree
---

Crate: `utils/project-library/` (Rust 2024 + `egui`/`eframe`).

- **Unified GUI (`project-library`)**: Pure-black `#070708` launcher managing all projects in `%USERPROFILE%\Downloads\Projects\library.json` with hot-reload (~1s), Firefox browser default, and optional embedded `BOT PANEL` tab (behind Cargo feature `bot-panel`, decoupled cleanly via `cargo check --no-default-features`).
- **Manifest CLI (`project-sync`)**:
  - ⚡ `project-sync sync [--prune|--dry-run]`
  - ⚡ `project-sync validate`
  - ⚡ `project-sync list [--group <id>] [--json|--pretty]`
  - ⚡ `project-sync relocate --to <dir> [--dry-run]` — moves the whole folder and leaves a link at the old path
  - ⚡ `project-sync set-profile --id <id> --name <name> --cmd <cmd> ...`

The older names `antigravity-library` and `antigravity-sync` keep working after installation.
