# Vibemaxxer Toolkit Guide (For AI Agents Modifying Vibemaxxer)

Architectural blueprint and maintenance manual for AI agents modifying, debugging, or extending **Vibemaxxer** (`Vibecode-QOL`).

> Only **using** Vibemaxxer CLIs on another project? Read [docs/USING-VIBEMAXXER.md](./USING-VIBEMAXXER.md) instead.

---

## 1. Component Architecture & Ownership Map

Vibemaxxer is organized into **5 top-level areas** comprising **12 maintained components** (down from 16 after consolidating 9 CLIs into 4 cohesive crates):

| # | Component Path | Runtime / Stack | Binary / Entrypoint | Role |
| :-: | :--- | :--- | :--- | :--- |
| 1 | `Agent-Instructions/` | Markdown + ANT 17.0 (`.mjs`) + PS 5.1 | `scripts/sync.mjs`, `scripts/finish-push.mjs`, `hooks/*.mjs` | Source of truth synced to `%USERPROFILE%\.gemini\` (16 rules, 11 skills [10 stable + 1 WIP], 2 hooks, global push script) |
| 2 | `actions/` | Markdown playbooks | `actions/*.md` | 4 plan-first playbooks synced per-entry to `%USERPROFILE%\.gemini\config\actions\` |
| 3 | `scripts/install-tools.mjs` | ANT 17.0 (`.mjs`) | `scripts/install-tools.mjs` | Deploys built CLIs + `finish-push.cmd` into `%USERPROFILE%\.vibemaxxer\bin\`, manages User `PATH`, and cleans retired legacy `.exe`s |
| 4 | `Discord-Antigravity-MCP/` | Rust + ANT TypeScript | `discord-bot/` + `mcp/src/index.ts` | Remote Discord bot, SQLite state, GitHub watcher, embedded dark Web UI/Activity, stdio MCP server |
| 5 | `utils/tesla/` | Rust 2024 CLI | `tesla` | **Tesla**: universal multi-stack test runner, static hygiene scanner, Rule 3 guard, Job Object timeouts & log compactor (`run`/`detect`/`hygiene`/`init`/`roll`/`log-stats`) |
| 6 | `utils/radiant/` | Rust 2024 CLI (`rayon`) | `radiant` | **Radiant**: budget-capped repo mapper, Git diff summary, parallel multi-repo sentinel & Rule 8 handoff trail (`map`/`diff`/`watch`/`trail`) |
| 7 | `utils/pharos/` | Rust 2024 CLI (`blake3`) | `pharos` | **Pharos**: 100% read-only `.env` key diff, `~/.gemini` BLAKE3 sync-drift check, toolchain/MCP/`.venv` doctor & Antigravity token auditor (`env`/`sync-status`/`doctor`/`tokens`) |
| 8 | `utils/magnetar/` | Rust 2024 CLI (`rayon`, Win32) | `magnetar` | **Magnetar**: parallel junction-safe surgical disk/cache/`~/.gemini` cleaner & native Win32 listening-port / safe process-tree killer (`audit`/`clean`/`ports`) |
| 9 | `utils/antigravity-launcher/` | Rust 2024 (`egui`/`eframe`) | `antigravity-library`, `antigravity-sync` | Unified pure-black project launcher GUI (`LIBRARY \| BOT PANEL`) & `library.json` sync CLI |
| 10 | `utils/czkawka-lite/` | Rust 2024 (`egui` + `blake3`) | `czkawka-lite`, `czkawka-lite-cli` | Cut-down MIT Czkawka duplicate/empty/`.bak` GUI + strictly read-only agent CLI |
| 11 | `utils/local-bot-control-panel/` | Rust 2024 (`egui` lib + bin) | `local-bot-panel` + `local_bot_control_panel` lib | Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord bot panel (also embedded in `antigravity-launcher`) |
| 12 | `claude/` | ANT 17.0 (`.mjs`) + Markdown | `scripts/sync-claude.mjs`, `hooks/claude-hook-adapter.mjs` | Claude Code adapter: deploys the same rules, skills, hooks and actions to `%USERPROFILE%\.claude\` |

### How Components Interlock

```mermaid
flowchart LR
    AI["Agent-Instructions/ + actions/"] -- "sync.mjs" --> GEM["~/.gemini/"]
    AI -- "claude/scripts/sync-claude.mjs" --> CL["~/.claude/"]
    PH["utils/pharos"] -- "BLAKE3 sync-status & tokens" --> GEM
    FP["finish-push.mjs"] -- "hygiene & --test" --> TE["utils/tesla"]
    RD["utils/radiant"] -- "path crate (ports)" --> MG["utils/magnetar"]
    AL["utils/antigravity-launcher"] -- "feature: bot-panel" --> LB["utils/local-bot-control-panel"]
    INS["scripts/install-tools.mjs"] -- "deploys built release EXEs" --> BIN["~/.vibemaxxer/bin/"]
```

- `Agent-Instructions/scripts/sync.mjs` (and `sync.ps1`) deploys `rules/AGENTS.md`, `skills/*`, `hooks/*`, `scripts/finish-push.mjs`, and `../actions/*` into `%USERPROFILE%\.gemini\`.
- `utils/pharos/` (`pharos sync-status --json`) BLAKE3-verifies `%USERPROFILE%\.gemini\` against the repo; `pharos doctor` probes `tesla` (with legacy `vibetest` fallback); `pharos tokens` audits true per-turn prompt overhead vs. lazy cached MCP schemas.
- `Agent-Instructions/scripts/finish-push.mjs` invokes prebuilt `utils/tesla/target/release/tesla.exe` (falling back to `debug` / `PATH` / legacy `vibetest`) for `hygiene` and `--test` (`run --changed --json`).
- `utils/radiant/` depends on `utils/magnetar/` directly as a path crate (`magnetar = { path = "../magnetar" }`) for zero-subprocess Win32 listening-port detection in `radiant trail`.
- `utils/magnetar/` and `utils/pharos/` and `utils/radiant/` all support both canonical `antigravity-launcher` `library.json` (`entries` + `settings.root_dir` + `relative_path`) and legacy `projects` (`path`) fixtures.
- `scripts/install-tools.mjs` deploys already-built release CLIs + `finish-push.cmd` shim into `%USERPROFILE%\.vibemaxxer\bin\`, cleans retired legacy EXEs (`vibetest.exe`, `parm.exe`, `meerkat.exe`, `pheromones.exe`, `et.exe`, `whtmt.exe`, `a-sock.exe`, `pwp.exe`, `dung-beetle.exe`), and NEVER runs `cargo build --release` unless `--build` is explicitly passed (guarded by `safety-guard.mjs`).
- `utils/antigravity-launcher/` embeds `utils/local-bot-control-panel/` behind the default `bot-panel` feature and MUST stay buildable decoupled via `cargo check --no-default-features`.
- `utils/tesla/` auto-discovers every crate under `utils/*/` (`max_depth = 3`) and every `*_test.mjs` / `*.test.mjs` under `Agent-Instructions/tests/`. Keep each crate under `utils/` standalone (not a root Cargo workspace) so `tesla run . --changed --json` tests only touched crates without triggering heavy `egui` rebuilds.

---

## 2. Non-Negotiable Engineering Invariants

Every change to Vibemaxxer must uphold these invariants (enforced automatically by `tesla hygiene` and `safety-guard.mjs`):

1. **Zero Personal Info or Secrets in Tracked Files**:
   - Never commit Windows usernames (`C:\Users\<real_user>\`), personal emails, Discord IDs, tokens, `.env`, or live `access-policy.toml` / `bot-panel-config.json`.
   - Use `%USERPROFILE%`, `~`, `os.homedir()`, `std::env::var_os("USERPROFILE")`, or approved synthetic placeholders (`YOUR_USER`, `testuser`, `default`, `192.0.2.x`).
   - Keep repo Git author set to GitHub noreply (`git config user.email "Whomper-Comper@users.noreply.github.com"`).
2. **Global & Workspace Token Budgets**:
   - Antigravity hard cap for `Agent-Instructions/rules/AGENTS.md`: `24,000` B (`tesla hygiene` warns at `19,000` B; keep target `< 10,000` B by delegating manuals/examples to `skills/*/SKILL.md` and `docs/`).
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
   - Pass `CREATE_NO_WINDOW` (`0x0800_0000`) on child `Command` spawns on Windows.
   - Use Windows Job Objects (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) for managed child process trees (`antigravity-launcher`, `local-bot-control-panel`, `tesla`).
7. **Token-Efficient CLI Contract**:
   - Every agent-facing CLI MUST emit a single **compact** JSON object/array on `stdout` for `--json` (optional `--pretty` when human readability is helpful), keep passing outputs minimal, enforce line/width budgets on text outputs, and never leak secrets.

---

## 3. Extension Checklists

### A. Extending One of the 4 CLI Crates (Preferred Over Adding a New Crate)
Before creating a brand-new crate under `utils/`, place new subcommands inside the matching domain crate:
- **Testing, linting, hygiene, log analysis** → `utils/tesla/`
- **Repo mapping, Git diffs, multi-repo status, handoffs** → `utils/radiant/`
- **Read-only `.env`, sync-drift, toolchains, MCP/`.venv` doctor, token audits** → `utils/pharos/`
- **Mutating Windows housekeeping, disk cleanup, Win32 ports/processes** → `utils/magnetar/`

When adding a subcommand or (if genuinely distinct) a new `edition = "2024"` crate:
1. Reuse already-cached deps (`anyhow`, `clap`, `serde`, `serde_json`, `blake3`, `rayon`, `toml`, `windows-sys`, dev `tempfile`).
2. Keep `[lib]` + `[[bin]]`, support compact `--json`, add `--dry-run` on any mutating path, skip NTFS junctions, and use `git -C <dir> -c core.quotepath=false`.
3. Write isolated tests using `tempfile::TempDir` (never mutate host repo or user home).
4. Update crate `README.md` + `AGENTS.md`, `docs/USING-VIBEMAXXER.md`, `docs/TOOLKIT-GUIDE.md`, root `README.md` / `AGENTS.md`, and `scripts/install-tools.mjs` (if a new binary was added).
5. Verify with `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `tesla hygiene . --json`.

### B. Editing Global Rules, Skills, Hooks, Scripts, or Actions (`Agent-Instructions/` & `actions/`)
1. **Never edit `%USERPROFILE%\.gemini\` directly** — edit inside `Agent-Instructions/` or `actions/` and sync.
2. **Global scripts (`Agent-Instructions/scripts/*.mjs`)**: Write for ANT 17.0 using built-ins only; wire into BOTH `sync.mjs` and `sync.ps1`; guard mutating flags in `hooks/safety-guard.mjs` + `tests/hooks_test.mjs`; add `tests/<name>_test.mjs` using `node:assert/strict`.
3. **Hooks (`Agent-Instructions/hooks/`)**: Invoked via `%USERPROFILE%\.ant\bin\ant.exe`; emit strictly one JSON object to `stdout`; fail open (`{"decision":"allow"}` / `{}`) on malformed stdin or offline bridges; update `hooks.json`, `sync.mjs`, `sync.ps1`, and `tests/hooks_test.mjs`.
4. **Actions (`actions/*.md`)**: Follow the 4-phase plan-first template in `actions/README.md` and route via a progressive-disclosure skill.
5. **Sync & verify**:
   ```powershell
   ant .\Agent-Instructions\scripts\sync.mjs --dry-run
   ant .\Agent-Instructions\scripts\sync.mjs
   ant .\Agent-Instructions\tests\hooks_test.mjs
   ant .\Agent-Instructions\tests\finish_push_test.mjs
   ant .\Agent-Instructions\tests\installer_test.mjs
   cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- sync-status --json
   cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- tokens .
   ```

### C. Modifying GUI Crates or `Discord-Antigravity-MCP`
- **`antigravity-launcher`**: Verify default build, `cargo check --no-default-features`, `cargo clippy --all-targets`, and `cargo test`.
- **`local-bot-control-panel`**: Keep `src/lib.rs` cleanly embeddable by `antigravity-launcher`.
- **`czkawka-lite`**: Preserve MIT attribution, read-only guarantee on `czkawka-lite-cli`, and compact `--json` output.
- **`Discord-Antigravity-MCP`**: Never edit live `access-policy.toml` or `discord-bot/.env` (edit `*.example.*` only); keep HTTP bridges bound to `127.0.0.1` and tokens SHA-256 hashed; verify `discord-bot` (`clippy` + `test`) and `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`.

---

## 4. Verified Platform & Runtime Pitfalls

| Runtime / Platform | Verified Pitfall | Required Pattern |
| :--- | :--- | :--- |
| **ANT 17.0 (Windows)** | `child_process.spawnSync(..., { cwd })` **ignores `options.cwd`** and runs in parent `process.cwd()`. | Always pass explicit directory args (`git -C <dir>`, `--repo <dir>`, `gh ... -R owner/repo`). |
| **ANT (Windows)** | `fileURLToPath(import.meta.url)` returns `/C:/...`; `path.resolve` turns it into `C:\C:\...`, so entry-point checks silently fail. | Use `import.meta.filename` or `process.argv[1]`. |
| **ANT 17.0** | No built-in `node:test`, `ant:test`, `node:sqlite`, `ant:sqlite`; importing `ant:internal/pkg` runs the CLI. | Write tests with `node:assert/strict` in `tests/*_test.mjs`. |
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

# 3. Verify ~/.gemini sync & per-turn token footprint
cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- sync-status --json
cargo run --quiet --manifest-path .\utils\pharos\Cargo.toml -- tokens .

# 4. Preview outgoing diff before writing commit title/bullets
cargo run --quiet --manifest-path .\utils\radiant\Cargo.toml -- diff .

# 5. Authorized GitHub push (ONLY when explicitly requested or "work is finished")
ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" push --title "feat(scope): summary" --bullet "Concrete change" --json
```
