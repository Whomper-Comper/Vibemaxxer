---
title: Zero-Token Lifecycle Hooks
subtitle: A safety guard and Discord pings when long tasks end, without using prompt tokens.
category: Agent Instructions
icon: lock
---

Located in `Agent-Instructions/hooks/`, installed to `%USERPROFILE%\.vibemaxxer\hooks\` for every agent, and invoked via `%USERPROFILE%\.ant\bin\ant.exe`. Always emit strictly one JSON object to `stdout` and fail open on malformed stdin or offline bridges.

## `safety-guard.mjs` (`PreToolUse`)

- **Hard `"deny"`**: Blocks agent edits to `access-policy.toml` or `discord-bot/.env` via `write_file`, `edit_file`, or `run_command`.
- **`"force_ask"`**: Forces explicit confirmation on `git push`, `finish-push push`, `install-tools --build`, destructive Git operations, and Rule 3 EXE builders.

## `long-work-ping.mjs` (`PreInvocation` + `Stop`)

Sends you a Discord message when an agent finishes a task that took longer than two minutes, for example "Claude Code finished in **my-app** after 12 min". No bot is needed.

1. Create a webhook in Discord: **Server Settings → Integrations → Webhooks**.
2. Copy your user ID: turn on **Developer Mode**, then right-click your name.
3. Add both to `.env` in the Vibemaxxer folder:

```ini
VIBEMAXXER_DISCORD_WEBHOOK_URL=https://discord.com/api/webhooks/...
VIBEMAXXER_DISCORD_USER_ID=...
VIBEMAXXER_PING_AFTER_SECS=120
```

4. Run `vibemaxxer ping` to test it.

::: info Private by design
Prompts, code and paths are never sent. Only this `.env` is read, only `discord.com` webhook addresses are accepted, and only your ID can be mentioned. Without a webhook, nothing is sent.
:::

## Claude Code

`claude-hook-adapter.mjs` calls the same two hooks in one process. A flagged command becomes a permission prompt, an edit to a protected file is blocked, and Claude Code's own permissions still apply to everything else. If the guard cannot load, it asks instead of staying silent.
