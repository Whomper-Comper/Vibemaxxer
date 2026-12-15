# Czkawka Lite — Agent Guidance

- **Crate location**: `utils/czkawka-lite/` (MIT License; adapted from `qarmin/czkawka` 12.0.2 duplicate module — keep `LICENSE-CZKAWKA-MIT` intact).
- **Modules**:
  - `src/engine.rs`: Two-stage BLAKE3 duplicate pipeline (`4 KiB` head+tail prehash, `2 MiB` TLS buffer, `file-id` NTFS hardlink deduplication, atomic cancellation).
  - `src/filters.rs`: Default dev exclusions, Windows reparse-point/junction skipping, wildcard excludes, and false-positive safe guard.
  - `src/tidiness.rs`: `EmptyFolders`, `EmptyFiles`, and `TempFiles` (`*.bak`/`*.tmp`/`*.dmp`/`.lock_*`) scanners.
  - `src/delete.rs`: Recycle Bin deletion (`trash`), Keep-One group validation, and in-memory output pruning.
  - `src/ui.rs` & `src/theme.rs`: Rule 15 sleek, flat, square pure-black `egui 0.38` GUI (`DuplicateCheckerApp`).
  - `src/bin/czkawka-lite-cli.rs`: Strictly read-only CLI (never add auto-delete flags to the CLI).
- **Verification**:
  - `cargo clippy --all-targets` and `cargo test` (7 tests covering small/large duplicates, 8 KiB boundary & middle-byte mismatch, NTFS hardlinks, wildcards/excludes, safe guard, tidiness scans, permanent delete & Keep-One guard, and `czkawka-lite-cli` read-only CLI end-to-end; allowed under Rule 3).
  - `cargo build --release` only when EXE builds are explicitly requested (Rule 3).
- **Action integration**: Referenced as the preferred local scanner by `actions/duplicate-and-tidiness-audit.md` (`czkawka-lite-cli.exe scan ... --json`).
