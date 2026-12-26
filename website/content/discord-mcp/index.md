---
title: Discord-Antigravity-MCP
subtitle: Deprecated — remote Discord bot, GitHub feed, Web UI / Activity & ANT TypeScript stdio MCP server.
category: Discord & MCP
icon: discord
---

::: warning Deprecated for now
The code stays available and still works, but it gets no new work. To be told when an agent finishes, use [Discord pings](/agent/hooks); they need no bot.
:::

Directory: `Discord-Antigravity-MCP/`

## Two-Folder Layout

- **`discord-bot/`** — Rust server (`serenity` + `axum` + `rusqlite` + `rust-embed`): `@Bot` ping prompting, slash commands (`/projects`, `/chats`, `/profile`, `/grant`, `/revoke`, `/usage`, `/github`, `/activity`, `/status`), ETag GitHub commit watcher, local HTTP MCP bridge (`127.0.0.1:7842`), and embedded Activity/Web UI (`127.0.0.1:3141`).
- **`mcp/`** — Installable ANT TypeScript stdio MCP server (`ant .\install.mjs --profile default --token <TOKEN>`).

## Security & Token Hygiene

- Live `access-policy.toml` and `discord-bot/.env` are gitignored and hard-denied from agent edits by `safety-guard.mjs`.
- Regular local Antigravity chats never waste tokens calling `discord-antigravity` MCP — only `[Discord Session Context]` sessions do.
- Local bridges bind strictly to `127.0.0.1`; MCP tokens are stored as SHA-256 hashes in SQLite.
