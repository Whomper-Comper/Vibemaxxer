---
title: Project Library
subtitle: A window app that starts and stops your projects from the shared library.json.
category: Window Apps
icon: folder-tree
---

Crate: `utils/project-library/`. The command-line counterpart is [Dyson](/cli/dyson).

- Lists your projects from `%USERPROFILE%\Downloads\Projects\library.json` by group, refreshing automatically when the file changes.
- Search with `/`, move with `↑` and `↓`, start or stop with `Enter`, sync with `F5`, and filter for running, pinned or archived projects.
- Shows output from running projects, opens project URLs in Firefox, and ends child processes when the window closes.
- Switches between `LIBRARY` and `BOT PANEL` to embed the [Bot Control Panel](/gui/bot-panel) (optional Cargo feature `bot-panel`). Start directly there with `project-library --view bots`.

The older names `antigravity-library`, `project-sync` and `antigravity-sync` keep working after installation.
