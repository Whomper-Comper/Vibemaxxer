# Pharos

100% read-only pure-Rust diagnostics CLI for `.env` key diffing, sync checks for each coding agent, toolchain/MCP/`.venv` health, and prompt token auditing.

## Commands

```powershell
# Secret-safe .env vs .env.example key diff (never prints or stores values)
pharos env . --json

# Compare this repository with what is installed (default: every agent found)
pharos sync-status --json
pharos sync-status --agent claude

# Toolchain, Git noreply email, MCP server paths (Antigravity and Claude Code), and .venv health check
pharos doctor . --json
pharos doctor . --scan-library --json

# What each agent loads into every conversation, and its cost
pharos tokens .
pharos tokens . --json
```
