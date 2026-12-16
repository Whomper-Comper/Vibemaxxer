---
name: windows-exe-release
description: >-
  Safe Windows .exe/installer build & SHA-256 smoke-test checklist. ONLY activate
  when user explicitly requests an .exe/installer build or says "work is finished".
---

# Windows EXE Release Checklist (Explicit Request Only)

> **HARD GATE (Rule 3):** Run ONLY when the user explicitly requested an `.exe` or Windows installer build (or replied `"work is finished"`). Never run during routine bugfixes, optimization, or pushes.

## 1. Pre-Build Checks
1. Confirm exact build tool & entrypoint (`ant compile`, `cargo build --release`, PyInstaller, Nuitka, Electron Builder, Tauri, Inno Setup, etc.).
2. Run verification first (`cargo test`, `cargo clippy`, or `tesla run . --mode full --strict --json`) so broken code is never packaged.
3. Confirm `.gitignore` excludes generated `.exe`/`dist/`/`build/` artifacts unless intentionally tracked.

## 2. Build & Smoke-Test
- Build using the project's documented release command (e.g., `ant compile <entry> -o <out.exe>` or `cargo build --release`).
- Verify the binary exists, is non-empty, record size and SHA-256 (`Get-FileHash <exe> -Algorithm SHA256`), and run a safe smoke check (`--help` or `--version`) to verify launch & DLLs.

## 3. Boundaries
- Building an EXE does **not** authorize pushing to GitHub — **except** `"work is finished"` (Rule 2), which runs this checklist first, then `docs-sync` + `finish-push.mjs push --clean-builds` (preserving `target/release/*.exe`), and still asks before clearing untracked logs or pushed worktrees. Report path, size, SHA-256, and smoke-test result briefly.
