---
title: Pharos
subtitle: Checks your setup and changes nothing.
category: Commands
icon: search
---

- ⚡ `pharos env .` compares `.env` with `.env.example`: missing, extra, empty and repeated keys. It never prints a value.
- ⚡ `pharos doctor .` checks toolchains, your Git address, the paths of MCP servers and Python environments
- ⚡ `pharos sync-status` compares the installed agent files with the repository
- ⚡ `pharos tokens .` shows what each agent loads into every chat, largest first

`--agent antigravity` or `--agent claude` looks at one agent only; without it, Pharos checks every agent it finds. `env` and `sync-status` end with `1` if something is wrong, so scripts can use them.
