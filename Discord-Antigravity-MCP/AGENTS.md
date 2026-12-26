# Discord-Antigravity-MCP Project Instructions

**Deprecated for now: do not work on this project or start the bot unless the user asks for it by name.** The default checks skip it; run the commands below by hand if you do change something.

## Hard Immutability Boundary

- **NEVER edit, overwrite, or delete `discord-bot/access-policy.toml` or `discord-bot/.env`.** They are user-managed policy and secret files (mechanically blocked by `safety-guard.mjs`). Only edit `discord-bot/access-policy.example.toml` or `discord-bot/.env.example`.

## Stack & Verified Commands

- **Easy Bot Startup**: `.\Start-Discord-Bot.cmd` (or `.\Create-Desktop-Shortcut.cmd` to generate a Desktop `.lnk` shortcut).
- **`discord-bot/` (Rust `rustc 1.99.1`, `x86_64-pc-windows-msvc`)**:
  - Type-check & lint: `cargo clippy --all-targets` (inside `discord-bot/`)
  - Unit & integration tests: `cargo test` (allowed for verification under Rule 3)
  - Build: `cargo build` (dev) / `cargo run --release` (when launching the bot)
- **`mcp/` (ANT TypeScript, `ant 17.0+`)**:
  - Run MCP server: `ant src/server.ts`
  - Test MCP server & installer: `ant test/mcp_test.mjs`
  - Install into Antigravity: `ant install.mjs --profile <id> --token <token>`
  - Note ANT gap: `node:test` is unavailable (`node:sqlite` only since 18.x); write test scripts using `node:assert/strict`.
- **Web UI (`discord-bot/web/`)**:
  - Embedded into the Rust binary at compile time via `rust-embed` (`#[folder = "web/"]`).
  - Matches `gem_harness` pure-black Antigravity theme (`#070708` canvas, `#111114` chrome, `#15151a` composer, `#2f71e3` blue accent).
  - Test UI locally in **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`).

## Architecture Notes

- `discord-bot` runs two local Axum listeners:
  - **MCP & Hook Bridge** (`global.bridge_bind`, default `127.0.0.1:7842`) authenticated with per-profile/guest SHA-256 hashed Bearer tokens.
  - **Activity & Web UI** (`global.ui_bind`, default `127.0.0.1:3141`) authenticated with per-launch session token cookie (local mode) or Discord Activity OAuth exchange (`/api/discord/token`).
- Project/chat allowlists are loaded read-only from `access-policy.toml`. Guests can never exceed `access-policy.toml` ceilings or modify policy files.
