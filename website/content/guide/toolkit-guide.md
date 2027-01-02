---
title: Changing Vibemaxxer
subtitle: The rules for working on the repository itself.
category: Guide
icon: wrench
---

The complete guide, with extension steps and known pitfalls, is [docs/TOOLKIT-GUIDE.md](https://github.com/Whomper-Comper/Vibemaxxer/blob/main/docs/TOOLKIT-GUIDE.md) on GitHub. This is the short version.

## What Must Stay True

1. **No personal data or secrets in Git.** No user names, e-mail addresses, Discord IDs, tokens or `.env` files. Use `%USERPROFILE%`, `~` or placeholders such as `YOUR_USER` and `testuser`.
2. **Instructions stay small**, because every chat loads them: the rules below 10 KB, the project's `AGENTS.md` below 4 KB, each skill description below 260 bytes.
3. **No release EXE unless the user asks for one**, and release EXEs survive every cleanup.
4. **Flat black look** in window apps and web pages: `#070708`, `#111114` and `#15151a`, thin borders, corners of at most 4 pixels, no glow and no shadows.
5. **Safe on Windows.** Never follow junctions when walking or deleting folders, start programs without a console window, and end whole process trees.
6. **Short output for agents.** Plain text by default, `--json` for scripts, never a secret.

## Where New Things Go

| What | Where |
| --- | --- |
| Tests, hygiene, logs | Tesla |
| Repositories, Git, handoffs | Radiant |
| Checks that change nothing | Pharos |
| Disk, ports, programs, waiting | Magnetar |
| Projects folder | Dyson |
| Servers and databases | Chompzilla |
| Code that two tools need | `utils/toolkit-core/` |

## Check Your Work

```powershell [powershell]
tesla run . --changed
tesla run . --mode full --strict
pharos sync-status
```
