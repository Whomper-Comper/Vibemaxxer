---
name: bug-hunt
description: >-
  Structured local bug-hunting, optimization, and verification playbook for
  "optimize and bughunt" requests. Activate whenever the user asks to optimize
  and bughunt, audit for bugs/performance issues, or harden a codebase locally.
---

# Optimize & Bughunt Playbook

Execute autonomously end-to-end without pausing for routine diff approval, while strictly obeying Rule 2 (no GitHub push) and Rule 3 (no EXE builds).

## 1. Baseline & Scope
1. Inspect `git status` and recent commits to preserve unrelated user changes.
2. Run existing non-EXE checks first (tests, typecheck, linter) to capture a clean baseline before editing.

## 2. Targeted Audit Passes
Inspect the active codebase systematically for high-impact defects — avoid speculative rewrites or stylistic churn:
1. **Correctness & Edge Cases**: Null/undefined paths, off-by-one errors, unhandled promise rejections, silently swallowed errors, broken encoding/quoting (especially Windows paths/PowerShell), invalid state transitions.
2. **Concurrency & Resource Leaks**: Race conditions, unclosed file handles/sockets/timers, unbounded caches/arrays, zombie child processes or port leaks.
3. **Security & Data Integrity**: Unvalidated inputs, path traversal, shell injection, accidental secret logging, non-atomic file writes where corruption matters.
4. **Performance Hotspots**: O(n²) loops on hot paths, redundant I/O or repeated parsing, blocking calls in async paths, excessive allocations. Only optimize measurable or clearly algorithmic bottlenecks.

## 3. Implement Fixes Cleanly
- Fix root causes rather than adding fragile workarounds.
- Keep edits minimal, readable, and consistent with existing project style.
- Add or update targeted tests for confirmed bugs where practical.

## 4. Verify & Measure
- Re-run all non-EXE checks (tests, typecheck, lint, runtime smoke test).
- If claiming a performance improvement, measure before/after with real numbers (never guess or fabricate timings).
- Review `git diff` completely to catch accidental edits, leftover debug prints, or regressions.

## 5. Report Briefly
Follow Rule 6: list confirmed bugs fixed, optimizations made (with measurements if applicable), verification results, and any remaining non-blocking risks — no deep internal walkthrough unless asked.
