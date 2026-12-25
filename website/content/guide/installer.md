---
title: CLI Installer
subtitle: scripts/install-tools.mjs deploys built CLIs and command shims into User PATH.
category: Guide
icon: package
---

Deploys compiled release binaries (`tesla`, `radiant`, `pharos`, `magnetar`, `project-sync`, `czkawka-lite-cli`) plus the `vibemaxxer` and `finish-push` commands into `%USERPROFILE%\.vibemaxxer\bin\`, updates Windows User `PATH`, and cleans retired legacy `.exe`s. The older names `antigravity-sync` and `antigravity-library` keep working through small shims.

## Commands

- ⚡ `ant .\scripts\install-tools.mjs status` — inspect installed vs. source binaries (read-only)
- ⚡ `ant .\scripts\install-tools.mjs install` — copy already-built release binaries + update User `PATH`
- ⚡ `ant .\scripts\install-tools.mjs install --build` — **Rule 3 gated** (confirmed by `safety-guard.mjs`)
- ⚡ `ant .\scripts\install-tools.mjs uninstall` — remove deployed binaries & shims cleanly
