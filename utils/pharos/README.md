# Pharos

Read-only checks of your setup: `.env` keys, installed agent files, tools, and what each agent loads into every conversation.

```powershell
# Which keys differ between .env and .env.example? Values are never shown or stored.
pharos env .

# Do the installed files match this repository? (default: every agent found)
pharos sync-status
pharos sync-status --agent claude

# Tools, Git e-mail address, MCP server paths and .venv folders
pharos doctor .
pharos doctor . --scan-library

# What each agent loads into every conversation, and its cost
pharos tokens .
```

People and agents read the plain text; `--json` is for scripts. `env`, `sync-status` and `doctor` exit with 1 when they find a problem.

`sync-status` compares four places, as far as they exist. `vibemaxxer sync` repairs what differs.

| Name | Folder |
| :--- | :--- |
| `shared` | `~/.vibemaxxer`, used by every agent |
| `antigravity` | `~/.gemini` |
| `antigravity-t3` | Antigravity's profiles inside T3 Code, `~/.t3/userdata/providers/antigravity` |
| `claude` | `~/.claude` |
