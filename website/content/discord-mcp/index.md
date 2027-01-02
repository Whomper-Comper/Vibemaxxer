---
title: Discord-Antigravity-MCP
subtitle: Deprecated Discord bot and MCP server. Kept working, no new work planned.
category: Deprecated
icon: discord
---

::: warning Deprecated for now
The code stays available and still works, but it gets no new work and is skipped by the default checks. To be told when an agent finishes, use [Discord pings](/agent/hooks); they need no bot.
:::

Folder: `Discord-Antigravity-MCP/`

## Layout

- **`discord-bot/`** — Rust server with `@Bot` prompting, slash commands (`/projects`, `/chats`, `/profile`, `/grant`, `/revoke`, `/usage`, `/github`, `/activity`, `/status`), GitHub commit feed, local HTTP MCP bridge (`127.0.0.1:7842`) and embedded Web UI / Activity (`127.0.0.1:3141`).
- **`mcp/`** — Installable ANT TypeScript stdio MCP server (`ant .\install.mjs --profile default --token <TOKEN>`).

## Safety

- Live `access-policy.toml` and `discord-bot/.env` are ignored by Git and blocked from agent edits by the [safety guard](/agent/hooks).
- Local bridges bind only to `127.0.0.1`; MCP tokens are stored as SHA-256 hashes in SQLite.
