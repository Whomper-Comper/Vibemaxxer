# Magnetar — Agent Instructions

`utils/magnetar/` is the Windows ops CLI (`wait`, `ps`, `ports` including `list [--all]`, `locks`, and surgical disk/`~/.gemini` `audit`/`clean`).

- **Safety invariants**: Always preserve `target/release/*.exe` and `*.dll`, skip NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT`), protect active Antigravity chats & `.md`/`.jsonl`/`config/`/`AGENTS.md`, keep `ps --stop` away from agents/editors/terminals/Windows, and keep the Windows system-PID blocklist intact.
- **Output**: Plain text is the default and written for agents (`wait` prints one line; exit `0` ready, `1` failed, `2` wrong usage, `3` timed out); `--json` is for scripts.
- **Library contract**: `utils/radiant/` imports `magnetar::library` and `magnetar::ports::tcp` directly — keep public signatures clean and `#[cfg(windows)]`-guarded.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
