# Project Library: Agent Instructions

One crate, two programs: the window app `project-library` and the command `dyson`. [README.md](./README.md) says what they do.

| Path | Contents |
| :--- | :--- |
| `src/model.rs` | `library.json`: load, save, validate, find the projects folder |
| `src/scanner.rs` | `dyson sync`: finds projects and how each one starts |
| `src/setup.rs`, `src/setup/` | `dyson setup`: the drafts, commands as one PowerShell line, secrets |
| `src/relocate.rs` | `dyson relocate` |
| `src/runner.rs` | Starts programs for the app and ends them with their children |
| `src/ui.rs`, `src/ui/`, `src/theme.rs` | The app's window |

## Rules

- **Projects folder**: always through `resolve_root_and_manifest` and `toolkit_core::projects`. Never hard-code it or a user name.
- **`setup`**
  - It never changes an existing file, and every action is reported even when `t3.json` exists: scripts fill T3 Code's menus from `--dry-run --json`.
  - Only facts: no placeholders, no guesses. What is left out gets a note.
  - T3 Code types a command into a terminal that it uses again, so a line must put the folder and variables back. Test new quoting in real Windows PowerShell 5.1, as `tests/agent_files_tests.rs` does: it drops empty arguments and inner double quotes.
  - When in doubt, a value is a secret.
- **`relocate`**: keep the order check, rename, link, rewrite, validate, and undo after any failure. It may only ever remove a link, never a real folder. If the rename fails, the error names the programs in the way (`toolkit_core::locks`).
- **Bot panel**: optional, through the default feature `bot-panel`. The crate must also build without it.
- **Look**: colours and frames come from `utils/gui-theme`, accents from `src/theme.rs`.
- **Output**: agents read the plain text, so it must name everything they need. `--json` is for scripts.
- Never add `Vibecode-QOL` to `library.json`, and never put secrets in it. After editing it by hand, run `dyson validate`.

## Checks

`cargo clippy -p project-library --all-targets -- -D warnings`, `cargo test -p project-library` and `cargo check -p project-library --no-default-features`. Build a release EXE only when the user asks for one.
