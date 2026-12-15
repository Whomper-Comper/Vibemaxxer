# Dung Beetle — Log Compactor & Error Extractor

Pure-Rust CLI (`dung-beetle`) that rolls messy compiler dumps, test logs, and runtime tracebacks into a compact, ANSI-free, deduplicated ball under a strict line budget.

## Commands

```powershell
# Compact a log file into <= 80 lines (or pipe via stdin)
cargo run --quiet --manifest-path .\utils\dung-beetle\Cargo.toml -- roll .\app.log --budget 80 --json

# Fast line/error/repeat stats without printing the full log
cargo run --quiet --manifest-path .\utils\dung-beetle\Cargo.toml -- stats .\app.log --json
```

## Verification

```powershell
cargo clippy --manifest-path .\utils\dung-beetle\Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path .\utils\dung-beetle\Cargo.toml
```
