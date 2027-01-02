---
title: Installer
subtitle: Puts the compiled commands on your PATH.
category: Guide
icon: package
---

`scripts/install-tools.mjs` copies the compiled commands to `%USERPROFILE%\.vibemaxxer\bin\` and adds that folder to your `PATH`. It also writes launchers for the commands that are scripts: `vibemaxxer`, `finish-push` and `chompzilla`.

## Commands

- ⚡ `ant .\scripts\install-tools.mjs status` shows what is compiled and installed
- ⚡ `ant .\scripts\install-tools.mjs install` installs what is already compiled
- ⚡ `ant .\scripts\install-tools.mjs install --build` compiles first; agents may do that only if you ask
- ⚡ `ant .\scripts\install-tools.mjs uninstall` removes everything it installed

Add `--include-gui` for the window apps and `--dry-run` for a preview.

## Good to Know

- The commands work in PowerShell, CMD and Git Bash.
- Old names keep working: `project-sync` and `antigravity-sync` start `dyson`, `antigravity-library` starts Project Library.
- An old program is removed only after its replacement is installed.
