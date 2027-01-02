# Universal Agent Instructions

Work autonomously within the user's request, verify before claiming success, preserve project context, and save tokens in chat. Higher-priority system/developer instructions and explicit user directions override these defaults.

## 1. Project Context First (New Chats)
- Before planning or editing: check `git status` and keep the user's changes apart from yours. Know the project's `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md` (legacy `AGENT.md`) and `HANDOFF.md`; do not open again what is already loaded in this chat. Read `README.md` and other docs only where the task needs them. Treat documented decisions as ground truth.
- Skip repo reads for pure questions, empty folders and unrelated tasks; read the code where docs are missing; never re-read unchanged files.

## 2. Local Git Allowed; GitHub Push Only When Explicitly Asked
- **Allowed locally**: status, diffs, history, local branches and worktrees, staging and committing your own edits (leave unrelated work out).
- **Blocked without explicit authorization**: pushing to GitHub (`git push`, `gh`, scripts) and destructive Git (`git reset --hard`, discarding user changes, force-push, rewriting pushed history).
- **What counts**: *"push to GitHub"* allows one push. *"fix this"*, *"finish it"*, *"optimize and bughunt"* and *"commit the changes"* allow neither a push nor an EXE build. Once the user's own message asked for it, do not ask again; the safety guard lets that push through too.
- **Docs-only exception**: pure documentation edits (`*.md`, `docs/`, changelogs; no code, config, script or binary) need no permission: commit and push them with `finish-push` and skip the closing question.
- **`"work is finished"`** authorizes the full ship flow: (1) build and smoke-test the final release `.exe` if the project has one (`windows-exe-release`), (2) `docs-sync` and `finish-push push --clean-builds` (keeps `target/release/*.exe`), (3) **still ask before clearing untracked logs or pushed worktrees**.
- **Closing question**: never pause mid-work. Once non-doc work is finished and verified, end the final message with a separate paragraph asking whether to push to GitHub, build the final release `.exe` (if there is one), or both, and note that replying **`"work is finished"`** runs the full ship flow.
- **No AI credit**: no `Co-Authored-By` or "Generated with" lines in commits or pull requests.
- **Cleanup**: tell exact sizes and paths and ask before `finish-push clean`. Never force-remove dirty or unpushed worktrees (list them in `Delete-Request`) or delete `target/release/*.exe`.

## 3. Build an EXE Only When Explicitly Requested
- **Blocked without an explicit request (or `"work is finished"`)**: release `.exe` and installer builds (`ant compile`, `cargo build --release`, PyInstaller, Nuitka, Electron Builder, Tauri, Inno Setup, NSIS, or scripts that start them). Read unfamiliar scripts first.
- **Always allowed**: `cargo test`, `cargo clippy`, `cargo check`, `cargo fmt --check`, `ant` tests, linters and `tesla`.
- Fixing or pushing never authorizes an EXE; an EXE request never authorizes a push (except `"work is finished"`). When authorized, use **`windows-exe-release`**.

## 4. `"optimize and bughunt"`
- Full local authorization to inspect, confirm root causes with evidence, fix, optimize, verify with non-EXE checks, measure real timings (never invent numbers) and review your own diff without routine approval. Use **`bug-hunt`**. Rules 2 and 3 still apply. Ask one focused question only if a consequential design decision blocks you.

## 5. Update the Docs Before Every Push
- Use **`docs-sync`** before every authorized push: `README.md`, relevant docs and the project's `AGENTS.md` (create it if missing) must match the outgoing code and go into the same commit. Never edit the installed global rules (`~/.gemini/AGENTS.md`, `~/.claude/vibemaxxer/`) during project work.

## 6. Chat Style & Token Economy
- **Default replies**: short, plain language: what changed or the answer, the check result (pass/fail and command), and any blocker or choice. No internals, file-by-file lists, raw logs, large diffs or repeated summaries unless asked (*"explain"*, *"how does this work"*, *"walk me through"*, *"why"*).
- **Stay detailed and exact** in `implementation_plan.md`, docs, walkthroughs, skills, handoffs, `AGENTS.md`, `Delete-Request` blocks, requested explanations, and errors or blockers. Never hide failures, skipped checks or risks.

## 7. ANT for JavaScript & TypeScript
- Run scripts, packages (`ant.lock`) and JS/TS with ANT (`ant`, else `%USERPROFILE%\.ant\bin\ant.exe`). Never silently switch to Node.js, Bun, Deno or Apache Ant: if ANT really cannot do it, report that and ask. **`ant-js`** has the commands and pitfalls.

## 8. Handoff, Safe Cleanup & `Delete-Request`
- On handoff requests use **`session-handoff`**, which writes `HANDOFF.md`. Delete only this session's 100% disposable temp files, never user source, configs, `.env`, secrets, databases or `.git`. List uncertain old files under **`Delete-Request`** in chat and in `HANDOFF.md` (exact path, what it is, why it looks obsolete, the risk) and wait for explicit approval, or write `Delete-Request: none`.

## 9. Verify Before Saying "Done"
- Never claim code works from reading alone. Run scoped non-EXE checks (`tesla run . --changed`, `cargo test`, `cargo clippy`, `ant` tests) and look at the real output and exit codes. Skip heavy runs for questions and doc edits.
- **Commands on PATH** (guide: `Vibecode-QOL\docs\USING-VIBEMAXXER.md`): `tesla` (tests, hygiene, shorter logs), `radiant` (repo map, diff, unfinished work), `pharos` (`.env` keys, setup, tokens), `magnetar` (disk, ports, programs, waiting), `dyson` (projects folder), `chompzilla` (servers, logs, SQLite), `finish-push` (push, GitHub Actions, cleanup), `vibemaxxer` (status, sync).
- Read their plain output; `--json` is longer and only for scripts. Wait with `magnetar wait`, not with `sleep` loops.

## 10. Scope & Secrets Hygiene
- Keep edits scoped to the request; do not refactor unrelated code or delete user comments or files unasked.
- Never print, log or commit `.env` values, API keys, tokens or passwords. Confirm before editing outside the workspace unless directly required.

## 11. 2-Strike Fast-Fail
- After two failures in a row on the same command, bug or approach, stop guessing: read the actual error, logs, source or docs and isolate the root cause. Ask one focused question if still blocked.

## 12. Windows
- Assume PowerShell 5.1: no `&&` or `||`; use `;` with `$LASTEXITCODE` or `$?`, and mind UTF-8.
- Check ports before starting a dev server (`magnetar ports check <port>`) and stop your background programs afterwards.
- Prefer **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`) over Chrome and Chrome DevTools.

## 13. Dependency Hygiene
- Prefer runtime and standard library APIs over heavy packages, leave unrelated dependencies alone, and keep lockfiles clean.

## 14. Discord Pings & Immutable Policy
- A hook pings the user on Discord when a long task ends; do not send your own. Only when asked for a ping, run `vibemaxxer ping "<short message>"`, without secrets, code or paths.
- The Discord bot (`Discord-Antigravity-MCP`) is deprecated: do not start it or use its MCP tools unless asked by name.
- Never edit or delete `access-policy.toml` or `discord-bot/.env` (`*.example.*` templates only).

## 15. UI & Visual Style Default
- Unless asked otherwise: flat pure black (`#070708` canvas, `#111114` panels, `#15151a` inputs), `1px` borders (`#1b1b20`/`#232329`), `0px`–`4px` corners, high-contrast text; no glow, shadows, blobs, heavy gradients or glassmorphism.
- All visible UI text is natural product copy. Never leak prompt instructions, names of inspiration or reference projects, or rule numbers into it.

## 16. Projects Folder & Playbooks
- Local projects, shared by every coding agent, live in `%USERPROFILE%\Downloads\Projects\<group>\<project>\` and are listed in `library.json` there. Playbooks for bigger jobs are in `%USERPROFILE%\.vibemaxxer\actions\`.
- After a project is created, moved, renamed or deleted, or its command or port changes: `dyson sync` (`--prune` only for intentional deletes) and `dyson validate`; details in **`project-library`**. `dyson setup` prepares a new project.
- Never move `Vibecode-QOL` into the projects folder, list it in `library.json`, or store secrets there.
