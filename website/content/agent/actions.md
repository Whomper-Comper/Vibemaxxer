---
title: 4 Plan-First Action Playbooks
subtitle: Copy-paste starter prompts synced to %USERPROFILE%\.gemini\config\actions\.
category: Agent Instructions
icon: play
---

Every playbook runs **plan-first (`/plan`)** — inspecting read-only and presenting tiered approval before moving, modifying, or deleting files.

| Action Playbook | What It Does | Trigger |
| --- | --- | --- |
| `unify-antigravity-library.md` | Discovers scattered projects, groups into `%USERPROFILE%\Downloads\Antigravity\<group>\`, repairs `.venv`/MCP/paths & syncs `library.json` | *"unify my projects"* |
| `organize-project.md` | Minimal-churn repo reorganization (`git mv`, docs/`.gitignore`, 3-tier `Delete-Request`) | *"organize this project"* |
| `clean-computer-and-antigravity.md` | Tiered Windows/dev caches, surgical Rust `target/` (preserves release `.exe`s) & `~/.gemini` cleanup | *"free disk space"* |
| `duplicate-and-tidiness-audit.md` | Strictly read-only BLAKE3 duplicate, empty folder/file & `.bak` audit via `czkawka-lite-cli` | *"find duplicate files"* |

Direct invocation example:

```text
/plan Follow %USERPROFILE%\.gemini\config\actions\clean-computer-and-antigravity.md
```
