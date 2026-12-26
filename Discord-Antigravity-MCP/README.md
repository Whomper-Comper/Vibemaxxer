# Discord-Antigravity-MCP

> [!WARNING]
> **Deprecated for now (December 2026).** The code stays here and still works, but it gets no new work and is not part of the default checks. For a Discord ping when an agent finishes, no bot is needed: see [Discord pings](../README.md#discord-pings).

Connect Discord, GitHub, and Antigravity with per-user profiles, immutable project/chat allowlists, delegated guest permissions & quotas, GitHub commit history alerts, automatic long-work Discord pings, and an embedded Antigravity-style dark Web UI / Discord Activity.

## Two-Folder Layout

- [`discord-bot/`](./discord-bot/) — Rust server (`serenity` + `axum` + `rusqlite` + `rust-embed`) managing:
  - `@Bot` ping-based prompting & quick project/chat switching
  - `/` slash commands reserved for setup, browsing projects/chats, guest grants, GitHub, and Activity
  - Individual user profiles & delegated guest quotas/permissions
  - GitHub commit history poller (ETag conditional polling, SHA deduplication)
  - Local HTTP MCP bridge (`127.0.0.1:7842`) + `gem_harness`-style Web UI & Discord Embedded Activity (`127.0.0.1:3141`)
- [`mcp/`](./mcp/) — Installable ANT TypeScript stdio MCP server (`ant install.mjs`) for per-user profiles and Discord-launched Antigravity sessions.

## Discord Developer Portal Setup

1. Create an application at the [Discord Developer Portal](https://discord.com/developers/applications) and add a **Bot** user.
2. Under **Bot → Privileged Gateway Intents**, enable **Message Content Intent** (required for `@Bot <prompt>` ping prompting).
3. Under **OAuth2 → URL Generator**, select scopes `bot` + `applications.commands` and permissions `Send Messages`, `Create Public Threads`, `Send Messages in Threads`, `Embed Links`, `Read Message History`, then invite the bot to your server.
4. Copy the bot token into `discord-bot/.env` (`DISCORD_TOKEN=...`).
5. *(Optional — Discord Embedded Activity)*: Enable Activities in the Discord Developer Portal, expose `ui_bind` (`127.0.0.1:3141`) over HTTPS (e.g., Cloudflare Tunnel), set `DISCORD_CLIENT_ID` / `DISCORD_CLIENT_SECRET` in `.env`, and set `discord_activity_enabled = true` + `activity_origin = "https://..."` in `access-policy.toml`.

## Quick Start

1. **Configure policy & secrets** (Antigravity cannot edit `access-policy.toml` or `.env` — enforced by `safety-guard.mjs` hook):
   ```powershell
   cd discord-bot
   Copy-Item .env.example .env
   Copy-Item access-policy.example.toml access-policy.toml
   ```
   Edit `.env` (`DISCORD_TOKEN`, optional `DISCORD_CLIENT_ID`/`DISCORD_CLIENT_SECRET`, optional GitHub PATs) and `access-policy.toml` (your Discord ID, allowed projects, `context_file` paths, allowed chats, GitHub username/channel, thresholds).

2. **Start the Rust bot + Web UI** (choose any option):
   - **Easy Launcher**: Double-click [Start-Discord-Bot.cmd](./Start-Discord-Bot.cmd) (runs the compiled release binary if present, or `cargo run --release`, and bootstraps missing config templates automatically).
   - **Desktop Shortcut**: Double-click [Create-Desktop-Shortcut.cmd](./Create-Desktop-Shortcut.cmd) once to place a `Discord-Antigravity Bot.lnk` shortcut on your Windows Desktop.
   - **Manual CLI**: `cd discord-bot` then `cargo run --release`.
   Open the tokenized Firefox URL printed on startup (`http://127.0.0.1:3141/?token=...`) to view the Antigravity-style Activity/Web UI.

3. **Install the MCP server for your Antigravity profile**:
   First create or inspect your profile token in Discord (`/profile show` or `/profile rotate-token`), or check the bootstrap token printed on first launch, then run:
   ```powershell
   cd ..\mcp
   ant .\install.mjs --profile default --token <YOUR_PROFILE_MCP_TOKEN>
   ```
   Use `--export-only` to generate a ready-to-paste `mcp_config.json` snippet for a delegated guest user.

## Discord Usage Model

- **Slash commands (`/`)** — setup & browsing:
  - `/projects` — Interactive project select menu + **[Start New Chat]**, **[Browse Chats]**, and **[Bind to Channel]** buttons
  - `/chats [project]` — Browse allowed chats and continue one via button click
  - `/profile` — View/update channels, long-work threshold, or rotate MCP token (ephemeral)
  - `/grant` / `/revoke` / `/usage` — Delegate profile/MCP access to another Discord user with tool/project allowlists and hourly/daily/total quotas
  - `/github` — Check GitHub commit watcher status or trigger an immediate poll
  - `/activity` / `/status` — Show Web UI / Discord Activity link and active channel binding
- **`@Bot` pings** — direct prompting & quick access:
  - `@Bot <prompt>` — Prompt the currently bound project/chat (or pick a project if unbound)
  - `@Bot` or `@Bot projects` — Interactive project selector inline
  - `@Bot chats [project]` — Interactive chat selector inline
  - `@Bot switch <project>` | `@Bot stop` | `@Bot status`

## Security & Token Hygiene

- `access-policy.toml` and `discord-bot/.env` are protected by `Agent-Instructions/hooks/safety-guard.mjs` (`PreToolUse` hard `"deny"` on `write_file`, `edit_file`, and `run_command`).
- Regular local Antigravity chats do **not** burn tokens calling `discord-antigravity` MCP. Only sessions launched/continued from Discord (marked with `[Discord Session Context]`) read the project's `context_file` and call back into the MCP.
- Local HTTP bridge binds to `127.0.0.1` only; Web UI enforces launch-token auth (`HttpOnly; SameSite=Strict`) + `Host`/`Origin` validation.
