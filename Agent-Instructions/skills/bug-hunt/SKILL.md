---
name: bug-hunt
description: >-
  Structured local audit, bug-hunting, optimization & verification playbook for
  "optimize and bughunt" or codebase hardening requests.
---

# Optimize & Bughunt Playbook

Work autonomously end-to-end without pausing for routine diff approval while obeying Rule 2 (no GitHub push) and Rule 3 (no EXE builds).

## 1. Baseline & Triage
- Check `git status` & recent commits to preserve unrelated changes.
- Fast triage with installed Vibemaxxer CLIs: `radiant map .` / `radiant watch --only-alerts`, `pharos env . --json` / `pharos doctor . --json`, `magnetar ports list --json`, and `tesla roll <log>` for noisy logs.
- Capture a baseline run (`tesla run . --changed --json` or scoped `cargo test`/`clippy`/`ant` tests) before editing.

## 2. Targeted Audit Passes
Inspect systematically for high-impact defects (no speculative rewrites or churn):
1. **Correctness & Edge Cases**: null/empty paths, off-by-one bugs, swallowed errors, unhandled rejections, Windows path/PS 5.1 quoting bugs, invalid state transitions.
2. **Concurrency & Leaks**: races, unclosed handles/sockets/timers, unbounded caches, zombie child processes or leaked ports.
3. **Security & Integrity**: unvalidated inputs, path traversal, shell injection, secret leaks, non-atomic writes where corruption matters.
4. **Performance**: O(n²) hot paths, redundant I/O or reparsing, blocking async paths, excessive allocations — only optimize clear/measurable bottlenecks.

## 3. Fix, Verify & Report
- Fix root causes cleanly and add/update targeted tests for confirmed bugs.
- Re-run verification (`tesla run . --mode full --strict --json` or stack checks) and review full `git diff`.
- Back any perf claims with real before/after measurements (never invent timings).
- Report briefly per Rule 6: bugs fixed, optimizations (+ measurements), verification results, and any non-blocking risks.
