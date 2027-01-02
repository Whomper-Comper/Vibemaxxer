---
title: How It Fits Together
subtitle: What is in the repository, and how the parts work with each other.
category: Guide
icon: layers
---

## What Is in the Repository

| Folder | Contents |
| --- | --- |
| `Agent-Instructions/` | Rules, skills, hooks and scripts that every agent shares |
| `actions/` | Playbooks for bigger jobs |
| `claude/` | The few things only Claude Code needs |
| `scripts/` | The installer for the commands |
| `utils/tesla/`, `radiant/`, `pharos/`, `magnetar/` | One Rust command each |
| `utils/project-library/` | The Project Library app and the `dyson` command |
| `utils/czkawka-lite/` | Duplicate finder: window app and command |
| `utils/local-bot-control-panel/` | Window app for Discord bots |
| `utils/toolkit-core/`, `utils/gui-theme/` | Code and looks that the tools share |
| `website/` | These pages |
| `Discord-Antigravity-MCP/` | Discord bot, [deprecated](/discord-mcp/) |

## How the Parts Work Together

- **One source, every agent.** `vibemaxxer sync` installs hooks, scripts and playbooks once in `%USERPROFILE%\.vibemaxxer\`, and rules and skills for each agent it finds. `pharos sync-status` compares the installed files with the repository.
- **One projects folder.** Every tool finds it in the same way, and `library.json` inside it lists your projects for all of them.
- **The guard sits in front.** Agents run their commands through the [safety guard](/agent/hooks), in Antigravity, in Claude Code, and in T3 Code.
- **Tools use each other.** `finish-push` runs Tesla before a push, Radiant asks Magnetar for open ports, and Project Library contains the Bot Control Panel.
- **Shared code compiles once.** `utils/` is one Cargo workspace, and `tesla run . --changed` tests only the crates that changed and those that depend on them.
