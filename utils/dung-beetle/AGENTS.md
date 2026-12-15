# Dung Beetle — Agent Guidance

- **Crate**: `utils/dung-beetle/` (binary: `dung-beetle`, Rust edition `2024`).
- **Purpose**: Token-saving log compressor (`dung-beetle roll` / `dung-beetle stats`) that strips ANSI escapes, folds external stack frames, deduplicates timestamps/pointers (`[×N]`), extracts project `file:line` refs, and enforces `--budget`.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
