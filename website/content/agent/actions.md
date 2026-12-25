---
title: 4 Plan-First Action Playbooks
subtitle: Copy-paste starter prompts shared by every agent in %USERPROFILE%\.vibemaxxer\actions\.
category: Agent Instructions
icon: play
---

Every playbook runs **plan-first (`/plan`)** — inspecting read-only and presenting tiered approval before moving, modifying, or deleting files.

| Action Playbook | What It Does | Trigger |
| --- | --- | --- |
| `unify-project-library.md` | Discovers scattered projects, groups into `%USERPROFILE%\Downloads\Projects\<group>\`, repairs `.venv`/MCP/paths & syncs `library.json` | *"unify my projects"* |
| `organize-project.md` | Minimal-churn repo reorganization (`git mv`, docs/`.gitignore`, 3-tier `Delete-Request`) | *"organize this project"* |
| `clean-computer-and-agents.md` | Tiered Windows/dev caches, surgical Rust `target/` (preserves release `.exe`s) & old agent data | *"free disk space"* |
| `duplicate-and-tidiness-audit.md` | Strictly read-only BLAKE3 duplicate, empty folder/file & `.bak` audit via `czkawka-lite-cli` | *"find duplicate files"* |

In Claude Code, each playbook is also a command, such as `/vm-organize-project`. Direct invocation example:

```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md
```
