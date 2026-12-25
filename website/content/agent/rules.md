---
title: 16 Universal Rules
subtitle: Token-optimized global instructions (under 10 KB) shared by Antigravity and Claude Code.
category: Agent Instructions
icon: file-text
---

Source of truth: `Agent-Instructions/rules/AGENTS.md` (installed to `%USERPROFILE%\.gemini\` and `%USERPROFILE%\.claude\`).

| Rule | Summary |
| --- | --- |
| **1. Project Context First** | Read `AGENTS.md`, `README.md`, `HANDOFF.md` & check `git status` on new chats |
| **2. Local Git vs. Push** | Local Git allowed; push to GitHub only when explicitly requested (or `"work is finished"`) |
| **3. EXE Build Gate** | Release `.exe`/installer builds blocked unless explicitly requested (or `"work is finished"`) |
| **4. `"optimize and bughunt"`** | Full local audit, fix, non-EXE verify & measured timings authorization |
| **5. Docs Sync Before Push** | Update `README.md`, docs & project `AGENTS.md` before every authorized push |
| **6. Chat Style & Token Economy** | Short plain replies by default; detailed plans, docs, handoffs & `Delete-Request`s |
| **7. ANT JS/TS Default** | Default to `ant` for JS/TS scripts & packages (`ant.lock`) |
| **8. Session Handoff** | Write `HANDOFF.md`, clean unambiguous temps, list uncertain items in `Delete-Request` |
| **9. Verify Before "Done"** | Run scoped checks via `tesla`/`cargo`/`ant`; use Vibemaxxer CLIs |
| **10. Scope & Secrets Hygiene** | Keep edits scoped; never print, log, or commit `.env`/tokens/keys |
| **11. 2-Strike Fast-Fail** | After 2 consecutive failures, stop guessing and read actual error/source/docs |
| **12. Windows, PS 5.1 & Firefox** | Use `;` + `$LASTEXITCODE`, check ports with `magnetar`, prefer Firefox |
| **13. Dependency Hygiene** | Prefer runtime/stdlib APIs; keep lockfiles clean |
| **14. Scoped Discord MCP** | Call `discord-antigravity` only in `[Discord Session Context]` chats; immutable policy |
| **15. Pure-Black UI & Clean Copy** | `#070708`/`#111114`/`#15151a`, `1px` borders, `0px`–`4px` corners, zero glow, and natural product copy (no prompt/reference meta-leaks) |
| **16. Library & Actions Sync** | Every agent shares one projects folder, `%USERPROFILE%\Downloads\Projects\<group>\`, kept in step with `project-sync` |
