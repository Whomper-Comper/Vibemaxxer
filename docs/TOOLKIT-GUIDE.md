# Vibemaxxer Toolkit Guide (For AI Agents Modifying Vibemaxxer)

Architectural blueprint and maintenance manual for AI agents modifying, debugging, or extending **Vibemaxxer** (`Vibecode-QOL`).

> Only **using** Vibemaxxer CLIs on another project? Read [docs/USING-VIBEMAXXER.md](./USING-VIBEMAXXER.md) instead.

---

## 1. Component Architecture & Ownership Map

Vibemaxxer is organized into **5 top-level areas** comprising **14 components**, 13 of them maintained:

| # | Component Path | Runtime / Stack | Binary / Entrypoint | Role |
| :-: | :--- | :--- | :--- | :--- |
| 1 | `Agent-Instructions/` | Markdown + ANT (`.mjs`) | `scripts/sync.mjs`, `scripts/vibemaxxer.mjs`, `scripts/finish-push.mjs`, `hooks/*.mjs` | Source of truth for every agent (16 rules, 11 skills [10 stable + 1 WIP], 2 hooks) and the one sync script |
| 2 | `actions/` | Markdown playbooks | `actions/*.md` | 4 plan-first playbooks installed to `%USERPROFILE%\.vibemaxxer\actions\` |
| 3 | `scripts/install-tools.mjs` | ANT (`.mjs`) | `scripts/install-tools.mjs` | Deploys built CLIs + `.cmd` shims into `%USERPROFILE%\.vibemaxxer\bin\`, manages User `PATH`, and cleans retired `.exe`s |
| 4 | `Discord-Antigravity-MCP/` | Rust + ANT TypeScript | `discord-bot/` + `mcp/src/index.ts` | **Deprecated.** Discord bot and stdio MCP server; excluded from the default checks in `.tesla.toml` |
| 5 | `utils/tesla/` | Rust 2024 CLI | `tesla` | **Tesla**: universal multi-stack test runner, static hygiene scanner, Rule 3 guard, Job Object timeouts & log compactor (`run`/`detect`/`hygiene`/`init`/`roll`/`log-stats`) |
| 6 | `utils/radiant/` | Rust 2024 CLI (`rayon`) | `radiant` | **Radiant**: budget-capped repo mapper, Git diff summary, parallel multi-repo sentinel & Rule 8 handoff trail (`map`/`diff`/`watch`/`trail`) |
| 7 | `utils/pharos/` | Rust 2024 CLI (`blake3`) | `pharos` | **Pharos**: 100% read-only `.env` key diff, sync check per agent, toolchain/MCP/`.venv` doctor & prompt token auditor (`env`/`sync-status`/`doctor`/`tokens`) |
| 8 | `utils/magnetar/` | Rust 2024 CLI (`rayon`, Win32) | `magnetar` | **Magnetar**: parallel junction-safe surgical disk/cache/`~/.gemini` cleaner & native Win32 listening-port / safe process-tree killer, plus which programs hold a file or folder open (`audit`/`clean`/`ports`/`locks`) |
| 9 | `utils/project-library/` | Rust 2024 (`egui`/`eframe`) | `project-library`, `project-sync` | Unified pure-black project launcher GUI (`LIBRARY \| BOT PANEL`) & `library.json` sync CLI |
| 10 | `utils/czkawka-lite/` | Rust 2024 (`egui` + `blake3`) | `czkawka-lite`, `czkawka-lite-cli` | Cut-down MIT Czkawka duplicate/empty/`.bak` GUI + strictly read-only agent CLI |
| 11 | `utils/local-bot-control-panel/` | Rust 2024 (`egui` lib + bin) | `local-bot-panel` + `local_bot_control_panel` lib | Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel (also embedded in `project-library`) |
| 12 | `claude/` | ANT (`.mjs`) + Markdown | `hooks/claude-hook-adapter.mjs`, `rules/CLAUDE-OVERLAY.md` | Claude Code side: translates hook payloads and lists the few differences. `scripts/sync-claude.mjs` is a shortcut for `sync.mjs --agent claude` |
| 13 | `utils/toolkit-core/` | Rust 2024 lib | — | Code shared by every tool: `projects` (folder lookup), `library` (reads `library.json`), `paths`, `process` (hidden commands, `run_git`), `job` (Job Objects), `locks`, `text` |
| 14 | `utils/gui-theme/` | Rust 2024 lib | — | Colours and frames shared by the three GUIs; each app adds only its own accents |

### How Components Interlock

```mermaid
flowchart LR
    AI["Agent-Instructions/ + actions/ + claude/"] -- "sync.mjs" --> SH["~/.vibemaxxer/ (hooks, scripts, actions)"]
    AI -- "sync.mjs" --> GEM["~/.gemini/ (rules, skills)"]
    AI -- "sync.mjs" --> CL["~/.claude/ (rules, skills, commands)"]
    PH["utils/pharos"] -- "sync-status & tokens" --> GEM
    PH -- "sync-status & tokens" --> CL
    FP["finish-push.mjs"] -- "hygiene & --test" --> TE["utils/tesla"]
    RD["utils/radiant"] -- "path crate (ports)" --> MG["utils/magnetar"]
    AL["utils/project-library"] -- "feature: bot-panel" --> LB["utils/local-bot-control-panel"]
    INS["scripts/install-tools.mjs"] -- "deploys built release EXEs" --> BIN["~/.vibemaxxer/bin/"]
```

- `Agent-Instructions/scripts/sync.mjs [--agent antigravity|claude|all]` installs shared files (hooks, scripts, actions) to `%USERPROFILE%\.vibemaxxer\`, and rules and skills to each agent. It writes only files that differ, backs each one up, and removes the installed copies of renamed items (`RETIRED_SKILLS`, `RETIRED_ACTIONS`). `sync.ps1` and `claude/scripts/sync-claude.mjs` only forward to it.
- Copies also stay at the older locations (`~/.gemini/config/{hooks,scripts,actions}`, `~/.claude/vibemaxxer/hooks`) for saved prompts and open sessions.
- **Hooks**: `safety-guard.mjs` exports `decide()` and `long-work-ping.mjs` exports `handle()`. Antigravity runs them as scripts; `claude-hook-adapter.mjs` imports them, so each command starts one process. If the guard cannot load, the adapter answers "ask", never silence. `tests/guard_cases.mjs` holds both agents to the same decisions; add new cases there.
- **Discord pings**: `long-work-ping.mjs` posts to the user's webhook. It reads its settings only from this repository's `.env` (found through `~/.vibemaxxer/source.json`), never from `process.env`, because ANT loads the `.env` of the folder it runs in. `vibemaxxer ping` uses the same code.
- `pharos sync-status` mirrors the file list in `sync.mjs` (`src/sync_check.rs`); change both together. `pharos doctor` checks MCP paths in `~/.gemini/config/mcp_config.json` and `~/.claude.json` without reading `env` values; `pharos tokens` reports what each agent loads into every conversation.
- `finish-push.mjs` is the entry point; its code is in `scripts/finish-push/*.mjs`, which `sync.mjs` installs as a whole folder. It runs a prebuilt `tesla` for `hygiene` and `--test` (`run --changed --json`): `utils/target/release`, then `~/.vibemaxxer/bin`, then `utils/target/debug`, then `PATH`.
- `utils/radiant/` depends on `utils/magnetar/` directly as a path crate (`magnetar = { path = "../magnetar" }`) for zero-subprocess Win32 listening-port detection in `radiant trail`.
- Every tool finds the projects folder through `toolkit_core::projects`: `VIBEMAXXER_PROJECTS_DIR`, `ANTIGRAVITY_ROOT` (older name), `Downloads\Projects`, then the earlier default `Downloads\Antigravity`. Never hard-code the path. The tools read both the current `library.json` (`entries` + `settings.root_dir` + `relative_path`) and older `projects` (`path`) files.
- `scripts/install-tools.mjs` copies already-built release CLIs from `utils/target/release` and writes the `finish-push` and `vibemaxxer` shims. For renamed tools (`RENAMED`) it removes the old `.exe` only once the new one is installed, and leaves a `.cmd` under the old name. It never runs `cargo build --release` unless `--build` is passed (guarded by `safety-guard.mjs`).
- `utils/project-library/` embeds `utils/local-bot-control-panel/` behind the default `bot-panel` feature and MUST stay buildable decoupled via `cargo check --no-default-features`.
- `utils/` is one Cargo workspace: one `Cargo.lock` and one `utils/target`, so shared dependencies compile once. Its `Cargo.toml` makes Clippy warnings errors for every crate and keeps debug builds small (line numbers only). `Discord-Antigravity-MCP/discord-bot` stays separate.
- `tesla run --changed` tests the changed crates plus the crates that depend on them; a change to `utils/Cargo.toml` or `Cargo.lock` selects all of them. Root docs select nothing (hygiene still runs); other root files select everything. One cargo command runs at a time while light checks run beside it, and tests compile under their own limit (`build_timeout_secs`, default 900 s) before the normal one applies.
- `tesla` finds every `*_test.mjs` under `Agent-Instructions/tests/` and runs each as its own check, so keep test files independent. `.tesla.toml` adds the `claude/` and `website/` suites.

---

## 2. Non-Negotiable Engineering Invariants

Every change to Vibemaxxer must uphold these invariants (enforced automatically by `tesla hygiene` and `safety-guard.mjs`):

1. **Zero Personal Info or Secrets in Tracked Files**:
   - Never commit Windows usernames (`C:\Users\<real_user>\`), personal emails, Discord IDs, tokens, `.env`, or live `access-policy.toml` / `bot-panel-config.json`.
   - Use `%USERPROFILE%`, `~`, `os.homedir()`, `std::env::var_os("USERPROFILE")`, or approved synthetic placeholders (`YOUR_USER`, `testuser`, `default`, `192.0.2.x`).
   - Keep repo Git author set to GitHub noreply (`git config user.email "Whomper-Comper@users.noreply.github.com"`).
2. **Global & Workspace Token Budgets**:
   - Hard cap for `Agent-Instructions/rules/AGENTS.md`: `24,000` B (`tesla hygiene` warns at `19,000` B; keep target `< 10,000` B by delegating manuals/examples to `skills/*/SKILL.md` and `docs/`).
   - Keep root `AGENTS.md` `< 4,000` B and each user skill frontmatter description `< 260` B (monitored by `pharos tokens .`).
3. **Rule 3 Release EXE Gate & `"work is finished"`**:
   - Never run `cargo build --release` or `ant compile` during routine edits, bugfixes, or tests unless explicitly requested (or `"work is finished"`).
   - Never add release EXE build commands into `tesla` checks or `.tesla.toml`.
4. **Surgical Release `.exe` Preservation**:
   - Never run blanket `cargo clean` or delete `target/release/*.exe` or `*.dll`.
   - Clean Rust `target/` surgically (`target/debug` + intermediate `target/release/{deps,build,incremental,.fingerprint,examples,*.pdb,*.rlib,*.d,*.lib,*.exp,*.rmeta}`) and verify surviving `.exe` files have `size > 0`.
5. **Rule 15 Pure-Black Zero-Glow UI Theme (for `egui` / Web UI)**:
   - Canvas `#070708`, panels `#111114`, inputs `#15151a`, `1px` hairline borders `#1b1b20` / `#232329`, corners `0px`–`4px` max, strictly zero glow/shadows/blobs/glassmorphism.
6. **Windows Safety Primitives**:
   - Skip symlinks and NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT = 0x0400`) on all filesystem walks and deletions.
   - Call `toolkit_core::process::hide_window` on child `Command` spawns, and use its `run_git` for Git.
   - Use `toolkit_core::job` (Windows Job Objects) for managed child process trees (`project-library`, `local-bot-control-panel`, `tesla`).
7. **Token-Efficient CLI Contract**:
   - Every agent-facing CLI MUST emit a single **compact** JSON object/array on `stdout` for `--json` (optional `--pretty` when human readability is helpful), keep passing outputs minimal, enforce line/width budgets on text outputs, and never leak secrets.

---

## 3. Extension Checklists

### A. Extending One of the 4 CLI Crates (Preferred Over Adding a New Crate)
Before creating a brand-new crate under `utils/`, place new subcommands inside the matching domain crate:
- **Testing, linting, hygiene, log analysis** → `utils/tesla/`
- **Repo mapping, Git diffs, multi-repo status, handoffs** → `utils/radiant/`
- **Read-only `.env`, sync-drift, toolchains, MCP/`.venv` doctor, token audits** → `utils/pharos/`
- **Windows housekeeping: disk cleanup, ports, processes, file locks** → `utils/magnetar/`

Code that a second crate needs belongs in `utils/toolkit-core/`. When adding a subcommand or (if genuinely distinct) a new `edition = "2024"` crate:
1. Reuse already-cached deps (`anyhow`, `clap`, `serde`, `serde_json`, `blake3`, `rayon`, `toml`, `windows-sys`, dev `tempfile`).
2. Keep `[lib]` + `[[bin]]`, support compact `--json`, add `--dry-run` on any mutating path, and skip NTFS junctions (`toolkit_core::paths::is_reparse_or_symlink`).
3. Add the crate to `utils/Cargo.toml`, and write isolated tests using `tempfile::TempDir` (never mutate host repo or user home).
4. Update crate `README.md` + `AGENTS.md`, `docs/USING-VIBEMAXXER.md`, `docs/TOOLKIT-GUIDE.md`, root `README.md` / `AGENTS.md`, and `scripts/install-tools.mjs` (if a new binary was added). Update `t3.json` when a command it runs is added, renamed or removed.
5. Verify with `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `tesla hygiene . --json`.

### B. Editing Global Rules, Skills, Hooks, Scripts, or Actions (`Agent-Instructions/` & `actions/`)
1. **Never edit the installed copies** (`~/.vibemaxxer`, `~/.gemini`, `~/.claude`) — edit inside `Agent-Instructions/` or `actions/` and sync.
2. **Global scripts (`Agent-Instructions/scripts/*.mjs`)**: Write for ANT using built-ins only; add to `planShared` in `sync.mjs` and `check_shared` in `utils/pharos/src/sync_check.rs`; guard mutating flags in `hooks/safety-guard.mjs` + `tests/guard_cases.mjs`; add `tests/<name>_test.mjs` using `node:assert/strict`.
3. **Hooks (`Agent-Instructions/hooks/`)**: Invoked via `%USERPROFILE%\.ant\bin\ant.exe`; emit strictly one JSON object to `stdout`; fail open (`{"decision":"allow"}` / `{}`) on malformed stdin or offline bridges; update `hooks.json`, the Claude hooks in `sync.mjs` (`addClaudeHooks`), and the tests for both agents.
4. **Actions (`actions/*.md`)**: Follow the 4-phase plan-first template in `actions/README.md` (its **Summary** line, at most 110 characters, becomes the Claude Code command description) and route via a progressive-disclosure skill.
5. **Sync & verify**:
   ```powershell
   ant .\Agent-Instructions\scripts\sync.mjs --dry-run
   ant .\Agent-Instructions\scripts\sync.mjs
   tesla run . --only ant --json   # every ANT suite, side by side
   cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- sync-status --json
   cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- tokens .
   ```

### C. Modifying GUI Crates or `Discord-Antigravity-MCP`
- **Layout**: `src/ui.rs` holds the state and main loop, and `src/ui/*.rs` holds one file per panel or dialog.
- **`project-library`**: Verify default build, `cargo check --no-default-features`, `cargo clippy --all-targets`, and `cargo test`.
- **`local-bot-control-panel`**: Keep `src/lib.rs` cleanly embeddable by `project-library`.
- **`czkawka-lite`**: Preserve MIT attribution, read-only guarantee on `czkawka-lite-cli`, and compact `--json` output.
- **`Discord-Antigravity-MCP`** (deprecated; only when asked): Never edit live `access-policy.toml` or `discord-bot/.env` (edit `*.example.*` only); keep HTTP bridges bound to `127.0.0.1` and tokens SHA-256 hashed; verify `discord-bot` (`clippy` + `test`) and `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`.

---

## 4. Verified Platform & Runtime Pitfalls

| Runtime / Platform | Verified Pitfall | Required Pattern |
| :--- | :--- | :--- |
| **ANT** | After a long `spawnSync`, its clock is behind, so an `AbortSignal.timeout` made right after fires at once. | Wait one `setTimeout` before a timed `fetch`. |
| **ANT before 18.x (Windows)** | `child_process.spawnSync(..., { cwd })` **ignores `options.cwd`** and runs in parent `process.cwd()`. | Always pass explicit directory args (`git -C <dir>`, `--repo <dir>`, `gh ... -R owner/repo`). |
| **ANT (Windows)** | `fileURLToPath(import.meta.url)` returns `/C:/...`; `path.resolve` turns it into `C:\C:\...`, so entry-point checks silently fail. | Use `import.meta.filename` or `process.argv[1]`. |
| **ANT 18.1 (Windows)** | `pathToFileURL` returns an unusable URL, and `import()` fails for some absolute paths. | Use relative specifiers for dynamic imports. |
| **ANT 18.1 (Windows)** | `fs.renameSync` fails with `EEXIST` when the target exists. | Write the target directly, or remove it first. |
| **ANT** | No built-in `node:test`, `ant:test`, `ant:sqlite` (`node:sqlite` exists since 18.x); importing `ant:internal/pkg` runs the CLI. | Write tests with `node:assert/strict` in `tests/*_test.mjs`. |
| **PowerShell 5.1** | Mangles complex quotes in multiline `ant -e "..."` and `CreateProcess` `-Command` args; no `&&`/`||`. | Use script files (`ant script.mjs`), `-EncodedCommand` (UTF-16LE Base64), repeatable `--bullet` flags, and `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`. |
| **Git on Windows** | `git status --porcelain` lines start with a space (`" M file"`); `.trim()` on full stdout corrupts line 0; non-ASCII paths octal-escape. | Split lines without trimming stdout first; pass `-c core.quotepath=false`; normalize drive-letter casing. |
| **Windows NTFS** | Compatibility junctions (`AppData\Local\Application Data`) cause infinite recursion or access errors. | Check `symlink_metadata` / `lstatSync` + `FILE_ATTRIBUTE_REPARSE_POINT (0x0400)` before descending or deleting. |
| **Rust CLI probing** | `tesla` supports `--version` and `--help`; legacy `vibetest` only supported `--help`. | Probe binary availability with `--help`. |

---

## 5. Pre-Finish & Shipping Verification Matrix

```powershell
# 1. Fast incremental check across touched stacks
cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml -- run . --changed --json

# 2. Full strict verification + static hygiene (secrets, PII paths, AGENTS.md cap, links)
cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml -- run . --mode full --strict --json
cargo run --quiet --manifest-path .\utils\tesla\Cargo.toml -- hygiene . --json

# 3. Verify the installed copies & prompt size for each agent
cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- sync-status --json
cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- tokens .

# 4. Preview outgoing diff before writing commit title/bullets
cargo run --quiet --manifest-path .\utils\radiant\Cargo.toml -- diff .

# 5. Authorized GitHub push (ONLY when explicitly requested or "work is finished")
ant "$env:USERPROFILE\.vibemaxxer\scripts\finish-push.mjs" push --title "feat(scope): summary" --bullet "Concrete change" --json
```
