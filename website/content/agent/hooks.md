---
title: Zero-Token Lifecycle Hooks
subtitle: Hard safety enforcement and long-work Discord pings without burning prompt tokens.
category: Agent Instructions
icon: lock
---

Located in `Agent-Instructions/hooks/` and invoked via `%USERPROFILE%\.ant\bin\ant.exe`. Always emit strictly one JSON object to `stdout` and fail open on malformed stdin or offline bridges.

## `safety-guard.mjs` (`PreToolUse`)

- **Hard `"deny"`**: Blocks agent edits to `access-policy.toml` or `discord-bot/.env` via `write_file`, `edit_file`, or `run_command`.
- **`"force_ask"`**: Forces explicit confirmation on `git push`, `finish-push push`, `install-tools --build`, destructive Git operations, and Rule 3 EXE builders.

## `long-work-ping.mjs` (`PreInvocation` + `Stop`)

- Records turn start time on `PreInvocation`.
- On `Stop`, pings the local Discord bridge (`/api/v1/notify`) when elapsed time exceeds the configured threshold (default `120s`), failing silently if the bridge is offline.
