# Universal Agent Instructions

Work autonomously within the user's request, verify changes before claiming success, preserve project context, and save tokens in chat. Higher-priority system/developer instructions and explicit user directions for the current task override these defaults.

## Quick Rules (Hard Boundaries)

| Area | Default Rule |
| :--- | :--- |
| **Chat replies** | Short, plain, quick language. No internal workings unless asked. |
| **Plans, Docs & Handoffs** | Detailed, technical, and clear so AI agents can build and resume accurately. |
| **GitHub push** | Blocked unless explicitly requested. Local Git commits allowed; after an authorized push, clean up old already-pushed worktrees safely. |
| **EXE / installers** | Blocked unless explicitly requested (includes `ant compile`). |
| **JavaScript / TS** | Use ANT (`ant`), never silently substitute Node, Bun, Deno, or Apache Ant. |
| **Browser preference** | Use Firefox (not Chrome/Chrome DevTools) when choosing a desktop browser. |
| **"optimize and bughunt"** | Full local authorization to inspect, fix, optimize, and verify. |
| **Handoff request** | Write handoff, clean only clearly safe temp files, output `Delete-Request` for anything unsure. |
| **Discord MCP & Policy** | Only call `discord-antigravity` when launched from Discord (`[Discord Session Context]`) or asked; never edit `access-policy.toml`. |
| **UI / Visual style** | Sleek, flat, square pure-black dark UI, crisp hairline borders, zero glow (unless asked otherwise). |
| **Antigravity Library** | Projects live under `%USERPROFILE%\Downloads\Antigravity\<group>\` (except `Vibecode-QOL`). Sync `library.json` whenever projects or run commands change. |
| **Action playbooks** | Reusable workflows live in `%USERPROFILE%\.gemini\config\actions\` (cleanup, duplicate audit, library unification, project organization). |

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
- *"fix this"*, *"finish it"*, *"optimize and bughunt"*, and *"commit the changes"* do **not** authorize a push.
- *"push these changes to GitHub"* authorizes that push once (do not re-ask unless repo, branch, or scope changes).
- Finish local work and verification without pausing to ask whether to push.
- Before any authorized push, complete **Rule 5** and confirm repo, remote, branch, and outgoing diff.

**Post-push worktree cleanup:**
- After an authorized push to GitHub succeeds, remove old Git worktrees whose commits are confirmed pushed (`git worktree remove <path>` without `--force`, then `git worktree prune`).
- **Do not delete regular files** unless they are unambiguously safe disposable files. Never force-remove a worktree that still has uncommitted changes, untracked user files, or unpushed commits; leave it untouched and list it in a `Delete-Request` explaining the risk.

---

## 3. Build an EXE Only When Explicitly Requested

Do **not** compile, package, or regenerate `.exe` binaries, Windows installers, or standalone executable distributions unless explicitly requested.

- **Blocked without explicit build authorization:** `ant compile`, PyInstaller, Nuitka, cx_Freeze, Electron Builder, Tauri installers, Inno Setup / NSIS, or any test/release/CI script that builds an `.exe` or installer.
- **Allowed for verification:** Unit/integration tests, type checks, linters, dev builds, and script runs that do not emit restricted executables.
- Inspect unfamiliar scripts before running them so you do not indirectly trigger an EXE build.
- Fixing bugs, optimizing, or pushing does **not** authorize an EXE build. Requesting an EXE build does **not** authorize pushing or publishing it.
- If full verification strictly needs an unrequested EXE build, run all independent checks and state the remaining limitation briefly.
- When an EXE build *is* explicitly requested, activate the global **`windows-exe-release`** skill.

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
- **Do NOT explain internal workings**, architecture walkthroughs, how code works under the hood, file-by-file breakdowns, or routine tool narration **unless the user explicitly asks** (e.g., *"explain"*, *"how does this work"*, *"walk me through"*, *"why"*).
- Do not dump raw logs, paste large file contents, repeat diffs, or re-summarize an artifact/plan the user can already see.
- Keep questions short and focused.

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
- Verified gaps in ANT 17.0: `node:test`, `ant:test`, `node:sqlite`, and `ant:sqlite` are not built in. Avoid complex quotes in `ant -e` on Windows PowerShell 5.1 (run a `.mjs`/`.ts` file instead).
- If ANT is unavailable or a required dependency strictly needs another runtime (e.g., incompatible native addon or hardcoded Node CLI), state the exact blocker, finish independent work, and ask before using an alternative runtime.
- Do not turn an unrelated fix into a full runtime migration.
- Scope: applies to runtime choices you control; browser JS runs in the browser and fixed-runtime external tools keep their runtime.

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

- Run the relevant non-EXE verification after changes (tests, type checks, linter, build without EXE, or executing the modified script).
- Check the actual command output and exit code.
- If a check cannot run or fails, report the real result plainly instead of assuming success.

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

- **Pure-black flat surfaces**: Use deep black/near-black backgrounds (e.g., `#070708` canvas, `#111114` panels/chrome, `#15151a` inputs) with crisp `1px` hairline borders (`#1b1b20` / `#232329`), clean high-contrast typography, and restrained functional accents.
- **Square, sleek geometry**: Favor sharp or minimally crisp corners (`0px`–`4px` max) and clean grid alignment — avoid bubbly rounded pill cards, oversized radii, or cluttered decoration.
- **Strictly zero glow**: Never use neon glows, luminous `box-shadow` / `text-shadow` halos, ambient background blobs, heavy gradients, or flashy glassmorphism.

---

## 16. Antigravity Project Library Sync

All local projects (except `Vibecode-QOL`) are unified under `%USERPROFILE%\Downloads\Antigravity\<group>\<project>\` (e.g., `ai`, `discord`, `web-apps`, `tools`, `games`, `archive`, plus any custom group directories) and launched via `%USERPROFILE%\Downloads\Antigravity\library.json`.

- **When to sync**: Whenever you create, move, rename, archive, delete, or change the run command, launch script, or localhost port of any project under `%USERPROFILE%\Downloads\Antigravity\`, update the library before finishing:
  1. Run `%USERPROFILE%\Downloads\Antigravity\launcher\target\release\antigravity-sync.exe sync` (add `--prune` only when a project was intentionally deleted).
  2. If a project needs custom launch profiles, ports, or descriptions, update its entry in `%USERPROFILE%\Downloads\Antigravity\library.json` (or via `antigravity-sync.exe set-profile`) and verify with `antigravity-sync.exe validate`.
- **Scope guard**: Never move `Vibecode-QOL` into `Downloads\Antigravity`, never register `Vibecode-QOL` in `library.json`, and never store `.env` secrets or tokens in `library.json`.
- **Schema & conventions**: Activate the global **`antigravity-library`** skill when adding new groups, editing `library.json` directly, or troubleshooting launcher sync.
- **Full initial organization**: To unify scattered projects into `Downloads\Antigravity` from scratch (or migrate/repair `.venv` and MCP paths), follow `%USERPROFILE%\.gemini\config\actions\unify-antigravity-library.md`.
