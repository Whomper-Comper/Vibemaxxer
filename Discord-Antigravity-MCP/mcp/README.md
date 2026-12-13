# Discord-Antigravity MCP (`mcp/`)

Lightweight ANT TypeScript stdio MCP server + per-user installer. Zero external npm dependencies and zero build step.

## Install for Your Profile

1. Start `discord-bot/` (or grab your token from `/profile rotate-token` in Discord).
2. Run the installer with ANT:

```powershell
ant .\install.mjs --profile default --token <YOUR_TOKEN>
```

### Multi-User / Guest Profile Options

- **Add a secondary profile entry** (without overwriting your default):
  ```powershell
  ant .\install.mjs --profile guest-alex --token <GUEST_TOKEN> --server-name discord-antigravity-alex
  ```
- **Export a snippet for another machine / user** (does not touch your `mcp_config.json`):
  ```powershell
  ant .\install.mjs --profile alex --token <GUEST_TOKEN> --export-only
  ```
- **Uninstall**:
  ```powershell
  ant .\install.mjs --uninstall
  ```

## Exposed MCP Tools

- `get_mcp_context` — Profile summary, actor role/quotas, allowed projects, pending Discord tasks, recent commits
- `list_pending_tasks` — Queued/running tasks from Discord or Web UI
- `claim_task` — Claim a pending task and attach your `conversation_id`
- `complete_task` — Mark task `completed`/`failed` and send summary reply back to Discord
- `discord_notify_user` — Ping profile owner on Discord (and prevent duplicate `Stop` hook pings)
- `get_github_history` — Recent tracked GitHub commits for the active profile
- `get_usage_status` — Guest grant quotas and hourly/daily usage counts
