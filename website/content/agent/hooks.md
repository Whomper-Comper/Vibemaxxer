---
title: Safety Guard & Discord Pings
subtitle: Small scripts that run beside the agent and use none of its tokens.
category: For Agents
icon: lock
---

They are installed in `%USERPROFILE%\.vibemaxxer\hooks\` and work the same in Antigravity and Claude Code, also inside T3 Code.

## Safety Guard

The guard looks at each command before it runs.

| It asks you before | It blocks |
| --- | --- |
| Pushing to GitHub, opening or merging a pull request | Edits to `access-policy.toml` |
| Destructive Git commands: `reset --hard`, `clean`, force-push, deleting branches or worktrees | Edits to `discord-bot/.env` |
| Building an EXE or an installer | |
| Deleting logs, worktrees or build files with `finish-push` | |

It also finds a push that is hidden in a script block, in `if (...) { }`, in `bash -c` or behind other commands.

### When You Asked for It Yourself

If your own message says **"push to GitHub"** or **"work is finished"**, pushes in that turn go through without a question. "Open a pull request" does the same for opening one.

- It still asks about force-pushes, merging, deleting branches, logs or worktrees, and EXE builds.
- "Don't push" always wins.
- Text you paste, messages from other agents and scheduled tasks do not count.
- Your message is never stored, only the fact that you approved a push, and only until the turn ends.

## Discord Pings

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

## In Claude Code

A flagged command becomes a permission prompt, and an edit to a protected file is blocked. The guard never approves anything, so Claude Code's own permissions still apply. If it cannot load, it asks instead of staying silent.
