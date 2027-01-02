---
title: Czkawka-Lite
subtitle: Finds duplicate files, empty folders, empty files and old backups, as a window app or a read-only command.
category: Window Apps
icon: hard-drive
---

Crate: `utils/czkawka-lite/` (adapted from Czkawka, MIT License — see `LICENSE-CZKAWKA-MIT`).

- **Window app (`czkawka-lite`)**: Scans for duplicates (BLAKE3), empty folders, empty files and stale `.bak`/temp files. Offers Keep Oldest, Keep Newest and Keep Shortest Path selection, Keep-One protection, Recycle Bin deletion by default, and Explorer reveal.
- **Read-only command (`czkawka-lite-cli`)**: Has no delete flags, so agents can scan safely before proposing a plan. Plain text is the default; add `--json` for scripts.
  - ⚡ `czkawka-lite-cli scan dup --dir <folder>`
  - ⚡ `czkawka-lite-cli scan empty-folders --dir <folder>`
  - ⚡ `czkawka-lite-cli scan empty-files --dir <folder>`
  - ⚡ `czkawka-lite-cli scan temp --dir <folder>`

Add `--exclude <text>` to skip folders or `--out <file>` to write the report to a file. Common dev folders (`node_modules`, `target`, `.git`, `.venv`, etc.) and NTFS junctions are skipped by default.
