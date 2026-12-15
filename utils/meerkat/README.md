# Meerkat — Multi-Repo Fleet Watch CLI

`rayon`-parallel sentinel (`meerkat`) that scans `Vibecode-QOL` and every project under `%USERPROFILE%\Downloads\Antigravity` / `library.json` to flag left-behind unpushed commits, uncommitted edits, stashes, secondary worktrees, and non-noreply emails.

## Commands

```powershell
# Watch all Vibemaxxer & Antigravity Library repos in parallel
cargo run --quiet --manifest-path .\utils\meerkat\Cargo.toml -- watch

# Only show repos needing attention (+ include Rust target/ sizes)
cargo run --quiet --manifest-path .\utils\meerkat\Cargo.toml -- watch --only-alerts --with-sizes --json
```

## Verification

```powershell
cargo clippy --manifest-path .\utils\meerkat\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\meerkat\Cargo.toml
```
