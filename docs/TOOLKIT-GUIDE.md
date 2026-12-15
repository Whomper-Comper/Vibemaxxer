# Vibemaxxer Toolkit Guide (For AI Agents & Maintainers)

This document is the architectural blueprint and maintenance manual for AI agents (and developers) modifying, extending, debugging, or adding new utilities, skills, hooks, scripts, or actions to the **Vibemaxxer** (`Vibecode-QOL`) toolkit.

> **Read this first** whenever you are asked to add a new util, change global Antigravity rules, modify hooks/sync scripts, or refactor cross-component behavior inside `Vibecode-QOL`.

---

## 1. Component Architecture & Ownership Map

Vibemaxxer is organized into **4 top-level areas** comprising **16 maintained components**:

| # | Component Path | Runtime / Stack | Binary / Entrypoint | Role |
| :-: | :--- | :--- | :--- | :--- |
| 1 | `Agent-Instructions/` | Markdown + ANT 17.0 (`.mjs`) + PS 5.1 | `scripts/sync.mjs`, `scripts/finish-push.mjs`, `hooks/*.mjs` | Single source of truth synced into `%USERPROFILE%\.gemini\` (16 rules, 10 skills, 2 hooks, global push script) |
| 2 | `actions/` | Markdown playbooks | `actions/*.md` | Copy-paste prompts & plan-first playbooks synced per-entry to `%USERPROFILE%\.gemini\config\actions\` |
| 3 | `scripts/` | ANT 17.0 (`.mjs`) | `scripts/install-tools.mjs` | **Installer** — deploys built Vibemaxxer CLIs + `finish-push.cmd` shim into `%USERPROFILE%\.vibemaxxer\bin\` & User `PATH` |
| 4 | `Discord-Antigravity-MCP/` | Rust + ANT TypeScript | `discord-bot/` + `mcp/src/index.ts` | Remote Discord bot, SQLite state, GitHub watcher, embedded dark Web UI/Activity, stdio MCP server |
| 5 | `utils/antigravity-launcher/` | Rust 2024 (`egui`/`eframe`) | `antigravity-library`, `antigravity-sync` | Unified pure-black project launcher GUI (`LIBRARY \| BOT PANEL`) & `library.json` sync CLI |
| 6 | `utils/czkawka-lite/` | Rust 2024 (`egui` + `blake3`) | `czkawka-lite`, `czkawka-lite-cli` | Cut-down MIT Czkawka duplicate/empty/`.bak` GUI + strictly read-only agent CLI |
| 7 | `utils/local-bot-control-panel/` | Rust 2024 (`egui` lib + bin) | `local-bot-panel` + `local_bot_control_panel` lib | Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel (also embedded in `antigravity-launcher`) |
| 8 | `utils/vibetest/` | Rust 2024 CLI | `vibetest` | Universal multi-stack test runner, static hygiene scanner, Rule 3 EXE guard, Job Object timeouts |
| 9 | `utils/parm/` | Rust 2024 CLI | `parm` | **PARM** (*Planned for Agents Repo Mapper*) — budget-capped repo tree, public symbol outline, Git diff summary |
| 10 | `utils/et/` | Rust 2024 CLI | `et` | **ET** (*Env Tools*) — secret-safe `.env` key diff, BLAKE3 `~/.gemini` sync-drift check, toolchain/MCP/`.venv` doctor |
| 11 | `utils/a-sock/` | Rust 2024 CLI (`rayon`) | `a-sock` | **A SOCK** (*Agentic Speedy cOdebase Cleaner Kit*) — parallel, junction-safe surgical build, dev cache & `~/.gemini` cleaner |
| 12 | `utils/pwp/` | Rust 2024 CLI (Win32) | `pwp` | **PwP** (*Ports & Processes Watcher*) — native Win32 TCP listener table, `library.json` matcher, safe process-tree killer |
| 13 | `utils/dung-beetle/` | Rust 2024 CLI | `dung-beetle` | **Dung Beetle** — rolls & compacts messy logs (ANSI strip, dedup `[×N]`, external frame folding, `--budget`) |
| 14 | `utils/pheromones/` | Rust 2024 CLI | `pheromones` | **Pheromones** — Rule 8 agent guidance trail (`TODO`s, `pwp` ports, Tier A/B `Delete-Request` triage, `HANDOFF.md`) |
| 15 | `utils/meerkat/` | Rust 2024 CLI (`rayon`) | `meerkat` | **Meerkat** — parallel fleet sentinel watching repos for unpushed commits, dirty trees, stashes, and worktrees |
| 16 | `utils/whtmt/` | Rust 2024 CLI | `whtmt` | **WHTMT?** (*What Happened To My Tokens?*) — Antigravity per-turn overhead, skill header, MCP schema & brain auditor |

### How Components Interlock
- `Agent-Instructions/scripts/sync.mjs` (and `sync.ps1`) deploys `rules/AGENTS.md`, `skills/*`, `hooks/*`, `scripts/finish-push.mjs`, and `../actions/*` into `%USERPROFILE%\.gemini\`.
- `utils/et/` (`et sync-status --json`) BLAKE3-verifies that `%USERPROFILE%\.gemini\` matches the repo source of truth.
- `Agent-Instructions/scripts/finish-push.mjs` invokes prebuilt `utils/vibetest/target/release/vibetest.exe` (falling back to `debug` / `PATH`) for fast hygiene (`hygiene`) and optional `--test` (`run --changed --json`) gates.
- `utils/pheromones/` depends on `utils/pwp/` directly as a path crate to detect active project listening ports for Rule 8 handoffs.
- `scripts/install-tools.mjs` deploys already-built release CLIs + `finish-push.cmd` shim into `%USERPROFILE%\.vibemaxxer\bin\` without touching User `PATH` unless invoked without `--no-path`, and NEVER runs `cargo build --release` unless `--build` is passed (guarded by `safety-guard.mjs`).
- `utils/antigravity-launcher/` embeds `utils/local-bot-control-panel/` behind the default `bot-panel` Cargo feature and MUST always remain buildable standalone via `cargo check --no-default-features`.
- `utils/vibetest/` automatically discovers every crate under `utils/*/` (`max_depth = 3`) and every `*_test.mjs` / `*.test.mjs` under `Agent-Instructions/tests/`.

---

## 2. Non-Negotiable Engineering Invariants

Every change to Vibemaxxer must uphold these invariants (enforced automatically by `vibetest hygiene` and `safety-guard.mjs`):

1. **Zero Personal Info or Secrets in Tracked Files**:
   - Never commit Windows usernames (`C:\Users\<real_user>\`), personal emails, Discord IDs, tokens, `.env`, or live `access-policy.toml` / `bot-panel-config.json`.
   - Use `%USERPROFILE%`, `~`, `os.homedir()`, `std::env::var_os("USERPROFILE")`, or approved synthetic placeholders (`YOUR_USER`, `testuser`, `default`, `192.0.2.x`).
   - Keep repo Git author set to GitHub noreply (`git config user.email "Whomper-Comper@users.noreply.github.com"`).
2. **Global `rules/AGENTS.md` Byte Cap**:
   - Antigravity hard cap: `24,000` bytes.
   - `vibetest hygiene` warning threshold: **`19,000` bytes**.
   - Keep `Agent-Instructions/rules/AGENTS.md` strictly `< 19,000` bytes by placing detailed CLI references, examples, and checklists inside `Agent-Instructions/skills/<name>/SKILL.md` or `docs/`.
3. **Rule 3 Release EXE Gate & `"work is finished"`**:
   - Never run `cargo build --release` or `ant compile` during routine edits, bugfixes, or tests unless explicitly requested (or the user says `"work is finished"`).
   - Never add release EXE build commands into `vibetest` checks or `.vibetest.toml`.
4. **Surgical Release `.exe` Preservation**:
   - Never run blanket `cargo clean` or delete `target/release/*.exe` or `*.dll`.
   - Always clean Rust `target/` surgically (`target/debug` + intermediate `target/release/{deps,build,incremental,.fingerprint,examples,*.pdb,*.rlib,*.d,*.lib,*.exp,*.rmeta}`) and verify preserved `.exe` files remain `size > 0`.
5. **Rule 15 Pure-Black Zero-Glow UI Theme (for any `egui` / Web UI)**:
   - Canvas `#070708`, panels/chrome `#111114`, inputs `#15151a`, crisp `1px` hairline borders `#1b1b20` / `#232329`, corners `0px`–`4px` max, strictly zero glow/shadows/blobs/glassmorphism.
6. **Windows Safety Primitives**:
   - Always skip symlinks and NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT = 0x0400`) during filesystem walks and deletions.
   - Pass `CREATE_NO_WINDOW` (`0x0800_0000`) on child `Command` spawns on Windows so background helper calls never flash console windows.
   - Use Windows Job Objects (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) when launching managed child process trees (`antigravity-launcher`, `local-bot-control-panel`, `vibetest`).
7. **Token-Efficient CLI Contract**:
   - Every agent-facing CLI MUST support `--json` emitting a single valid JSON object to `stdout` (no extra log banners on `stdout`), keeping passing payloads compact and avoiding raw secret values.

---

## 3. Step-by-Step Extension Checklists

### A. Adding a New Pure-Rust Utility (`utils/<name>/`)
1. **Scaffold crate (`edition = "2024"`)**:
   - Define both `[lib]` and `[[bin]]` in `utils/<name>/Cargo.toml` so integration tests in `tests/` can import library functions cleanly.
   - Prefer already-cached workspace dependencies (`anyhow = "1"`, `clap = { version = "4", features = ["derive"] }`, `serde = "1"`, `serde_json = "1"`, `blake3 = "1"`, `rayon = "1"`, `windows-sys = "0.60"`, dev-dep `tempfile = "3"`).
2. **Implement safe defaults**:
   - Support `--json` + concise human output, `--dry-run` on any mutating subcommand, junction safety on file walks, and explicit `git -C <dir> -c core.quotepath=false` for Git queries.
3. **Write real isolated tests (`tests/<name>_tests.rs`)**:
   - Use `tempfile::TempDir` — never mutate the host repo or user home directory during tests.
4. **Add crate docs**:
   - Create `utils/<name>/README.md` and `utils/<name>/AGENTS.md`.
5. **Wire into monorepo docs & skills**:
   - Add the new crate to root `AGENTS.md`, root `README.md`, `docs/TOOLKIT-GUIDE.md`, and (if relevant) a 1–2 line routing pointer in the appropriate `Agent-Instructions/skills/*/SKILL.md`.
   - Do **not** register `Vibecode-QOL` or its `utils/*` inside `%USERPROFILE%\Downloads\Antigravity\library.json` (Rule 16 scope guard).
6. **Verify**:
   - `cargo clippy --manifest-path .\utils\<name>\Cargo.toml --all-targets -- -D warnings`
   - `cargo test --manifest-path .\utils\<name>\Cargo.toml`
   - Confirm `vibetest detect .` discovers `utils/<name>` and `vibetest hygiene . --json` reports `0` errors.

### B. Editing Global Rules, Skills, Hooks, or Workflow Scripts (`Agent-Instructions/`)
1. **Never edit `%USERPROFILE%\.gemini\` copies directly** — edit inside `Agent-Instructions/` (or top-level `actions/`) and sync.
2. **Adding a global workflow script (`Agent-Instructions/scripts/<name>.mjs`)**:
   - Write for **ANT 17.0** using verified `node:*` / `ant:*` built-ins (no third-party deps).
   - Add sync + backup steps to **BOTH** `Agent-Instructions/scripts/sync.mjs` AND `Agent-Instructions/scripts/sync.ps1` (deploying into `%USERPROFILE%\.gemini\config\scripts\`).
   - If the script can mutate remotes or build release EXEs, add a Rule 2 / Rule 3 guard in `Agent-Instructions/hooks/safety-guard.mjs` + test cases in `Agent-Instructions/tests/hooks_test.mjs`.
   - Add an isolated `Agent-Instructions/tests/<name>_test.mjs` using `node:assert/strict` (automatically discovered by `vibetest`).
3. **Adding or editing a hook (`Agent-Instructions/hooks/`)**:
   - Invoked via `%USERPROFILE%\.ant\bin\ant.exe`.
   - Emit **strictly one JSON object** to `stdout`; never log prose to `stdout`.
   - Fail open (`{"decision":"allow"}` or `{}`) on malformed stdin or offline local bridges so hooks never wedge the IDE.
   - Update `hooks/hooks.json`, `sync.mjs`, `sync.ps1`, and `tests/hooks_test.mjs`.
4. **Adding an action playbook (`actions/<name>.md`)**:
   - Follow the 4-phase plan-first template in `actions/README.md` (`sync.mjs` automatically copies top-level entries from `actions/` into `%USERPROFILE%\.gemini\config\actions\`).
   - Add a natural trigger route inside a relevant progressive-disclosure skill under `Agent-Instructions/skills/`.
5. **Sync & verify**:
   ```powershell
   (Get-Item .\Agent-Instructions\rules\AGENTS.md).Length   # Must be < 19,000 bytes
   ant .\Agent-Instructions\scripts\sync.mjs --dry-run
   ant .\Agent-Instructions\scripts\sync.mjs
   ant .\Agent-Instructions\tests\hooks_test.mjs
   ant .\Agent-Instructions\tests\finish_push_test.mjs
   cargo run --quiet --manifest-path .\utils\et\Cargo.toml -- sync-status --json
   ```

### C. Modifying `antigravity-launcher`, `local-bot-control-panel`, or `Discord-Antigravity-MCP`
- **`antigravity-launcher`**: Always verify BOTH default unified build AND standalone decoupled build (`cargo check --no-default-features`) alongside `cargo clippy --all-targets` and `cargo test`.
- **`local-bot-control-panel`**: Keep `src/lib.rs` cleanly embeddable by `antigravity-launcher` without assuming standalone window state.
- **`Discord-Antigravity-MCP`**:
  - Never edit live `access-policy.toml` or `discord-bot/.env` (hard-denied by `safety-guard.mjs`); edit `*.example.*` templates only.
  - Keep local HTTP bridges bound strictly to `127.0.0.1` and store MCP tokens as SHA-256 hashes only.
  - Verify both `cargo clippy --all-targets` + `cargo test` in `discord-bot/` and `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`.

---

## 4. Verified Platform & Runtime Pitfalls

| Runtime / Platform | Verified Pitfall | Required Pattern |
| :--- | :--- | :--- |
| **ANT 17.0 (Windows)** | `child_process.spawnSync(..., { cwd })` **ignores `options.cwd`** and runs in parent `process.cwd()`. | Always pass explicit directory args (`git -C <dir> ...`, `--repo <dir>`, `gh ... -R owner/repo`). |
| **ANT 17.0** | `node:test`, `ant:test`, `node:sqlite`, `ant:sqlite` are not built in; importing `ant:internal/pkg` runs the CLI. | Write tests with `node:assert/strict` in `tests/*_test.mjs`. |
| **PowerShell 5.1** | Mangles complex quotes in multiline `ant -e "..."` and `CreateProcess` `-Command` args; no `&&`/`||` operators. | Use script files (`ant script.mjs`), `-EncodedCommand` (UTF-16LE Base64) from `spawnSync`, repeatable `--bullet` flags, and `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`. |
| **Git on Windows** | `git status --porcelain` lines start with a space (`" M file"`); `.trim()` on full stdout corrupts line 0. Non-ASCII paths get octal-escaped by default. | Split lines without trimming stdout first; pass `-c core.quotepath=false`; normalize drive-letter casing on path comparisons. |
| **Windows NTFS** | Compatibility junctions (`AppData\Local\Application Data`) cause infinite recursion or access errors. | Always check `symlink_metadata` / `lstatSync` + `FILE_ATTRIBUTE_REPARSE_POINT (0x0400)` before descending or deleting. |
| **Rust `vibetest` binary** | `vibetest` uses `--help` (no `--version` flag). | Probe availability with `vibetest --help`. |

---

## 5. Pre-Finish & Shipping Verification Matrix

```powershell
# 1. Fast incremental check across touched stacks (uses release vibetest.exe when built)
.\utils\vibetest\target\release\vibetest.exe run . --changed --json

# 2. Full static hygiene sweep (secrets, personal paths, AGENTS.md cap, broken links)
.\utils\vibetest\target\release\vibetest.exe hygiene . --json

# 3. Verify ~/.gemini is 100% synced with Agent-Instructions/ + actions/
cargo run --quiet --manifest-path .\utils\et\Cargo.toml -- sync-status --json

# 4. Preview outgoing changes before writing commit title/bullets
cargo run --quiet --manifest-path .\utils\parm\Cargo.toml -- diff .

# 5. Authorized GitHub push (ONLY when explicitly requested or "work is finished")
ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" push --title "feat(scope): summary" --bullet "Concrete change" --json
```
