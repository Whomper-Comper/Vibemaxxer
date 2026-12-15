# ET — Env Tools

Secret-safe pure-Rust CLI for `.env` key diffing, `%USERPROFILE%\.gemini` BLAKE3 sync-drift detection, and local toolchain / MCP / `.venv` diagnostics.

## Commands

```powershell
# Secret-safe .env vs .env.example key diff (NEVER reads or prints values)
cargo run --quiet --manifest-path .\utils\et\Cargo.toml -- env . --json

# BLAKE3 sync-drift check between Agent-Instructions/ + actions/ and ~/.gemini/
cargo run --quiet --manifest-path .\utils\et\Cargo.toml -- sync-status --json

# Toolchain, git noreply email, MCP config paths, and .venv health check
cargo run --quiet --manifest-path .\utils\et\Cargo.toml -- doctor . --json
```

## Security Guarantees (Rule 10)

- Secret values inside `.env` are discarded during line parsing and never stored in memory structs or serialized output.
- Personal `git config user.email` addresses are reported only as `noreply` / `unset` / `non-noreply (redacted)`.
- `mcp_config.json` checks inspect only executable/script path existence and never touch `env` secret maps.

## Verification

```powershell
cargo clippy --manifest-path .\utils\et\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\et\Cargo.toml
```
