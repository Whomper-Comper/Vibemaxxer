# Radiant — Agent Instructions

`utils/radiant/` combines repo mapping (`map`), Git diff summaries (`diff`), parallel multi-repo sentinel (`watch`), and Rule 8 handoff trails (`trail`).

- **Token caps**: Keep `map` inline `Key docs`/`Entrypoints` capped at 8 items (`+N more`) and symbol lines capped at `<= 140` chars so `--budget` bounds both lines and tokens.
- **Privacy & Win32 safety**: Never emit raw Git `user.email` values; always run Git via `common::run_git` (`-C <dir> -c core.quotepath=false` + `CREATE_NO_WINDOW`) and skip NTFS junctions.
- **Dependency**: Uses `utils/magnetar/` as a path crate for zero-subprocess active port detection in `trail`.
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
