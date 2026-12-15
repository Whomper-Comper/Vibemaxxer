# WHTMT? — What Happened To My Tokens?

Pure-Rust Antigravity context & token overhead auditor (`whtmt`). Breaks down fixed per-turn prompt overhead (global & workspace `AGENTS.md`, idle skill frontmatter headers, cached MCP tool schemas), on-demand workspace docs, and `~/.gemini/antigravity/brain/` storage.

## Commands

```powershell
# Audit current workspace & ~/.gemini per-turn token overhead
cargo run --quiet --manifest-path .\utils\whtmt\Cargo.toml -- audit .

# Compact JSON output with top 15 token hogs
cargo run --quiet --manifest-path .\utils\whtmt\Cargo.toml -- audit . --top 15 --json
```

## Verification

```powershell
cargo clippy --manifest-path .\utils\whtmt\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\whtmt\Cargo.toml
```
