# Magnetar — Agent Instructions

`utils/magnetar/` is the Windows ops CLI (surgical disk/`~/.gemini` cleaner + Win32 listening ports & safe process-tree killer).

- **Safety invariants**: Always preserve `target/release/*.exe` and `*.dll`, skip NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT`), protect active Antigravity chats & `.md`/`.jsonl`/`config/`/`AGENTS.md`, and keep the Windows system-PID blocklist intact.
- **Library contract**: `utils/radiant/` imports `magnetar::library` and `magnetar::ports::tcp` directly — keep public signatures clean and `#[cfg(windows)]`-guarded.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
