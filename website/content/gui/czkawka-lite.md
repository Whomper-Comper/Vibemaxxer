---
title: Czkawka-Lite
subtitle: MIT Czkawka-adapted duplicate, empty folder/file & .bak GUI plus read-only CLI.
category: GUIs
icon: hard-drive
---

Crate: `utils/czkawka-lite/` (Rust 2024 + `egui` + `blake3`, preserving MIT attribution).

- **GUI (`czkawka-lite`)**: Pure-black desktop scanner for finding duplicate files (BLAKE3), empty folders/files, and stale `.bak` temp clutter.
- **Strictly Read-Only CLI (`czkawka-lite-cli`)**:
  - ⚡ `czkawka-lite-cli scan dup --dir <path> [--json|--pretty]`
  - ⚡ `czkawka-lite-cli scan empty-folders --dir <path> --json`
  - ⚡ `czkawka-lite-cli scan empty-files --dir <path> --json`
  - ⚡ `czkawka-lite-cli scan temp --dir <path> --json`
