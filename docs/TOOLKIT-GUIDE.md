# Toolkit Guide

For agents that change Vibemaxxer (`Vibecode-QOL`): what is where, what must stay true, and what goes wrong on Windows. To only use the commands, read [USING-VIBEMAXXER.md](./USING-VIBEMAXXER.md).

## 1. What is where

| Path | Contents |
| :--- | :--- |
| `Agent-Instructions/` | Rules, skills, hooks and ANT scripts for every agent (`sync`, `vibemaxxer`, `finish-push`, `chompzilla`) |
| `actions/` | Playbooks for bigger jobs |
| `claude/` | Claude Code side: `hooks/claude-hook-adapter.mjs` translates hook calls, `rules/CLAUDE-OVERLAY.md` lists the few differences |
| `scripts/install-tools.mjs` | Installs the built commands and their launchers in `~/.vibemaxxer/bin/` and on the user's `PATH` |
| `utils/tesla/`, `radiant/`, `pharos/`, `magnetar/` | One Rust command each |
| `utils/project-library/` | The `dyson` command and the window app `project-library` (`LIBRARY \| BOT PANEL`) |
| `utils/czkawka-lite/` | Duplicate finder adapted from Czkawka (MIT): window app and read-only `czkawka-lite-cli` |
| `utils/local-bot-control-panel/` | Window app `local-bot-panel` for Discord bots on Windows or an Oracle server (SSH/PM2); also part of `project-library` |
| `utils/toolkit-core/` | Code the tools share: `projects` (finds the projects folder), `library` (reads `library.json`), `paths`, `process` (hidden commands, `run_git`), `job` (Job Objects), `locks`, `text` |
| `utils/gui-theme/` | Colours and frames of the window apps; each app adds only its own accents |
| `website/` | Source of vx.numb.dev |
| `Discord-Antigravity-MCP/` | Deprecated Discord bot and MCP server, left out of the default checks by `.tesla.toml` |

## 2. How the parts work together

**Installing**

- `Agent-Instructions/scripts/sync.mjs` installs hooks, scripts and playbooks in `~/.vibemaxxer/`, and rules and skills for each agent it finds (`--agent antigravity|claude|all`). It writes only files that differ, backs each one up, and removes the installed copies of renamed items (`RETIRED_SKILLS`, `RETIRED_ACTIONS`). `sync.ps1` and `claude/scripts/sync-claude.mjs` only forward to it.
- Copies also go to the older locations (`~/.gemini/config/{hooks,scripts,actions}`, `~/.claude/vibemaxxer/hooks`), for saved prompts and open sessions.
- Antigravity inside T3 Code has its own profile (`~/.t3/userdata/providers/antigravity/<id>`). Guard and pings are installed there too.
- In `~/.claude/settings.json`, sync adds the hooks and turns off the credit lines in commits and pull requests (`attribution`), unless the user set their own.
- `pharos sync-status` has the same file list in `src/sync_check.rs`; change both together.
- `install-tools.mjs` copies built commands from `utils/target/release`. For the ANT scripts it writes launchers: a `.cmd`, and one without extension for Git Bash. For a renamed tool (`RENAMED`) it removes the old `.exe` only once the new one is installed, and leaves a launcher under the old name: `project-sync` and `antigravity-sync` start `dyson`.

**Hooks**

- `safety-guard.mjs` exports `decide()`, `long-work-ping.mjs` exports `handle()`. Antigravity runs them as scripts; the Claude Code adapter imports them, so each command starts one process. If the guard cannot load, the adapter answers "ask", never silence.
- `user-approval.mjs` finds out whether the user's own message asks for a push or a pull request; when in doubt, the guard asks. Antigravity sends the message with every call. Claude Code reports it once per turn, so the adapter notes only "push approved" or "pull request approved" in the temp folder until the turn ends, never the message.
- `tests/guard_cases.mjs` holds both agents to the same decisions. Add new cases there.
- The pings read their settings only from this repository's `.env` (found through `~/.vibemaxxer/source.json`), never from `process.env`, because ANT loads the `.env` of the folder it runs in. `vibemaxxer ping` uses the same code.

**Commands**

- Every tool finds the projects folder through `toolkit_core::projects`: `VIBEMAXXER_PROJECTS_DIR`, `ANTIGRAVITY_ROOT` (older name), `Downloads\Projects`, then the earlier default `Downloads\Antigravity`. Never hard-code it. The tools read the current `library.json` (`entries`, `settings.root_dir`, `relative_path`) and older files (`projects`, `path`).
- `radiant` uses `magnetar` as a library, to list open ports in `trail`.
- `project-library` embeds `local-bot-control-panel` through the default feature `bot-panel` and must also build without it (`cargo check --no-default-features`).
- `finish-push.mjs` and `chompzilla.mjs` are entry points. Their code is in the folder of the same name, which sync installs as a whole.
- `finish-push` uses a prebuilt `tesla` for hygiene and `--test`, from `utils/target/release`, `~/.vibemaxxer/bin`, `utils/target/debug` or `PATH`, in that order.

**Building and testing**

- `utils/` is one Cargo workspace with one `Cargo.lock` and one `utils/target`, so shared dependencies compile once. Its `Cargo.toml` turns Clippy warnings into errors and keeps debug builds small (line numbers only). `Discord-Antigravity-MCP/discord-bot` stays separate.
- `tesla run --changed` tests the changed crates and those that depend on them. `utils/Cargo.toml` and `Cargo.lock` select every crate, other files at the root select everything, and docs at the root select nothing (hygiene still runs).
- One cargo command runs at a time, with light checks beside it. Tests compile under their own limit (`build_timeout_secs`, default 900 s) before the normal one applies.
- Tesla runs each `*_test.mjs` in `Agent-Instructions/tests/` as its own check, so keep test files independent. `.tesla.toml` adds the `claude/` and `website/` suites.

## 3. What must stay true

`tesla hygiene` and the safety guard enforce most of this.

1. **No personal data or secrets in tracked files.** No Windows user names, e-mail addresses, Discord IDs, tokens, `.env`, `access-policy.toml` or `bot-panel-config.json`. Use `%USERPROFILE%`, `~`, `os.homedir()`, `std::env::var_os("USERPROFILE")`, or placeholders (`YOUR_USER`, `testuser`, `default`, `192.0.2.x`). Commit with the GitHub noreply address: `git config user.email "Whomper-Comper@users.noreply.github.com"`.
2. **Instructions stay small.** `rules/AGENTS.md`: aim below 10,000 B; hygiene warns at 19,000 B and fails at 24,000 B, where agents cut it off. Root `AGENTS.md` below 4,000 B, each skill description below 260 B (`pharos tokens .`). Details belong in `skills/*/SKILL.md` and `docs/`.
3. **No release EXE unless the user asks for one** (or says "work is finished"): no `cargo build --release` or `ant compile`, also not in Tesla checks or `.tesla.toml`.
4. **Release EXEs survive every cleanup.** No blanket `cargo clean`, and never delete `target/release/*.exe` or `*.dll`. Remove only `target/debug` and, in `target/release`, `deps`, `build`, `incremental`, `.fingerprint`, `examples` and `*.pdb`, `*.rlib`, `*.d`, `*.lib`, `*.exp`, `*.rmeta`. Then check that the remaining EXEs are larger than 0 bytes.
5. **Flat black look** in window apps and web pages: canvas `#070708`, panels `#111114`, inputs `#15151a`, `1px` borders `#1b1b20` or `#232329`, corners of at most `4px`; no glow, shadows, blobs or glass effects.
6. **Safe on Windows.** Skip symlinks and junctions (`FILE_ATTRIBUTE_REPARSE_POINT = 0x0400`) whenever you walk or delete folders. Start programs through `toolkit_core::process::hide_window`, Git through its `run_git`, and process trees in `toolkit_core::job`.
7. **Short output for agents.** Plain text is the default: few lines, a fixed limit, and error messages that say in one line what to do next. `--json` prints one compact object or array for scripts (`--pretty` where it helps people). Never print secrets.

## 4. How to extend it

### Commands

Put a new subcommand where it belongs before you create a new crate: tests, hygiene and logs in `tesla`; repositories, Git and handoffs in `radiant`; read-only checks of the setup in `pharos`; disk, ports, programs and waiting in `magnetar`; the projects folder in `project-library` (`dyson`); servers and databases in `chompzilla`. Code that a second crate needs goes to `utils/toolkit-core/`.

1. Use the dependencies that are already there: `anyhow`, `clap`, `serde`, `serde_json`, `blake3`, `rayon`, `toml`, `windows-sys`, and `tempfile` for tests.
2. A new crate uses edition 2024, has `[lib]` and `[[bin]]`, and is listed in `utils/Cargo.toml`. Give everything that changes files a `--dry-run`, and skip junctions (`toolkit_core::paths::is_reparse_or_symlink`).
3. Tests work in a `tempfile::TempDir`, never in this repository or the user's home folder.
4. Update the crate's `README.md` and `AGENTS.md`, `docs/`, the root `README.md` and `AGENTS.md`, and the page in `website/content/cli/`. A new program also goes into `scripts/install-tools.mjs`. Update `t3.json` when a command it runs is added, renamed or removed.
5. Check with `cargo clippy --all-targets -- -D warnings`, `cargo test` and `tesla hygiene .`.

### Rules, skills, hooks, scripts and playbooks

1. Edit them in `Agent-Instructions/` and `actions/`, never the installed copies in `~/.vibemaxxer`, `~/.gemini` or `~/.claude`.
2. **Scripts** run with ANT and use only its built-in modules. Add a new one to `planShared` in `sync.mjs` and to `check_shared` in `utils/pharos/src/sync_check.rs`, cover flags that change something in `hooks/safety-guard.mjs` and `tests/guard_cases.mjs`, and write `tests/<name>_test.mjs` with `node:assert/strict`.
3. **Hooks** run with `%USERPROFILE%\.ant\bin\ant.exe` and print exactly one JSON object. Malformed input or a missing network must not disturb the agent (`{"decision":"allow"}` or `{}`). Update `hooks.json`, `addClaudeHooks` in `sync.mjs`, and the tests for both agents.
4. **Playbooks** follow the template in [actions/README.md](../actions/README.md). Their **Summary** line, a sentence of 41 to 110 characters, becomes the description of the `/vm-…` command. Let a skill point to each playbook.
5. Then:
   ```powershell
   ant .\Agent-Instructions\scripts\sync.mjs --dry-run
   ant .\Agent-Instructions\scripts\sync.mjs
   tesla run . --only ant    # every suite that ANT runs
   pharos sync-status
   pharos tokens .
   ```

### Window apps and the Discord bot

- `src/ui.rs` holds the state and the main loop, `src/ui/*.rs` one file per panel or dialog.
- `local-bot-control-panel`: `src/lib.rs` must stay easy to embed.
- `czkawka-lite`: keep the MIT attribution, and keep `czkawka-lite-cli` read-only.
- `Discord-Antigravity-MCP` (only when asked): edit the `*.example.*` files, never the live `access-policy.toml` or `discord-bot/.env`. Its bridges listen on `127.0.0.1` only, and tokens are stored as SHA-256 hashes. Test `discord-bot` with `cargo clippy` and `cargo test`, the MCP server with `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`.

## 5. Pitfalls

| Where | What happens | Do this |
| :--- | :--- | :--- |
| ANT | After a long `spawnSync` its clock is behind, so an `AbortSignal.timeout` made right after it fires at once | Wait for one `setTimeout` before a timed `fetch` |
| ANT | `fileURLToPath(import.meta.url)` returns `/C:/…`, which `path.resolve` turns into `C:\C:\…`, so checks for the entry point silently fail | Use `import.meta.filename` or `process.argv[1]` |
| ANT 18.1 | `pathToFileURL` returns an unusable URL | Pass plain paths to `import()`, absolute or relative |
| ANT 18.1 | `fs.renameSync` fails with `EEXIST` when the target exists | `await fs.promises.rename(…)`, or write the target directly |
| ANT 18.1 | `existsSync`, `statSync`, `mkdirSync`, `copyFileSync`, `renameSync` and `unlinkSync` miss names with accents or create garbled ones | `lstatSync` finds them; reading, writing and listing work |
| ANT | There is no `node:test`, `ant:test` or `ant:sqlite` (`node:sqlite` exists since 18.x); importing `ant:internal/pkg` runs the CLI | Write tests as plain scripts with `node:assert/strict` |
| PowerShell 5.1 | Breaks quotes in multi-line `ant -e "…"` and `-Command` arguments; has no `&&` or `\|\|` | Use script files, `-EncodedCommand` (UTF-16LE Base64), repeated `--bullet` flags instead of multi-line text, and `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }` |
| Git | Lines of `git status --porcelain` can start with a space, so trimming the whole output damages the first one; non-ASCII paths come escaped | Split before trimming, pass `-c core.quotepath=false`, and treat drive letters as case-insensitive |
| NTFS | Junctions such as `AppData\Local\Application Data` lead to endless recursion or access errors | Check `symlink_metadata` or `lstatSync` and the reparse flag before you enter or delete a folder |
| Older installs | `vibetest`, Tesla's predecessor, knows `--help` but not `--version` | Test with `--help` whether a command exists |

## 6. Before you finish

```powershell
tesla run . --changed                  # while you work
tesla run . --mode full --strict       # before a push: all tests, lints, formatting and hygiene
pharos sync-status                     # do the installed copies match?
radiant diff .                         # what goes into the commit
finish-push push --title "feat(scope): summary" --bullet "Concrete change"    # only when the user asked
finish-push ci                         # did GitHub Actions pass?
```

To test the version in this repository instead of the installed one, replace `tesla` with `cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml --` (likewise for the other Rust commands).
