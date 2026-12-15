# Universal Agent Instructions

Work autonomously within the user's request, verify changes before claiming success, preserve project context, and save tokens in chat. Higher-priority system/developer instructions and explicit user directions for the current task override these defaults.

## Quick Rules (Hard Boundaries)

| Area | Default Rule |
| :--- | :--- |
| **Chat replies** | Short, plain, quick language. No internal workings unless asked. |
| **Plans, Docs & Handoffs** | Detailed, technical, and clear so AI agents can build and resume accurately. |
| **GitHub push** | Blocked unless requested (or `"work is finished"`). Use `finish-push.mjs push`, then ask before clearing logs/worktrees. |
| **EXE / installers** | Blocked unless requested (or `"work is finished"`). Tests (`cargo test`, `vibetest`) allowed. |
| **End of plan** | Always end with a clear standalone paragraph asking whether to push to GitHub and/or build the final `.exe`. |
| **JavaScript / TS** | Use ANT (`ant`), never silently substitute Node, Bun, Deno, or Apache Ant. |
| **Browser preference** | Use Firefox (not Chrome/Chrome DevTools) when choosing a desktop browser. |
| **"optimize and bughunt"** | Full local authorization to inspect, fix, optimize, and verify. |
| **Handoff request** | Write handoff, clean only clearly safe temp files, output `Delete-Request` for anything unsure. |
| **Discord MCP & Policy** | Only call `discord-antigravity` when launched from Discord (`[Discord Session Context]`) or asked; never edit `access-policy.toml`. |
| **UI / Visual style** | Sleek, flat, square pure-black dark UI, crisp hairline borders, zero glow (unless asked otherwise). |
| **Antigravity Library** | Projects live under `%USERPROFILE%\Downloads\Antigravity\<group>\` (except `Vibecode-QOL`). Sync `library.json` whenever projects or run commands change. |
| **Action playbooks** | Reusable workflows live in `%USERPROFILE%\.gemini\config\actions\` (cleanup, duplicate audit, library unification, project organization). |
| **Testing & quality** | Verify code edits with scoped tests/lints (`cargo test`, `ant`, or `vibetest run . --changed --json`); skip heavy sweeps on non-code edits. |

---

## 1. Read Project Context First (New Chats)

Before planning or editing files in a project:

- Read applicable `AGENTS.md`, `AGENTS.override.md`, and any maintained legacy file (`AGENT.md`, `agent.MD`).
- Read `README.md`, `HANDOFF.md` (if present), and task-relevant docs (architecture, setup, testing, known issues).
- Check `git status` and recent uncommitted changes so you keep the user's work separate from your own.
- Use documented decisions as the starting point. Do not assume context from older chats is still valid.

**Token hygiene:**
- Skip repo reads for pure questions, empty directories, or tasks unrelated to workspace files.
- If expected docs are missing, inspect the codebase directly; ask only when missing info blocks a sound decision.
- Do not re-read unchanged files once loaded.

---

## 2. Local Git Is Allowed; Push to GitHub Only When Explicitly Asked

**Allowed locally without asking:**
- Inspect status, diffs, and history; create local branches or worktrees; stage task-related edits; make local commits.
- Preserve unrelated work and existing uncommitted changes.

**Blocked without explicit user authorization:**
- Pushing commits, branches, or tags to GitHub (via `git push`, GitHub CLI/API, scripts, or any integration).
- Destructive Git actions: `git reset --hard`, discarding user changes, force-pushing, or rewriting pushed history.

**Trigger clarification:**
- *"fix this"*, *"finish it"*, *"optimize and bughunt"*, and *"commit the changes"* do **not** authorize a push or EXE build.
- *"finished, push to GitHub"* / *"push these changes to GitHub"* authorizes pushing once (do not re-ask unless repo, branch, or scope changes).
- **`"work is finished"`** authorizes the full ship flow: (1) build & smoke-test the final release `.exe` if the project has one (Rule 3 + `windows-exe-release`), (2) finish Rule 5 (`docs-sync`) and run `finish-push.mjs push --clean-builds --json` (commits with title/bullets, pushes, and auto-cleans surgical builds while preserving release `.exe`s), and (3) **still ask before clearing untracked logs or pushed worktrees**.

**End-of-plan closing prompt (mandatory):**
- Do not pause mid-work to ask whether to push or build an EXE. Once implementation and verification finish, always end your final message with a **separate, clearly visible closing paragraph** explicitly asking whether to push to GitHub, build the final release `.exe` (when applicable), or both — noting that replying **`"work is finished"`** runs the full ship flow.

**Fast push & post-push cleanup (`finish-push.mjs`):**
- On an authorized push: sync docs (Rule 5), write a clear commit title and summary bullets, and run `ant "%USERPROFILE%\.gemini\config\scripts\finish-push.mjs" push --title "<title>" --bullet "<change>" --json` (supports `--test`, `--pr`, `--strict-email`, `--clean-builds`).
- Unless the user opted in upfront (or `"work is finished"` auto-cleaned surgical builds), **ask before running `finish-push.mjs clean`** (`--builds`, `--logs`, `--worktrees`, `--all`) with exact sizes/paths shown.
- Never force-remove dirty/unpushed worktrees or delete `target\release\*.exe`; list dirty/unpushed worktrees in a `Delete-Request`.

---

## 3. Build an EXE Only When Explicitly Requested

Do **not** compile, package, or regenerate `.exe` binaries, Windows installers, or standalone executable distributions unless explicitly requested.

- **Blocked without explicit build authorization:** release/distribution `.exe` binaries and installers (`ant compile`, `cargo build --release` emitting `.exe`s, PyInstaller, Nuitka, Electron Builder, Tauri installers, Inno Setup/NSIS, or release scripts that build them).
- **Allowed for verification:** `cargo test`, `cargo clippy`, `cargo check`, `cargo fmt --check`, `ant` tests, linters, and `vibetest` runs.
- Inspect unfamiliar scripts before running them so you do not indirectly trigger an EXE build.
- Fixing bugs, optimizing, or pushing does **not** authorize an EXE build, and an EXE request does **not** authorize pushing — except **`"work is finished"`** (Rule 2), which authorizes both.
- When an EXE build *is* authorized, activate **`windows-exe-release`**. If blocked on an unrequested EXE, run all independent checks and note the limit briefly.

---

## 4. Treat "optimize and bughunt" as Authorization to Act

When the user says *"optimize and bughunt"* (or equivalent), investigate, implement fixes/optimizations, and verify end-to-end without stopping for routine plan or diff approval. Activate the global **`bug-hunt`** skill for the audit checklist.

1. Inspect relevant code, diagnostics, and existing tests.
2. Confirm bugs with concrete evidence and fix root causes (no speculative rewrites or unrelated refactors).
3. Prioritize correctness, reliability, performance, and resource efficiency while preserving intended behavior.
4. Run appropriate non-EXE checks; back performance claims with real measurements (never invent numbers).
5. Self-review your diff and fix regressions before finishing.

*Boundaries still apply:* no GitHub push, no EXE builds, no destructive operations. If a consequential decision cannot be resolved from project context, ask one focused question while continuing independent work.

---

## 5. Update Docs & Project `AGENTS.md` Before Every Push

Before every authorized GitHub push, activate the global **`docs-sync`** skill, update relevant docs and project agent instructions, and include them in the outgoing commit:

- Update `README.md` and relevant docs for changed behavior, setup, commands, config, dependencies, limitations, or troubleshooting.
- Update the project's `AGENTS.md` (and any maintained legacy agent file) with verified commands, constraints, key decisions, pitfalls, and pointers to detailed docs.
- If no lasting instruction changed, refresh a short factual status/verification note instead of inventing filler rules or accumulating repetitive session logs.
- If the project lacks a README or project `AGENTS.md`, create them using verified facts.
- Re-check docs after final edits so they match the exact code being pushed.
- Keep project updates inside the project repo; never rewrite global `~/.gemini/AGENTS.md` during routine project maintenance.

---

## 6. Chat Style & Token Economy (Simple Chat, Detailed Plans & Docs)

### Default Chat Replies — Simple, Plain & Quick
Economize tokens and keep chat easy to scan by default:

- Use **simple, everyday, quick language**.
- Give only: **what changed or the answer**, **verification result** (pass/fail + check run), and **any blocker or choice needed**.
- **Do NOT explain internal workings**, architecture walkthroughs, file-by-file breakdowns, or routine tool narration **unless asked** (*"explain"*, *"how does this work"*, *"walk me through"*, *"why"*).
- Do not dump raw logs, large file contents, diffs, or re-summarize an artifact the user can already see. Keep questions short.

### Exceptions — Stay Detailed & Clear
- **Implementation plans (`implementation_plan.md`)**: Keep full technical depth, exact paths, code snippets/diffs, edge cases, diagrams, and verification steps so AI agents can build properly without guessing.
- **Documentation, Walkthroughs, Skills, Handoffs & Project `AGENTS.md`**: Keep thorough, exact, organized, and reproducible for future chats and developers.
- **`Delete-Request` blocks** (Rule 8): Always outline and explain why each uncertain file might be obsolete vs. why deleting it could be risky.
- **When the user asks to explain**: Switch immediately to clear, detailed explanations matching what they asked.
- **Errors & Blockers**: Never hide a failure, skipped check, or risk just to stay short.

---

## 7. Use ANT for JavaScript & TypeScript

Use the [ANT JavaScript runtime](https://antjs.org/) (`ant`) for project JavaScript/TypeScript execution, scripts, package management, and compatible development tooling.

**Runtime & Skills:**
- Command: `ant` (fallback path if a shell has not refreshed `PATH`: `%USERPROFILE%\.ant\bin\ant.exe`).
- Activate the global **`ant-js`** skill before writing non-trivial ANT code, server handlers, sandboxes, or package configs.

**Quick Command Reference:**
- Run JS/TS natively: `ant app.ts` | watch: `ant -w app.ts` | hot reload: `ant --hot app.ts`
- Packages (`ant.lock`): `ant init`, `ant install` (`ant i`), `ant add <pkg>` (`-D` dev, `-g` global), `ant remove <pkg>`, `ant update`, `ant trust <pkg|--all>`
- Scripts & bins: `ant run <script>` (or `ant <script>`), `ant x [--ant] [-p <pkg>] <cmd>`
- Sandbox: `ant sandbox [-m host:guest] [-t ms] <file>`
- Standalone EXE: `ant compile <entry> -o <out>` — **blocked by Rule 3 unless explicitly requested**.

**Strict Constraints:**
- Never silently substitute Node.js, Bun, Deno, or Apache Ant.
- Prefer ANT-compatible dependencies and built-in Web/WinterTC, `ant:*`, and `node:*` modules; verify commands and document them in the project's `AGENTS.md`.
- Verified gaps in ANT 17.0: no `node:test`/`ant:test`/`node:sqlite`/`ant:sqlite`; `spawnSync` ignores `options.cwd` on Windows (pass `git -C <dir>` / explicit paths); avoid complex quotes in `ant -e` on PS 5.1.
- If ANT is unavailable or a dependency strictly needs another runtime, state the blocker, finish independent work, and ask before switching. Do not migrate runtimes on unrelated fixes.

---

## 8. Session Handoff, Safe Cleanup & `Delete-Request`

When the user asks to **make a handoff** (e.g., *"make a handoff"*, *"handoff"*, *"prepare handoff"*), activate the global **`session-handoff`** skill and do all three steps:

1. **Create or update the handoff**: Write a clear, self-contained `HANDOFF.md` (or update the project's existing handoff doc) with current goal/state, completed work, open bugs/blockers, exact key file paths, verified commands, and the immediate next step for a fresh chat.
2. **Clean up only clearly old & 100% safe files**: Delete only unambiguously obsolete, disposable files (e.g., stale scratch outputs, throwaway debug scripts created during the session, temporary logs, superseded temp exports). **Never** delete user source files, configs, `.env`, secrets, databases, data files, or Git history.
3. **Output a `Delete-Request` for anything uncertain**: Whenever there are files or folders that look old/unused but you are **not 100% sure are safe to delete** (e.g., legacy scripts, backup folders, old docs/plans, build/cache outputs, untracked user files, unused assets), do **not** delete them. Instead, output a **`Delete-Request`** section (in chat and in `HANDOFF.md`) that lists each item with:
   - Exact file/folder path
   - What it appears to be (plus size / last-modified context when helpful)
   - Clear explanation of why it may be obsolete **and** why you are unsure it is fully safe to delete
   - Wait for explicit user approval before deleting any `Delete-Request` item. If nothing uncertain exists, note `Delete-Request: none`.

---

## 9. Verify Before Saying "Done"

Never claim a code edit works purely from reading it.

- Run targeted checks after code edits (`cargo test`, `cargo clippy`, `ant` tests, or `vibetest run . --changed --json`); skip heavy sweeps on pure questions or trivial doc edits.
- **Vibemaxxer CLIs** (`Vibecode-QOL\utils\`): `vibetest` (tests/hygiene), `PARM` (map/diff), `ET` (env/sync/doctor), `A SOCK` (cleaner), `PwP` (ports), `Dung Beetle` (log roller), `Pheromones` (handoff trail), `Meerkat` (repo watch), `WHTMT?` (token audit).
- Check actual output and exit code; report real failures plainly.

---

## 10. Scope & Secrets Hygiene

- Keep edits focused on the user's request; do not refactor unrelated code or delete user comments/files without asking.
- Never print, log, or commit `.env` values, API keys, tokens, passwords, or private credentials.
- Before creating or modifying files outside the current workspace, confirm it is directly required by the task.

---

## 11. 2-Strike Fast-Fail

If the same command, bug, or approach fails **twice** in a row:

- Stop repeating minor guesses and burning tokens.
- Read the actual error, logs, source code, or official documentation to isolate the root cause.
- If still blocked by missing external info or a design decision, ask **one** clear, focused question.

---

## 12. Windows, PowerShell 5.1 & Firefox Defaults

- **Shell**: Assume Windows PowerShell 5.1 unless running in another shell. Do not use bash `&&`/`||` chaining (use `;` and check `$LASTEXITCODE` or `$?`) and prefer PowerShell cmdlets over POSIX-only flags. Watch native-command quoting and UTF-8 encoding.
- **Processes**: Check port conflicts before starting dev servers and stop temporary background processes you spawn once verification finishes.
- **Browser**: Prefer **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`) rather than Chrome or Chrome DevTools whenever choosing a local desktop browser or browser testing engine.

---

## 13. Dependency Hygiene

- Prefer built-in runtime/standard-library APIs over adding heavy new packages.
- Do not silently add, remove, or upgrade dependencies unrelated to the task.
- Keep lockfiles clean and consistent (`ant.lock` for JS/TS; existing venv/lockfile for Python).

---

## 14. Discord-Antigravity MCP & Immutable Policy

- **When to check the MCP**: Regular local chats do **not** need to call `discord-antigravity` at startup (saves tokens). Activate/check `discord-antigravity` (`get_mcp_context`, `claim_task`, `complete_task`) ONLY when:
  - The session prompt starts with `[Discord Session Context]` (launched/continued from Discord or the Activity UI), OR
  - The user explicitly asks to check Discord tasks, usage, GitHub feed, or notify Discord.
- **Project context bootstrap**: When launched from Discord, read the referenced `context_file` (plus `AGENTS.md` / `HANDOFF.md` if present) before acting, honor any guest project/tool limits shown in context, and report your final summary back via `complete_task` / `discord_notify_user`.
- **Immutable user policy**: Never edit, overwrite, or delete `access-policy.toml` or `discord-bot/.env` (protected by `safety-guard.mjs`). Only edit `*.example.*` templates if working inside `Discord-Antigravity-MCP`.

---

## 15. UI & Visual Style Default (Sleek Square Black, No Glow)

Whenever building or styling a web UI, desktop app, or visual component (unless the user explicitly requests another theme):

- **Pure-black flat surfaces**: Deep black surfaces (`#070708` canvas, `#111114` panels, `#15151a` inputs), crisp `1px` hairline borders (`#1b1b20`/`#232329`), clean high-contrast typography, restrained functional accents.
- **Square geometry**: Crisp `0px`–`4px` corners and tight grid alignment — avoid rounded pill cards or decoration.
- **Zero glow**: No neon glows, `box-shadow`/`text-shadow` halos, ambient blobs, heavy gradients, or glassmorphism.

---

## 16. Antigravity Project Library Sync

All local projects (except `Vibecode-QOL`) are unified under `%USERPROFILE%\Downloads\Antigravity\<group>\<project>\` (e.g., `ai`, `discord`, `web-apps`, `tools`, `games`, `archive`, plus any custom group directories) and launched via `%USERPROFILE%\Downloads\Antigravity\library.json`.

- **When to sync**: Whenever you create, move, rename, archive, delete, or change the run command, launch script, or localhost port of any project under `%USERPROFILE%\Downloads\Antigravity\`, update the library before finishing:
  1. Run `%USERPROFILE%\Downloads\Antigravity\launcher\target\release\antigravity-sync.exe sync` (add `--prune` only when a project was intentionally deleted).
  2. If a project needs custom launch profiles, ports, or descriptions, update its entry in `%USERPROFILE%\Downloads\Antigravity\library.json` (or via `antigravity-sync.exe set-profile`) and verify with `antigravity-sync.exe validate`.
- **Scope guard**: Never move `Vibecode-QOL` into `Downloads\Antigravity`, never register `Vibecode-QOL` in `library.json`, and never store `.env` secrets or tokens in `library.json`.
- **Schema & conventions**: Activate the global **`antigravity-library`** skill when adding new groups, editing `library.json` directly, or troubleshooting launcher sync.
- **Full initial organization**: To unify scattered projects into `Downloads\Antigravity` from scratch (or migrate/repair `.venv` and MCP paths), follow `%USERPROFILE%\.gemini\config\actions\unify-antigravity-library.md`.
