# PwP — Agent Guidance

- **Crate**: `utils/pwp/` (binary: `pwp`, Rust edition `2024`).
- **Purpose**: Fast Rule 12 port-conflict check and process-tree cleanup (`pwp list --json`, `pwp check <ports> --json`, `pwp kill --port <p> --dry-run --json`).
- **Implementation**: Pure Win32 APIs via `windows-sys` (`GetExtendedTcpTable`, `CreateToolhelp32Snapshot`, `QueryFullProcessImageNameW`, `TerminateProcess`) + `%USERPROFILE%\Downloads\Antigravity\library.json` project matching.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
