---
name: windows-exe-release
description: >-
  Build and check a Windows .exe or installer. ONLY when the user explicitly asks for one
  or says "work is finished".
---

# Windows EXE Release

> **Only if** the user explicitly asked for an `.exe` or installer, or said "work is finished". Never as part of a fix, an optimization or a push.

1. **Prepare**: find the project's documented release command and entry point (`ant compile <entry> -o <out.exe>`, `cargo build --release`, PyInstaller, Nuitka, Electron Builder, Tauri, Inno Setup, ...). Check that `.gitignore` covers `.exe`, `dist/` and `build/`, unless they are tracked on purpose.
2. **Test first**: `tesla run . --mode full --strict`, or the stack's own checks. Never package broken code.
3. **Build** with that command. For a long build in the background, wait with `magnetar wait log <file> "<last line>" --fail "error:"`.
4. **Check the result**: the file exists and is not empty. Note its size and SHA-256 (`Get-FileHash <exe> -Algorithm SHA256`), and start it once harmlessly (`--help` or `--version`) to see that it runs and finds its DLLs.
5. **Report** path, size, SHA-256 and how that start went.

An EXE request does not allow a push. Only "work is finished" covers both: this checklist first, then `docs-sync` with `finish-push push --clean-builds`, which keeps `target/release/*.exe`. Ask before clearing untracked logs or pushed worktrees.
