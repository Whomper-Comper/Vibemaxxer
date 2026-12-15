# A SOCK — Agentic Speedy cOdebase Cleaner Kit

Fast, parallel, junction-safe pure-Rust CLI for surgical build-artifact cleanup, Windows/dev cache auditing, and safe `%USERPROFILE%\.gemini` maintenance.

## Commands

```powershell
# Read-only audit of the current repo (Tier 1 surgical builds & logs)
cargo run --quiet --manifest-path .\utils\a-sock\Cargo.toml -- audit --scope repo --json

# Full read-only tiered audit (repo + Downloads\Antigravity + dev caches + ~/.gemini)
cargo run --quiet --manifest-path .\utils\a-sock\Cargo.toml -- audit --scope all --active-conv <id> --json

# Dry-run Tier 1 cleanup
cargo run --quiet --manifest-path .\utils\a-sock\Cargo.toml -- clean --scope repo --tier1 --dry-run --json

# Execute approved categories only
cargo run --quiet --manifest-path .\utils\a-sock\Cargo.toml -- clean --scope repo --builds --logs --json
```

## Hard Safety Guards

- **Surgical Rust `target/`**: removes `target/debug` and intermediate `target/release/{deps,build,incremental,.fingerprint,examples,*.pdb,*.rlib,*.d,*.lib,*.exp,*.rmeta}` while strictly preserving and post-verifying every `target/release/*.exe` and `*.dll`.
- **Junction / Symlink safety**: skips `FILE_ATTRIBUTE_REPARSE_POINT` directories during parallel scans and deletions.
- **Core `~/.gemini` protection**: refuses to touch the active conversation (`--active-conv`), `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations/`, `conversation_summaries.db`, `config/`, `AGENTS.md`, `mcp/`, and `bin/`.
- **Git-aware**: never removes tracked files or directories containing tracked files.

## Verification

```powershell
cargo clippy --manifest-path .\utils\a-sock\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\a-sock\Cargo.toml
```
