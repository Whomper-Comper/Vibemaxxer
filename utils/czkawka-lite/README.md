# Czkawka Lite (`utils/czkawka-lite`)

Cut-down pure-Rust duplicate file checker adapted from **Czkawka 12.0.2** (`qarmin/czkawka`, MIT License — see [LICENSE-CZKAWKA-MIT](./LICENSE-CZKAWKA-MIT)), built without upstream's 60+ media/archive/i18n dependencies and paired with a sleek Rule 15 pure-black `egui 0.38` desktop GUI and a strictly read-only agent CLI.

## Why Cut-Down?

Upstream `czkawka_core` pulls in image/video/audio/PDF/archive/localization crates (~46 MB). `czkawka-lite` keeps only the core duplicate-finding pipeline (`blake3`, `rayon`, `file-id`, `trash`) plus zero-dependency empty-folder, empty-file, and stale `.bak`/temp tidiness scanners.

## Features

- **Czkawka Two-Stage Hashing Pipeline**:
  1. Walk directories iteratively (skipping Windows NTFS junctions/reparse points and symlinks).
  2. Bucket by exact file size (`>= min_size_bytes`), dropping unique sizes immediately.
  3. Deduplicate physical NTFS hardlinks via `file-id` (`get_high_res_file_id`).
  4. Parallel 4 KiB head + 4 KiB tail BLAKE3 prehash using a 2 MiB thread-local buffer.
  5. Parallel full-file BLAKE3 verification (reusing prehash directly for files `<= 8 KiB`).
- **`czkawka-lite` (GUI)**:
  - Rule 15 pure-black flat-square UI (`#070708` canvas, `#111114` panels, `1px` hairlines, zero glow).
  - Mode switcher: `DUPLICATES | EMPTY FOLDERS | EMPTY FILES | TEMP / .BAK`.
  - Smart selection (**Keep Oldest**, **Keep Newest**, **Keep Shortest Path**), **Keep-One** protection modal, Recycle Bin deletion by default (`trash`), Explorer reveal (`OPEN`), and JSON report export.
- **`czkawka-lite-cli` (Read-Only CLI)**:
  - Intentionally has **no delete flags** so AI agents can scan safely before proposing a `/plan`.

## Build & Commands

```powershell
# Type-check without emitting binaries
cargo check --all-targets

# Run unit & integration tests
cargo test

# Build release GUI + CLI binaries
cargo build --release

# Launch GUI (optionally pre-load folders)
.\target\release\czkawka-lite.exe
.\target\release\czkawka-lite.exe --dir "$env:USERPROFILE\Downloads"

# Read-only CLI scans (dup | empty-folders | empty-files | temp)
.\target\release\czkawka-lite-cli.exe scan dup --dir "$env:USERPROFILE\Downloads" --json
.\target\release\czkawka-lite-cli.exe scan empty-folders --dir "$env:USERPROFILE\Documents"
.\target\release\czkawka-lite-cli.exe scan temp --dir "$env:USERPROFILE\Downloads" --out report.txt
```

## Built-In Safety Defaults

- **Default dev exclusions**: `.git`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`, `.next`, `.nuxt`, `AppData`, `$RECYCLE.BIN`, `System Volume Information`.
- **Safe guard**: Protects `.libraryignore` / `.gitkeep` / `__init__.py` markers, `.NET` `mscordaccore*.dll` pairs, Unity `*_Data/*.resS` assets, and `My Games\**\*.bak` save backups.
