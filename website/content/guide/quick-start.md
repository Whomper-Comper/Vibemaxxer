---
title: Quick Start
subtitle: Prerequisites, syncing global customizations, and deploying Vibemaxxer CLIs to User PATH.
category: Guide
icon: rocket
---

## Prerequisites

- **Windows 10/11** (PowerShell 5.1+ / CMD)
- **[ANT JS/TS Runtime](https://antjs.org/)** (`ant` installed at `%USERPROFILE%\.ant\bin\ant.exe` and on `PATH`)
- **Rust Toolchain** (`rustc` + `cargo`, edition `2024`, `x86_64-pc-windows-msvc`)
- **Mozilla Firefox** *(default browser preference for UI previews and launcher links)*

## 1. Sync Rules, Skills, Hooks & Actions to `~/.gemini/`

Never edit `%USERPROFILE%\.gemini\` directly — edit inside `Agent-Instructions/` or `actions/` and sync:

```powershell [powershell]
ant .\Agent-Instructions\scripts\sync.mjs --dry-run
ant .\Agent-Instructions\scripts\sync.mjs
pharos sync-status --json
```

## 2. Check & Deploy Built CLIs

- ⚡ `ant .\scripts\install-tools.mjs status` — inspect installed binaries in `%USERPROFILE%\.vibemaxxer\bin\`
- ⚡ `ant .\scripts\install-tools.mjs install` — deploy already-built release CLIs + `finish-push.cmd` to User `PATH`

::: warning Rule 3 Build Gate
`install-tools.mjs` never compiles release `.exe`s unless `--build` is explicitly passed. During routine dev/verification, run `cargo run --quiet --manifest-path utils\<tool>\Cargo.toml -- ...` or `tesla run . --changed --json`.
:::

## 3. Run Universal Repo Verification

```powershell [powershell]
tesla run . --changed --json
tesla hygiene . --json
pharos tokens .
radiant map . --budget 120
```
