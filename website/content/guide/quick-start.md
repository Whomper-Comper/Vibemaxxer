---
title: Quick Start
subtitle: What you need, and the four commands that set everything up.
category: Guide
icon: rocket
---

## What You Need

- **Windows 10 or 11**
- **[ANT](https://antjs.org/)**, which runs the scripts: installed at `%USERPROFILE%\.ant\bin\ant.exe` and on `PATH`
- **[Rust](https://rustup.rs/)**, a current toolchain for `x86_64-pc-windows-msvc`
- **[Firefox](https://www.mozilla.org/firefox/)**, where links and previews open by default

## Install

In the folder of the repository:

```powershell [powershell]
ant .\Agent-Instructions\scripts\sync.mjs --dry-run
ant .\Agent-Instructions\scripts\sync.mjs
ant .\scripts\install-tools.mjs install --build
vibemaxxer status
```

1. The first command shows what would be installed, the second installs it: rules, skills, hooks and playbooks for Antigravity and Claude Code, whichever it finds.
2. The third compiles the commands and puts them on your `PATH`. Add `--include-gui` for the window apps.
3. Open a new terminal for the last one. It checks that everything is in place.

Start a new session in each agent afterwards.

::: info What changes on your computer
Shared files go to `%USERPROFILE%\.vibemaxxer\`, rules and skills to `%USERPROFILE%\.gemini\` and `%USERPROFILE%\.claude\`. Files that differ are backed up first, and your own text, hooks and settings stay. Claude Code's credit lines in commits and pull requests are turned off, unless you set them yourself.
:::

## Update

After each `git pull`, run `vibemaxxer sync` from any folder, and `ant .\scripts\install-tools.mjs install --build` if the tools changed.

## First Steps

```powershell [powershell]
radiant map .            # what is in this repository?
tesla run . --changed    # do the tests still pass?
pharos tokens .          # what does every chat load?
dyson setup              # prepare this project for every agent
```

All commands: [which one for what](/cli/).
