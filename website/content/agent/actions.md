---
title: Playbooks
subtitle: Step-by-step plans for bigger jobs. You see the plan before anything is moved or deleted.
category: For Agents
icon: play
---

| Playbook | What it does | Just say |
| --- | --- | --- |
| `clean-computer-and-agents.md` | Frees disk space from builds, caches and old agent data. Keeps release EXEs and your chats. | *"free disk space"* |
| `duplicate-and-tidiness-audit.md` | Finds duplicate files, empty folders and old backups. Deletes nothing. | *"find duplicate files"* |
| `organize-project.md` | Gives one messy project a clear layout and keeps Git history and imports working. | *"organize this project"* |
| `unify-project-library.md` | Gathers scattered projects in one folder, repairs their paths and lists them in `library.json`. | *"unify my projects"* |

They are installed in `%USERPROFILE%\.vibemaxxer\actions\`. You can also start one directly:

- In Claude Code, each is a command, such as `/vm-organize-project`.
- In Antigravity, write `/plan Follow %USERPROFILE%\.vibemaxxer\actions\organize-project.md`.
