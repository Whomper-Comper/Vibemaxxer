# Pharos

100% read-only pure-Rust diagnostics CLI for `.env` key diffing, BLAKE3 `~/.gemini` sync-drift checks, toolchain/MCP/`.venv` health, and Antigravity token auditing.

## Commands

```powershell
# Secret-safe .env vs .env.example key diff (never prints or stores values)
pharos env . --json

# BLAKE3 hash comparison between Agent-Instructions/ + actions/ and ~/.gemini/
pharos sync-status --json

# Toolchain, Git noreply email, mcp_config.json path, and .venv health check
pharos doctor . --json
pharos doctor . --scan-library --json

# Antigravity per-turn prompt overhead, skill headers, MCP caches & brain audit
pharos tokens .
pharos tokens . --json
```
