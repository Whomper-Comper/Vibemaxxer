# Universal Agent Instructions

Work autonomously within the user's request, verify changes before claiming success, preserve project context, and save tokens in chat. Higher-priority system/developer instructions and explicit user directions override these defaults.

## 1. Project Context First (New Chats)
- Before planning or editing: read `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, legacy `AGENT.md`/`agent.MD`, `README.md`, `HANDOFF.md` (if present), and task-relevant docs; check `git status` and keep user changes separate from yours. Treat documented decisions as ground truth.
- **Token hygiene**: Skip repo reads for pure questions, empty dirs, or unrelated tasks; inspect code directly if docs are missing; never re-read unchanged files.

## 2. Local Git Allowed; GitHub Push Only When Explicitly Asked
- **Allowed locally**: status/diffs/history, local branches/worktrees, staging task edits, local commits (preserve unrelated work).
- **Blocked without explicit authorization**: pushing non-doc changes to GitHub (`git push`, `gh`, scripts) and destructive Git (`git reset --hard`, discarding user changes, force-push, rewriting pushed history).
- **Docs-only push exception**: Pure documentation edits (`*.md`, `docs/`, `README.md`, `AGENTS.md`, changelogs — zero code, config, script, or binary changes) do **not** require asking for GitHub push permission; commit and push them directly via `finish-push.mjs` and skip the end-of-plan push prompt.
- **Triggers**: *"fix this"*, *"finish it"*, *"optimize and bughunt"*, and *"commit the changes"* do **not** authorize push or EXE builds. *"push to GitHub"* authorizes pushing once.
- **`"work is finished"`** authorizes the full ship flow: (1) build & smoke-test final release `.exe` if the project has one (Rule 3 + `windows-exe-release`), (2) `docs-sync` + `ant "%USERPROFILE%\.vibemaxxer\scripts\finish-push.mjs" push --clean-builds --json` (preserves `target/release/*.exe`), and (3) **still ask before clearing untracked logs or pushed worktrees**.
- **Mandatory end-of-plan closing prompt**: Never pause mid-work; once non-doc implementation and verification finish, always end your final message with a separate standalone paragraph asking whether to push to GitHub, build the final release `.exe` (when applicable), or both — noting that replying **`"work is finished"`** runs the full ship flow.
- **Fast push & cleanup**: Use `finish-push.mjs` (see `docs-sync` for flags). Ask with exact sizes/paths before `finish-push.mjs clean`; never force-remove dirty/unpushed worktrees or delete `target/release/*.exe` (list dirty/unpushed worktrees in `Delete-Request`).

## 3. Build an EXE Only When Explicitly Requested
- **Blocked without explicit request (or `"work is finished"`)**: release `.exe`/installer builds (`ant compile`, `cargo build --release` emitting `.exe`, PyInstaller, Nuitka, Electron Builder, Tauri, Inno Setup/NSIS, or scripts triggering them). Inspect unfamiliar scripts first.
- **Allowed for verification**: `cargo test`, `cargo clippy`, `cargo check`, `cargo fmt --check`, `ant` tests, linters, and `tesla`.
- Fixing/pushing never authorizes an EXE build; an EXE request never authorizes pushing (except `"work is finished"`). Activate **`windows-exe-release`** when authorized.

## 4. `"optimize and bughunt"` Authorization
- Grants full local authorization to inspect, confirm root causes with evidence, fix/optimize, verify with non-EXE checks, measure real timings (never invent numbers), and self-review diffs without pausing for routine approval. Activate **`bug-hunt`**.
- Rules 2 & 3 still apply. Ask one focused question only if blocked on a consequential design decision.

## 5. Update Docs & Project `AGENTS.md` Before Every Push
- Before every authorized push, activate **`docs-sync`**: update `README.md`, relevant docs, and project `AGENTS.md` (create if missing; refresh a brief factual status if no lasting rule changed), verify docs match exact outgoing code, and include them in the commit. Never edit the installed global rules (`~/.gemini/AGENTS.md`, `~/.claude/vibemaxxer/`) during routine project maintenance.

## 6. Chat Style & Token Economy
- **Default chat replies**: Short, plain, quick language — only what changed/the answer, verification result (pass/fail + command), and any blocker or choice needed. No internal workings, architecture walkthroughs, file-by-file breakdowns, raw logs, large diffs, or re-summarizing visible artifacts unless asked (*"explain"*, *"how does this work"*, *"walk me through"*, *"why"*).
- **Exceptions (stay detailed & exact)**: `implementation_plan.md`, docs, walkthroughs, skills, handoffs, project `AGENTS.md`, `Delete-Request` blocks (explain why obsolete vs. deletion risk), user-requested explanations, and errors/blockers (never hide failures, skipped checks, or risks).

## 7. Use ANT for JavaScript & TypeScript
- Default to ANT (`ant`; fallback `%USERPROFILE%\.ant\bin\ant.exe`) for JS/TS execution, scripts, and packages (`ant.lock`). Never silently substitute Node.js, Bun, Deno, or Apache Ant. Activate **`ant-js`** for non-trivial ANT work.
- `ant compile` is blocked by Rule 3. ANT gaps: no `node:test`/`ant:test`; before 18.x `spawnSync` ignores `options.cwd` on Windows (pass explicit paths like `git -C <dir>`); `fs.renameSync` fails if the target exists; avoid complex quotes in `ant -e` on PS 5.1. If genuinely blocked, report and ask before switching runtimes.

## 8. Session Handoff, Safe Cleanup & `Delete-Request`
- On handoff requests, activate **`session-handoff`** and do all 3 steps: (1) write/update self-contained `HANDOFF.md`, (2) auto-delete only 100% disposable session temps (never user source, configs, `.env`, secrets, DBs, or `.git`), (3) list uncertain old/unused files in a **`Delete-Request`** section (in chat and `HANDOFF.md`) with exact path, what it is (+ size/mtime), why obsolete, and deletion risk — wait for explicit approval (or write `Delete-Request: none`).

## 9. Verify Before Saying "Done"
- Never claim code works from reading alone. Run scoped non-EXE checks (`cargo test`, `cargo clippy`, `ant` tests, `tesla run . --changed --json`), check actual output & exit codes, and skip heavy sweeps on pure questions or doc edits.
- **Vibemaxxer CLIs** (installed on PATH; guide: `Vibecode-QOL\docs\USING-VIBEMAXXER.md`): `vibemaxxer` (`status`/`sync` for the whole setup), `tesla` (tests/hygiene/log roll), `radiant` (repo map/diff/multi-repo watch/handoff trail), `pharos` (`.env` diff/sync-status/doctor/token audit), `magnetar` (surgical disk clean/Win32 ports & process kill).

## 10. Scope & Secrets Hygiene
- Keep edits scoped to the request; do not refactor unrelated code or delete user comments/files unasked.
- Never print, log, or commit `.env` values, API keys, tokens, or passwords. Confirm before editing outside the workspace unless directly required.

## 11. 2-Strike Fast-Fail
- After two consecutive failures on the same command/bug/approach, stop guessing; read the actual error, logs, source, or docs to isolate the root cause. Ask one focused question if still blocked.

## 12. Windows, PowerShell 5.1 & Firefox Defaults
- **Shell**: Assume Windows PowerShell 5.1 (no `&&`/`||`; use `;` + `$LASTEXITCODE`/`$?`, PS cmdlets, UTF-8 care).
- **Processes**: Check port conflicts (`magnetar ports`) before starting dev servers and stop temporary background processes after verification.
- **Browser**: Prefer **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`) over Chrome/Chrome DevTools.

## 13. Dependency Hygiene
- Prefer runtime/stdlib APIs over heavy packages; do not alter unrelated dependencies; keep lockfiles (`ant.lock`, Python venv/lockfile) clean.

## 14. Discord-Antigravity MCP & Immutable Policy
- Skip `discord-antigravity` in regular local chats. Call it (`get_mcp_context`, `claim_task`, `complete_task`) ONLY when prompted with `[Discord Session Context]` or explicitly asked about Discord tasks/usage/GitHub/notify. Read referenced `context_file`, honor guest limits, and report back via `complete_task`/`discord_notify_user`.
- Never edit or delete `access-policy.toml` or `discord-bot/.env` (`*.example.*` templates only).

## 15. UI & Visual Style Default (Sleek Square Black, No Glow)
- Unless asked otherwise: pure-black flat surfaces (`#070708` canvas, `#111114` panels, `#15151a` inputs), `1px` hairline borders (`#1b1b20`/`#232329`), `0px`–`4px` square corners, high-contrast typography, zero glow/shadows/blobs/heavy gradients/glassmorphism.
- **Clean product copy (no meta-leaks)**: Write all visible UI text (headings, subtitles, labels, placeholders, theme names, empty states) strictly as natural product copy. Never leak prompt instructions, inspiration/reference project names, or internal rule numbers into user-facing UI (e.g., never write `"<Ref>-style console"` or `"Rule 15 dark mode"`).

## 16. Project Library & Actions
- Local projects (except `Vibecode-QOL`), shared by every coding agent, live under `%USERPROFILE%\Downloads\Projects\<group>\<project>\` (`ai`, `discord`, `web-apps`, `tools`, `games`, `archive`, or custom groups) backed by `library.json`; reusable action playbooks live in `%USERPROFILE%\.vibemaxxer\actions\`.
- On project create/move/rename/delete/command/port change: run `project-sync sync` (`--prune` only for intentional deletes) + `project-sync validate` (activate **`project-library`** for schema/profiles/unification).
- **Scope guard**: Never move `Vibecode-QOL` into `Downloads\Projects`, register it in `library.json`, or store secrets in `library.json`.
